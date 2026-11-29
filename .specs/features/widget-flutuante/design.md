# Widget flutuante Design

**Spec**: `.specs/features/widget-flutuante/spec.md`
**Context**: `.specs/features/widget-flutuante/context.md`
**Status**: Approved

---

## Architecture Overview

O daemon ganha um **hub de mudanças** dentro do `State`: toda mutação incrementa uma versão num `watch`. Cada cliente de `GET /v1/stream` acorda nessa versão, tira um snapshot e envia só o que mudou desde o último (diff puro, testado). O mesmo `watch` de contagem de clientes diz ao handler de permissão se deve mostrar notificação (D-1 c). Decisões do widget entram por `POST /v1/requests/{id}/decision` e caem no mesmo `State::resolve` do clique da notificação, marcado com a origem `widget`.

O widget é um binário GTK4 separado. Uma thread lê o SSE com `ureq` e manda eventos para o loop do GTK por canal; toda regra que muda o que aparece (estado, ordem, filtro, pílula, rótulos, tempo, seleção) vive num `model.rs` puro, testado sem display. A UI GTK só desenha o `ViewModel`.

```mermaid
flowchart LR
  CC[Claude Code] -->|PermissionRequest| H[sentinel hook]
  CC -->|Stop / Notification / UserPromptSubmit| H
  H -->|POST /v1/permission| P[permission.rs]
  H -->|POST /v1/event| E[events.rs]
  P --> S[(State + versão)]
  E --> S
  S -->|watch versão| ST[stream.rs SSE]
  ST -->|snapshot / session / request| W[sentinel-widget]
  W -->|POST /v1/requests/id/decision| D[decision.rs]
  W -->|POST /v1/sessions/id/open, dismiss| SA[session_actions.rs]
  D -->|resolve origem widget| S
  ST -->|watch clientes| P
  P -.->|só sem clientes| N[Notifier D-Bus]
```

Sequência de um pedido com widget conectado, e a queda do widget:

```mermaid
sequenceDiagram
  participant Hook
  participant Perm as permission.rs
  participant State
  participant Stream as stream.rs
  participant Widget
  participant Notif as Notifier
  Hook->>Perm: POST /v1/permission
  Perm->>State: add_pending (versão+1)
  Note over Perm: clientes > 0 → sem show
  State-->>Stream: versão mudou
  Stream->>Widget: event: request (pending)
  alt usuário clica no widget
    Widget->>State: POST decision → resolve(id, Approve, widget)
    State-->>Perm: oneshot
    Perm-->>Hook: DecisionResponse (igual à notificação)
    Stream->>Widget: event: request (resolved)
  else widget cai
    Stream->>State: clientes = 0
    State-->>Perm: watch clientes = 0
    Perm->>Notif: show (prazo continua da chegada)
  end
```

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `render::permission` | `src/render.rs:206` | Daemon renderiza `title`/`body`/regra de cada pedido uma vez e manda pronto no stream (WID-10): o widget nunca reimplementa escapes nem corte |
| `render::status` + `WAITING_TYPES` | `src/render.rs:240-282` | Mesma regra do `snippet` (WID-39) e de quais `Notification` contam como "esperando" (WID-03) |
| `protocol::first_allow_rule` | `src/protocol.rs` | Base de `can_always` (WID-12), junto com `sandbox_disabled` de `render.rs:149` (fica `pub(crate)`) |
| `State::resolve` | `src/daemon/state.rs:149` | Única porta de decisão; primeira vence (WID-16, WID-50) |
| `permission::response` / `log_fields` | `src/daemon/permission.rs:208-240` | Mesma saída do hook para widget e notificação (WID-13); `log_fields` passa a ler a origem |
| `events::on_event` (`open`, `dismiss`) | `src/daemon/events.rs:62-102` | Extrair `open_session(app, id)` e `dismiss_session(app, id)` para o clique da notificação e as rotas do widget usarem o mesmo código (WID-40, WID-41) |
| `server::auth` | `src/daemon/server.rs:119` | Novas rotas entram no mesmo `Router` com o middleware (WID-26) |
| `portcheck::check`, `token::read`, `Paths`, `Config` | `src/portcheck.rs`, `src/token.rs`, `src/config.rs` | Widget reusa como biblioteca (WID-35, WID-36) |
| `installer::settings::add_hooks` / `remove_hooks` | `src/installer/settings.rs:40-110` | `UserPromptSubmit` entra em `EVENTS` (WID-30) |
| `installer::systemd` | `src/installer/systemd.rs` | Padrão para o novo `installer/autostart.rs` (WID-48) |
| `FakeNotifier`, `tests/common::Daemon` | `src/notifier/mod.rs`, `tests/common/mod.rs` | Testes de integração do stream e da decisão; ganha `stream()` (cliente SSE de teste) |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Claude Code | Novo hook `UserPromptSubmit` no `settings.json`; hook encaminha para `POST /v1/event` com o mesmo timeout de 80 ms |
| `sentinel status` | Lê `/v1/sessions` com campos novos; `SessionInfo`/`PendingInfo` ganham campos com `#[serde(default)]`, a formatação não muda (WID-24) |
| GNOME / Mutter | Janela GTK4; sempre no topo conforme o spike D-4 |
| `~/.config/autostart` | `sentinel-widget.desktop` criado/removido pelo instalador |

---

## Components

### Hub de mudanças (State)

- **Purpose**: Avisar o stream de toda mutação de sessão ou pedido sem depender de cada handler lembrar.
- **Location**: `src/daemon/state.rs` (modificar)
- **Interfaces**:
  - `State::new(ttl) -> State` cria também `watch::Sender<u64>`
  - `State::subscribe() -> watch::Receiver<u64>`
  - cada método que muda sessões ou pedidos (`touch_session`, `add_pending`, `resolve`, `remove_pending`, `expire`, `set_snippet`, `dismiss`) chama `self.bump()`
  - `State::resolve_from(id, Resolution, Origin) -> bool`; `resolve` vira `resolve_from(.., Origin::Notification)`
  - `State::origin(id) -> Origin`
- **Dependencies**: `tokio::sync::watch`
- **Reuses**: o `Mutex<State>` atual; `send_replace` não precisa de `await`

### Estado da sessão

- **Purpose**: Derivar `pede_permissao | esperando | rodando | terminou | dispensada` e `state_since` (WID-02–05, WID-41).
- **Location**: `src/daemon/state.rs` (modificar) — `Session` ganha `phase: Phase`, `phase_since: Instant`, `snippet: Option<String>`
- **Interfaces**:
  - `Phase::after_event(hook_event, notification_type) -> Option<Phase>`: `Stop` → `Terminou`; `Notification` com tipo em `WAITING_TYPES` → `Esperando`; `UserPromptSubmit` → `Rodando`; qualquer outro → `None` (fase anterior fica)
  - `Phase::after_resolution(Resolution) -> Phase`: `Approve|Deny|Always` → `Rodando`; demais → `Esperando` (o Claude Code passa a perguntar no terminal)
  - `State::state_of(session) -> &'static str`: `pede_permissao` quando há pendente, senão a fase
- **Reuses**: `WAITING_TYPES` vira `pub` em `render.rs`

### Contrato ampliado

- **Purpose**: Campos novos de `/v1/sessions` e do stream (WID-23, WID-25).
- **Location**: `src/protocol.rs` (modificar)
- **Interfaces**: ver Data Models. Campos novos com `#[serde(default)]` para o `status` antigo continuar lendo.

### Stream SSE

- **Purpose**: `GET /v1/stream` com snapshot inicial, diffs, keep-alive e contagem de clientes (WID-07, WID-08, WID-25).
- **Location**: `src/daemon/stream.rs` (novo)
- **Interfaces**:
  - `pub(crate) async fn handle(State<App>) -> Sse<impl Stream<Item = Result<Event, Infallible>>>`
  - `pub fn diff(before: &SessionsResponse, after: &SessionsResponse) -> Vec<StreamEvent>` (puro)
  - `ClientGuard` incrementa `Ctx::clients: watch::Sender<usize>` ao abrir e decrementa no `Drop`
- **Dependencies**: `axum::response::sse` (feature padrão do axum 0.8), `futures_util::stream::unfold`
- **Reuses**: `State::snapshot`; `KeepAlive` com `: ping` a cada 15 s

### Expiração periódica

- **Purpose**: Sessão que expira sem nenhuma chamada HTTP também sai do stream (WID-08).
- **Location**: `src/daemon/server.rs` (modificar) — task que chama `State::expire` a cada 30 s
- **Reuses**: `State::expire`

### Handler de permissão com fallback

- **Purpose**: Não mostrar notificação com widget conectado e mostrar quando o último cai (WID-19–22).
- **Location**: `src/daemon/permission.rs` (modificar)
- **Interfaces**: `handle` passa a ter duas fases: `quiet` (há clientes: `select!` entre oneshot, prazo, shutdown e `clients == 0`) e a fase atual (`ShowTask` + `wait`). O prazo é o mesmo `deadline` calculado na chegada.
- **Reuses**: `ShowTask`, `PendingGuard`, `wait`, `finish`; `log_fields(resolution, origin)`

### Rota de decisão

- **Purpose**: `POST /v1/requests/{id}/decision` (WID-13, WID-14, WID-16, WID-27, WID-28).
- **Location**: `src/daemon/decision.rs` (novo)
- **Interfaces**: corpo `{"action": "approve"|"deny"|"always"}` → `200 {"ok": true}`; `400` ação inválida; `409` inexistente, resolvido ou `always` sem `can_always`.
- **Reuses**: `State::resolve_from(.., Origin::Widget)`

### Ações de sessão

- **Purpose**: `POST /v1/sessions/{id}/open` e `/dismiss` (WID-40, WID-41).
- **Location**: `src/daemon/session_actions.rs` (novo), extraindo de `events::on_event`
- **Interfaces**: `open_session(app, id)`, `dismiss_session(app, id)`; `404` para sessão desconhecida, `202` para `open`, `200` para `dismiss`.

### Hook `UserPromptSubmit`

- **Purpose**: Marcar `rodando` (WID-29–31).
- **Location**: `src/hook.rs` (modificar: `"Stop" | "Notification" | "UserPromptSubmit"`), `src/installer/settings.rs` (`EVENTS`)
- **Reuses**: `translate::event_body`, `EVENT_TIMEOUT`

### Autostart

- **Purpose**: `.desktop` em `~/.config/autostart` (WID-48).
- **Location**: `src/installer/autostart.rs` (novo), chamado por `installer::install/uninstall`
- **Interfaces**: `desktop_text(widget_exe) -> String`, `install(paths, sentinel_exe, sys)`, `uninstall(paths, sys)`. O binário do widget é procurado ao lado do `sentinel`; ausente, o install reporta `widget não encontrado, autostart não criado` e segue.

### Crate `sentinel-widget`

- **Purpose**: Binário GTK4 (D-2, D-3).
- **Location**: `widget/` (novo membro do workspace; o `Cargo.toml` raiz ganha `[workspace] members = [".", "widget"]`)
- **Módulos**:
  - `widget/src/model.rs` (puro): `Model::apply(StreamEvent)`, `Model::view(now) -> ViewModel` (filtra `dispensada`, ordena por WID-06, rótulos WID-09/49, tempo `agora`/`3 min`/`1 h 5 min`, pílula `N pendentes · M rodando`, `Nenhuma sessão ativa`), `Model::select_next/prev`, `Model::key(Key) -> Option<Action>` (WID-46), `Model::mark_resolved(id, now)` para `Já resolvido` por 2 s.
  - `widget/src/sse.rs` (puro + I/O fino): `Parser::feed(&str) -> Vec<(event, data)>`; `connect(paths, cfg, tx)` em thread: `portcheck::check` → `token::read` → `GET /v1/stream` com `ureq` → linhas → `tx`. Queda, `401`, porta de outro uid ou 45 s sem bytes → `Disconnected` e nova tentativa em 2 s.
  - `widget/src/api.rs`: `decide(id, action)`, `open(session)`, `dismiss(session)` via `ureq`, em thread.
  - `widget/src/persist.rs`: lê/grava `$XDG_STATE_HOME/sentinel/widget.json` `{x, y, collapsed}` (WID-45, WID-38).
  - `widget/src/ui.rs`: GTK4 + libadwaita; janela sem decoração, 310 px, arrastável, pílula, teclas; chama `model.view()` a cada evento e a cada 30 s (tempo no estado).
  - `widget/src/main.rs`: `adw::Application`, liga `sse` → `glib` canal → `ui`.

---

## Data Models

```rust
// src/protocol.rs — /v1/sessions e snapshot do stream
pub struct PendingInfo {
    pub tool: String,
    pub subject: String,
    #[serde(default)] pub id: String,          // "r-41"
    #[serde(default)] pub created_at: String,  // RFC 3339 UTC
    #[serde(default)] pub can_always: bool,
    #[serde(default)] pub title: String,       // render::permission(..).title
    #[serde(default)] pub body: String,        // render::permission(..).body
}
pub struct SessionInfo {
    pub id: String, pub name: String, pub cwd: String, pub last_event: String,
    pub pending: Vec<PendingInfo>,
    #[serde(default)] pub state: String,        // pede_permissao|esperando|rodando|terminou|dispensada
    #[serde(default)] pub state_since: String,  // RFC 3339 UTC
    #[serde(default)] pub snippet: Option<String>,
}

// eventos do stream (event: <type>, data: JSON)
pub enum StreamEvent {
    Snapshot(SessionsResponse),
    Session(SessionInfo),                        // inclui pending
    SessionGone { id: String },                  // {"id": .., "status": "gone"}
    Request(RequestEvent),
}
pub struct RequestEvent {                        // exemplo do PRD + title/body
    pub id: String, pub session_id: String, pub tool: String, pub subject: String,
    pub title: String, pub body: String,
    pub created_at: String, pub can_always: bool,
    pub status: String,                          // pending | resolved
}

pub enum Origin { Notification, Widget }         // State; entra no log como source
```

`created_at`/`state_since` vêm de um `SystemTime` gravado junto com o `Instant` (o `Instant` continua para prazos e TTL).

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Widget cai com pedidos abertos | `ClientGuard::drop` zera clientes; handlers em `quiet` passam a mostrar notificação | Notificação aparece; prazo segue da chegada |
| Daemon parado, `401`, porta de outro uid | Thread SSE emite `Disconnected`, retenta em 2 s; nada é decidido | `Daemon parado` |
| Stream mudo 45 s | Leitura com timeout → reconecta, substitui lista pelo novo snapshot | Lista volta sozinha |
| Clique em pedido já resolvido | `409` → `mark_resolved` | `Já resolvido` por 2 s |
| `always` sem regra | `409`, pedido pendente | Botão nem aparece (só chamada manual) |
| Corpo inválido em RD-02 | `400`, pedido pendente | — |
| `UserPromptSubmit` malformado | Hook sai 0 sem saída (RF-20) | Nenhum |
| Cliente SSE lento | `watch` guarda só a última versão; o cliente recebe o diff até o estado atual | Nenhum evento acumula na memória do daemon |
| Binário do widget ausente no install | Reporta e não cria autostart | Hooks e daemon instalados normalmente |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| `permission::handle` já é uma corrida delicada (show, prazo, shutdown, `Drop`) | `src/daemon/permission.rs:20-85` | Regressão em RF-21/22, cliques antecipados ou fechamento após shutdown | A fase `quiet` só envolve a atual; testes do MVP inalterados (WID-33) + testes novos para queda do widget no meio do prazo e shutdown em `quiet` |
| Mutação nova esquecida sem `bump()` | `src/daemon/state.rs` | Widget fica desatualizado | `bump` dentro de cada método público que muda o estado; teste unitário por método que confere a versão |
| `log_fields` hoje grava sempre `source = notification` | `src/daemon/permission.rs:234` | Métrica do PRD errada | `log_fields(resolution, origin)` com teste para as duas origens |
| `sentinel status` desserializa com struct estrita | `src/status.rs`, `src/protocol.rs:85-104` | Status quebrar com campos novos | Campos novos com `#[serde(default)]`; teste de contrato com o JSON antigo e o novo (WID-24) |
| GTK4 no Debian bookworm é 4.8 e libadwaita 1.2; host GNOME 46 tem 4.14/1.5 | `dev/Dockerfile` | Crates `gtk4`/`libadwaita` podem exigir versão maior | Fixar features `v4_8`/`v1_2`; T5 confirma a versão de crate que compila na imagem antes de qualquer UI. **Incerto**: não verifiquei qual versão de `gtk4-rs` ainda suporta 4.8 |
| Imagem `sentinel-dev:1.95-dbus` é reusada pelo nome | `dev/cargo:7` | Imagem antiga sem GTK continua em cache | Nova tag `sentinel-dev:1.95-gtk` no `dev/cargo` |
| Widget depende do crate `sentinel` inteiro (tokio, axum, zbus, x11rb) | `widget/Cargo.toml` | Build mais longo; RSS do widget | O widget só usa `protocol`, `config`, `token`, `portcheck`; código morto não é carregado. Medir RSS no walk (meta ≤ 80 MB); se passar, extrair `sentinel-core` num ciclo próprio |
| Sempre no topo no Wayland pode não funcionar | GNOME/Mutter | WID-43 não atendido | Spike D-4 (T3) antes da UI; WID-43 é `WHERE` |
| Teste do dono da porta no widget | `src/portcheck.rs` | Widget mandar token a outro uid | Reusa `portcheck::check` antes de cada conexão (WID-36), com teste unitário injetando `Ownership::Other` |
| Validação do MVP incompleta (T2, C64) | `.specs/features/notificador-mvp/verification.md:72` | Comportamento do diálogo paralelo afeta WID-15/WID-53 | T1 e T2 deste plano |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Como o stream sabe o que mudou | Versão em `watch` dentro do `State` + diff de snapshots por cliente | Nenhum handler precisa lembrar de publicar; cliente lento não acumula fila; o diff é puro e testável. Alternativa (b) `broadcast` de eventos publicados em cada handler: mais barato, mas cada novo caminho de mutação é um bug em potencial e `Lagged` exige resync |
| Onde o texto do pedido é montado | No daemon, por `render::permission`, enviado como `title`/`body` | Uma única implementação de escapes e cortes (AD-006/009/010); o widget não importa `render` |
| Cliente HTTP do widget | `ureq` em threads + canal para o GTK | Sem tokio no widget; mesmo cliente do hook |
| Fase depois de pedido sem decisão (timeout, fechado, desconexão) | `esperando` | O Claude Code passa a perguntar no terminal. Dono (2026-11-28): "Esperando você (Recommended)" |
| `Dispensar` | Fase `dispensada`; widget esconde a sessão até o próximo evento dela | Dono (2026-11-28): "Esconde até o próximo evento (Recommended)" |
| `Notification` de tipo fora de `WAITING_TYPES` | Não muda a fase | Mantém "`permission_prompt` continua ignorado" do PRD |
| Workspace | Pacote raiz continua `sentinel`; `widget/` é membro | Não move arquivos do MVP; `dev/cargo test --workspace` |

> **Project-level decisions:** AD-011 (stack e workspace: supersede o "um crate" de AD-004 e o "Tauri" de AD-002) entra em `.specs/STATE.md` na T3. AD-012 (resultado do spike D-4) entra na T5. A T4 é só a janela vazia.
