# Notificador de agentes (MVP) Design

**Spec**: `.specs/features/notificador-mvp/spec.md`
**Status**: Approved - 2026-11-17 - user: "Design approved, lets do the Tasks step"

---

## Architecture Overview

Um binário Rust `sentinel` (AD-004) com cinco subcomandos. O `sentinel hook` é síncrono e curto: lê o JSON do Claude Code no stdin, fala com o daemon por HTTP em `127.0.0.1` e traduz a resposta para a saída de hook. O `sentinel daemon` é assíncrono (tokio + axum + zbus): cada pedido pendente é uma future que corre entre clique, timeout, desconexão do hook e shutdown; o primeiro a chegar decide, e a notificação é fechada. Tudo que o usuário vê (texto, truncamento, botões, substituição) é montado em funções puras de `render`, testadas sem D-Bus.

```mermaid
sequenceDiagram
    participant CC as Claude Code
    participant H as sentinel hook
    participant D as sentinel daemon
    participant N as Notifier (D-Bus)
    participant U as Você
    CC->>H: stdin PermissionRequest JSON
    H->>D: GET /v1/health (200 ms)
    H->>D: POST /v1/permission (Bearer token)
    D->>N: Notify(título, corpo, ações)
    N-->>U: notificação com botões
    alt clique
        U->>N: Aprovar / Negar / Sempre permitir
        N-->>D: ActionInvoked(id, key)
        D-->>H: {decision: allow|deny, ...}
        H-->>CC: stdout hookSpecificOutput.decision
    else timeout 120 s / notificação fechada / erro D-Bus
        D-->>H: {decision: null}
        H-->>CC: sem saída, exit 0 (diálogo normal)
    else hook encerrado (resposta no terminal)
        H--xD: conexão cai
    end
    D->>N: CloseNotification(id)
```

```mermaid
flowchart LR
    S[Stop / Notification] --> H2[sentinel hook] -->|POST /v1/event, exit 0 ≤100 ms| D2[daemon: 202]
    D2 --> F{tipo notifica?}
    F -- não --> X[só registra sessão e log]
    F -- sim --> R[render status] --> RP[Notify com replaces_id da sessão]
    RP -->|Abrir sessão| FO[focus: X11 ou diretório]
    RP -->|Dispensar| C[Close]
```

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| Nenhum código existente | repositório vazio | Projeto novo; segue AD-001…AD-004 |
| Contrato de endpoints e respostas | PRD, seção "Arquitetura e contratos" | `protocol.rs` reproduz `POST /v1/permission`, `POST /v1/event`, `GET /v1/sessions`, `GET /v1/health` e `{decision: allow|deny|null}` |
| Formato de hooks do Claude Code | `code.claude.com/docs/en/hooks` (lido em 2026-11-17) | Fixtures de entrada/saída dos testes de contrato |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Claude Code | Entradas `PermissionRequest`, `Notification`, `Stop` em `~/.claude/settings.json` com `"command": "\"<abs>/sentinel\" hook"`; saída `hookSpecificOutput.decision` |
| Servidor de notificações | D-Bus de sessão `org.freedesktop.Notifications`: `Notify`, `CloseNotification`, sinais `ActionInvoked` e `NotificationClosed` |
| systemd do usuário | Unit `~/.config/systemd/user/sentinel.service`; `systemctl --user enable --now` / `disable --now` |
| Transcrições | `transcript_path` do evento (`~/.claude/projects/...jsonl`), só como fallback do `last_assistant_message` |
| Janelas (RF-17) | X11 via EWMH (`_NET_CLIENT_LIST`, `_NET_WM_PID`, `_NET_ACTIVE_WINDOW`); clipboard via `wl-copy`/`xclip` quando existem |

---

## Components

Crate único `sentinel` com `src/lib.rs` (toda a lógica, testável) e `src/main.rs` (só CLI com clap).

### protocol

- **Purpose**: Tipos serde compartilhados entre hook, daemon e status.
- **Location**: `src/protocol.rs`
- **Interfaces**:
  - `HookInput` — stdin do Claude Code (campos comuns + `tool_name`, `tool_input`, `permission_suggestions`, `message`, `notification_type`, `last_assistant_message`).
  - `PermissionBody`, `EventBody`, `DecisionResponse`, `SessionsResponse` — corpo dos endpoints (seção Data Models).
- **Dependencies**: serde, serde_json.
- **Reuses**: contrato do PRD.

### config

- **Purpose**: Config e caminhos XDG; todo caminho vem de `Paths`, para os testes apontarem para uma pasta temporária.
- **Location**: `src/config.rs`
- **Interfaces**:
  - `Paths::from_env() -> Paths` — `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`.
  - `Config::load(&Paths) -> Config` — `config.json` opcional; padrões `port 7777`, `timeout_secs 120`, `session_ttl_mins 60`.
- **Dependencies**: serde_json.

### token

- **Purpose**: Gerar, gravar (`0600`) e ler o token Bearer (RNF-03).
- **Location**: `src/token.rs`
- **Interfaces**: `ensure(&Paths) -> io::Result<String>`, `read(&Paths) -> io::Result<String>`, `matches(header: &str, token: &str) -> bool` (comparação em tempo constante).
- **Dependencies**: getrandom, hex.

### hook

- **Purpose**: Ponte stdin → daemon → stdout; nunca falha para o Claude Code (RF-08, RNF-01).
- **Location**: `src/hook.rs`, `src/hook/translate.rs`
- **Interfaces**:
  - `run(stdin: impl Read, stdout: impl Write, paths: &Paths, cfg: &Config) -> i32` — sempre `0`.
  - `translate::permission_output(&DecisionResponse, &HookInput) -> Option<serde_json::Value>` — `None` para `decision: null`; `deny` → `behavior: "deny"` + `message`; "Sempre permitir" → `behavior: "allow"` + `updatedPermissions` = sugestões `addRules`/`allow` com `destination: "userSettings"`.
  - `translate::permission_body(&HookInput, claude_pid) -> PermissionBody`; `translate::event_body(&HookInput, claude_pid) -> EventBody`.
- **Dependencies**: ureq (síncrono, sem runtime), protocol, token, config.
- **Behavior**: `PermissionRequest` → health (200 ms) → `POST /v1/permission` com read timeout `timeout_secs + 5`. `Stop`/`Notification` → `POST /v1/event` com timeout total 80 ms. Qualquer erro → sem saída, `0`. `claude_pid` = `getppid()`.

### daemon::state

- **Purpose**: Sessões e pedidos pendentes em memória (RF-03); garante uma decisão por pedido.
- **Location**: `src/daemon/state.rs`
- **Interfaces**:
  - `State::touch_session(&EventBody | &PermissionBody, now)`
  - `State::add_pending(PendingRequest) -> (RequestId, oneshot::Receiver<Resolution>)`
  - `State::resolve(RequestId, Resolution) -> bool` — `false` se já resolvido (ação duplicada ignorada).
  - `State::remove_pending(RequestId)`; `State::expire(now)` (TTL 60 min, sem pendentes); `State::snapshot() -> SessionsResponse`
  - `State::status_notif(session_id) / set_status_notif(...)` — id da notificação de status da sessão, para `replaces_id`.
  - `State::display_name(session_id) -> String` — nome da pasta, + 4 caracteres do id se outra sessão ativa tem o mesmo nome.
- **Dependencies**: tokio::sync (`Mutex`, `oneshot`).

### daemon::server

- **Purpose**: Router axum, autenticação, handlers, shutdown.
- **Location**: `src/daemon/server.rs`, `src/daemon/permission.rs`, `src/daemon/events.rs`
- **Interfaces**:
  - `serve(listener: TcpListener, ctx: Ctx, shutdown: impl Future) -> Result<()>` — o teste passa um listener em `127.0.0.1:0` e um `FakeNotifier`.
  - `bind(cfg) -> Result<TcpListener>` — só `127.0.0.1`; porta ocupada → erro com a porta no texto.
  - Middleware de token → `401` sem tocar estado.
  - `permission` handler: registra pendente, `notifier.show`, depois `select!` entre `rx` (clique/fechada), `sleep(timeout)`, shutdown. Um `PendingGuard` com `Drop` remove o pedido e fecha a notificação quando a future é descartada (hook desconectou).
  - `event` handler: atualiza sessão, loga, responde `202` e faz a notificação numa task separada.
- **Dependencies**: axum, tokio, state, notifier, render, eventlog.

### notifier

- **Purpose**: Mostrar/fechar notificações e entregar cliques, atrás de uma trait.
- **Location**: `src/notifier/mod.rs`, `src/notifier/dbus.rs`, `src/notifier/fake.rs`
- **Interfaces**:
  - `trait Notifier { async fn show(&self, n: NotificationSpec) -> Result<u32>; async fn close(&self, id: u32); fn subscribe(&self) -> broadcast::Receiver<NotifierEvent>; }`
  - `NotifierEvent::Action { id, key }` / `NotifierEvent::Closed { id, reason }`
  - `DbusNotifier::connect() -> Result<Self>` (zbus, puro Rust); `FakeNotifier` grava o que foi mostrado/fechado e permite `click(id, key)` nos testes.
- **Dispatcher**: uma task lê `subscribe()` e roteia por id: id de pedido → `State::resolve`; id de status → `open`/`dismiss`.
- **Dependencies**: zbus, tokio.

### render

- **Purpose**: Funções puras que decidem o que o usuário vê — onde moram as regras visíveis testadas.
- **Location**: `src/render.rs`
- **Interfaces**:
  - `permission(&PermissionBody, display_name) -> NotificationSpec` — título = nome da sessão; corpo = ferramenta + comando/caminho; `truncate(s, 200)` = 199 chars + "…"; texto escapado (`&`, `<`, `>`); ações `approve`/"Aprovar", `deny`/"Negar", `always`/"Sempre permitir" (só com sugestões); urgência crítica.
  - `status(&EventBody, display_name, transcript_fallback) -> Option<NotificationSpec>` — `None` para tipos que não notificam; Stop = últimos 200 caracteres ou "Turno encerrado."; ações `open`/"Abrir sessão", `dismiss`/"Dispensar"; urgência normal.
  - `subject(tool, input) -> String` — `command` para Bash, `file_path` para Edit/Write/Read, `url`/`pattern` quando houver, senão JSON compacto da entrada.
- **Dependencies**: protocol.

### transcript

- **Purpose**: Fallback do trecho do Stop: última mensagem `assistant` com texto no JSONL.
- **Location**: `src/transcript.rs`
- **Interfaces**: `last_assistant_text(path: &Path) -> Option<String>` — lê no máximo os últimos 256 KiB, percorre linhas de trás para frente, ignora linhas inválidas.

### eventlog

- **Purpose**: JSON Lines em `$XDG_STATE_HOME/sentinel/events.jsonl` (RF-04); falha de escrita é ignorada.
- **Location**: `src/eventlog.rs`
- **Interfaces**: `EventLog::append(&LogEntry)`; `LogEntry::from_permission(...)` grava `subject` só como comando (Bash) ou caminho — nunca `content`/`new_string`/`old_string`.

### installer

- **Purpose**: `install`/`uninstall` reversíveis (RF-05, RF-09, RNF-08, RNF-09) e a unit systemd (RF-02).
- **Location**: `src/installer.rs`, `src/installer/settings.rs`, `src/installer/systemd.rs`
- **Interfaces**:
  - `settings::add_hooks(Value, exe: &Path, hook_timeout: u64) -> Value` — idempotente: remove entradas nossas antes de inserir.
  - `settings::remove_hooks(Value) -> Value` — remove handlers nossos; apaga grupos, eventos e `hooks` que ficarem vazios.
  - `settings::is_ours(handler) -> bool` — `command` termina em `sentinel" hook` ou `sentinel hook`.
  - `install(&Paths, &Config, &dyn System) -> Result<Report>` / `uninstall(...)`: backup `settings.json.sentinel-bak-AAAAMMDD-HHMMSS`, JSON inválido → erro sem escrever, escrita atômica (tmp + rename, mesmo modo do arquivo).
  - `trait System { fn claude_version(&self) -> Option<String>; fn systemctl(&self, args: &[&str]) -> Result<()>; }` — fake nos testes.
- **Dependencies**: serde_json (`preserve_order`), chrono-free timestamp via `time` crate.

### status

- **Purpose**: `sentinel status` (RF-18).
- **Location**: `src/status.rs`
- **Interfaces**: `run(&Paths, &Config, out: impl Write) -> i32` — "daemon parado" + `1` quando não conecta.

### focus

- **Purpose**: "Abrir sessão" best-effort (RF-17, AD-003).
- **Location**: `src/focus.rs`
- **Interfaces**: `open_session(&Session, &dyn Notifier) -> FocusOutcome` — se `DISPLAY` existe e `XDG_SESSION_TYPE != wayland`: sobe de `claude_pid` por `/proc/<pid>/stat` até achar janela com `_NET_WM_PID` e envia `_NET_ACTIVE_WINDOW`; senão `wl-copy`/`xclip` + notificação "Diretório copiado: <dir>"; senão notificação "Sessão em <dir>".
- **Dependencies**: x11rb (puro Rust, conecta só quando chamado).

---

## Data Models

```rust
// POST /v1/permission  (contrato do PRD + extras opcionais)
struct PermissionBody {
    session_id: String,
    cwd: String,
    hook_event: String,                 // "PermissionRequest"
    tool: String,
    input: serde_json::Value,
    transcript_path: Option<String>,
    permission_suggestions: Vec<serde_json::Value>, // repassado sem interpretar
    claude_pid: Option<u32>,
}

// POST /v1/event
struct EventBody {
    session_id: String,
    cwd: String,
    hook_event: String,                 // "Stop" | "Notification"
    message: Option<String>,
    notification_type: Option<String>,
    last_assistant_message: Option<String>,
    transcript_path: Option<String>,
    claude_pid: Option<u32>,
}

// Resposta de /v1/permission
struct DecisionResponse {
    decision: Option<Decision>,         // "allow" | "deny" | null
    reason: Option<String>,             // deny: "Negado pelo usuário na notificação"
    remember: Option<String>,           // "Bash(npm run test:*)"
    updated_permissions: Option<Vec<serde_json::Value>>, // sugestões com destination=userSettings
}

enum Resolution { Approve, Deny, Always, Closed, Timeout, Disconnect, NotifyError, Shutdown }

struct Session {
    id: String, cwd: String, project: String,
    last_event: String, last_event_at: Instant,
    claude_pid: Option<u32>,
    pending: Vec<RequestId>,
    status_notif: Option<u32>,
}

struct PendingRequest {
    id: RequestId, session_id: String, tool: String, subject: String,
    created_at: Instant, notif_id: Option<u32>,
    tx: Option<oneshot::Sender<Resolution>>,
}

// events.jsonl
struct LogEntry {
    ts: String, session_id: String, event: String,
    tool: Option<String>, subject: Option<String>,
    decision: Option<String>, source: Option<String>, // notification|timeout|closed|disconnect|error
    latency_ms: Option<u64>,
}
```

**Relationships**: `Session 1—N PendingRequest`; cada `PendingRequest` tem no máximo uma notificação; cada `Session` tem no máximo uma notificação de status.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Daemon parado / conexão recusada / health > 200 ms | Hook sai `0` sem saída | Diálogo normal do Claude Code |
| Token ausente no hook | Hook sai `0` sem saída | Diálogo normal |
| Token inválido no daemon | `401`, sem estado | Diálogo normal (hook vê erro) |
| `Notify` via D-Bus falha | `Resolution::NotifyError` → `{decision: null}` na hora | Diálogo normal, sem esperar 120 s |
| Sem clique em `timeout_secs` | `Timeout` → `null`, fecha notificação | Notificação some; diálogo normal |
| Usuário fecha a notificação (`NotificationClosed` reason 2) | `Closed` → `null` | Diálogo normal |
| Hook encerrado pelo Claude Code | future descartada; `PendingGuard` remove pedido e fecha notificação | Notificação some |
| Clique após resolução | `State::resolve` devolve `false`, ignorado | Nada |
| SIGTERM com pendentes | `Shutdown` → `null` para todos, depois sai | Diálogo normal |
| Porta ocupada | `daemon` sai `≠0`: "porta 7777 em uso" | systemd mostra falha; hooks caem no fluxo normal |
| JSONL ilegível no Stop | corpo "Turno encerrado." | Notificação sem trecho |
| Falha ao gravar log | ignorada | Nenhum |
| settings.json inválido no install | erro, arquivo intocado, exit `≠0` | Mensagem no terminal |
| `systemctl` falha no install | aviso; hooks continuam instalados | Precisa rodar `sentinel daemon` manualmente |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| Não documentado se o Claude Code mostra o diálogo do terminal enquanto o `PermissionRequest` espera | `src/hook.rs` (novo) | Se não mostra, responder no terminal só é possível após `null`; se mostra, a notificação precisa sumir quando o hook é morto | Spike T1 roda um hook de teste que dorme 30 s e registra o que aparece; os testes de RF-13 cobrem o caminho observado |
| GNOME pode esconder botões até expandir a notificação (risco nº 1 do PRD) | `src/notifier/dbus.rs` (novo) | Aprovar exige 2 cliques | Spike T1 com `gdbus`/zbus mostra 3 ações no GNOME 46; máximo 3 ações; se falhar, o PRD manda antecipar o widget (novo ciclo) |
| Detecção de desconexão do hook depende de o hyper descartar a future do handler quando o cliente fecha a conexão | `src/daemon/permission.rs` (novo) | Notificação ficaria visível até o timeout após resposta no terminal | Teste de integração dedicado (cliente fecha socket → notificação fechada em ≤ 1 s); se falhar, o handler observa o socket via `hyper::upgrade`/task de leitura própria |
| Vários hooks `PermissionRequest` não têm regra de merge documentada | `~/.claude/settings.json` | Outro hook no mesmo evento poderia decidir antes | Hoje não há outro; `install` avisa quando encontra outro handler de `PermissionRequest` |
| `allow` não sobrepõe regra deny/ask (doc) | — | Comportamento correto: Sentinel nunca fura uma deny | Nenhuma ação; registrado como garantia extra de RNF-01 |
| Toolchain: `cargo` ausente, `rustc 1.75` antigo | máquina do autor | Nada compila | Instalar rustup (stable) com ok explícito do usuário antes do Execute |
| RNF-05 pede GNOME e KDE em X11 e Wayland; só há GNOME Wayland disponível | — | KDE/X11 sem teste real | Notifier segue só a spec freedesktop; KDE/X11 ficam em teste manual registrado como não executado |
| Uninstall não restaura um `"hooks": {}` vazio que existia antes | `src/installer/settings.rs` (novo) | JSON difere num caso raro | `install` grava em `$XDG_STATE_HOME/sentinel/install.json` quais chaves vazias existiam e o uninstall as recria |
| serde_json reescreve espaços e indentação do settings | `src/installer/settings.rs` (novo) | Diff textual (não semântico) | RNF-08 é comparação de JSON; indentação de 2 espaços igual à do Claude Code |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Runtime do daemon | tokio + axum + zbus | Usuário: "Async: tokio+axum+zbus (Recommended)"; pedido pendente = `select!` entre clique, timeout, desconexão e shutdown |
| Cliente HTTP do hook | ureq síncrono | Sem runtime async no caminho crítico do hook (≤ 100 ms) |
| Fonte do trecho do Stop | `last_assistant_message`, JSONL como fallback | Doc de hooks: o transcript pode estar atrasado no `Stop` |
| Tipos de `Notification` | `idle_prompt`, `elicitation_dialog`, `elicitation_url_dialog`, `agent_needs_input`; uma notificação de status por sessão com `replaces_id` | Usuário: "Replace per session (Recommended)" |
| Regra do Sempre permitir | Sugestões `addRules` do Claude com `destination: "userSettings"` | AD-001; nada de gerar regra no app |
| Urgência | Permissão = crítica (não expira); status = normal | No GNOME, notificação crítica fica na tela até ação |
| Identificar hooks nossos | `command` aponta para o binário `sentinel` com argumento `hook` | Uninstall remove só o que é nosso sem guardar estado |
| Config | `config.json` (sem toml) | Uma dependência a menos; serde_json já está no projeto |
| Testes | `cargo test`: unit em `render`, `translate`, `settings`, `state`, `transcript`; integração em `tests/` com daemon em porta `0` e `FakeNotifier`; binário real (`CARGO_BIN_EXE_sentinel`) para RF-08 e latência do hook; D-Bus real só em teste `#[ignore]` manual | Toda regra visível roda em camada testada sem desktop |
