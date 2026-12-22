# Abrir pela origem da sessão Design

**Spec**: `.specs/features/abrir-origem/spec.md`
**Status**: Aprovado pelo dono em 21/12
**Mudanças confirmadas pelo dono em 22/12** (AD-048, AD-067)

---

## Architecture Overview

O hook já sobe a cadeia de processos para achar o `claude` (AD-028). Na mesma subida ele lê o ambiente de cada processo e monta a origem, que viaja no corpo do evento. O daemon valida e guarda a origem na sessão. No clique, `focus::open_session` olha a origem antes de qualquer outra coisa.

```mermaid
sequenceDiagram
    participant C as claude (no Orca)
    participant H as sentinel hook
    participant D as daemon
    participant W as widget
    participant O as CLI do Orca
    C->>H: evento (stdin)
    H->>H: sobe a cadeia, lê environ de cada processo
    H->>D: POST /v1/event {claude_pid, origin}
    D->>D: valida e guarda origin na sessão
    W->>D: POST /v1/sessions/{id}/open
    D->>O: worktree show --worktree id:ID
    D->>O: worktree activate --worktree id:ID
    D->>O: terminal list / terminal switch (se vivo e com target)
```

```mermaid
flowchart TD
    A[Abrir] --> B{origem kind = orca?}
    B -- não --> L[AD-028 como hoje, aviso com motivo]
    B -- sim --> C{tem id?}
    C -- não --> D[worktree ps: o mais profundo que contém o diretório]
    C -- sim --> E[worktree show]
    D --> E
    D -- nenhum --> N4[aviso: não achei o worktree]
    E -- inexistente ou arquivado --> N1[aviso: não existe mais]
    E -- sem resposta --> N3[aviso: Orca não respondeu]
    E -- existe --> F[worktree activate]
    F -- ok false --> N5[aviso: Orca recusou]
    F -- ok true --> G{Claude vivo e target?}
    G -- sim --> H[terminal list, terminal switch]
    G -- não --> Z[fim, sem aviso]
    H --> Z
```

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `ProcRoot::chain`, `find_claude`, `is_live_claude` | `src/procinfo.rs` | O hook reaproveita a cadeia; os testes usam o `/proc` falso (`proc_tree`) |
| `worktree_by_path`, `activate_worktree`, `run_with_timeout` | `src/focus.rs` | Mesmo CLI, mesmo timeout de 5 s, mesma regra do worktree mais profundo |
| `fake_orca`, `fake_terminal`, `write_tool` | `src/focus.rs` (testes) | Um CLI falso novo responde `worktree show` e `terminal list/switch`; os helpers de hoje não mudam (AD-067) |
| `escape`, `NotificationSpec` | `src/render.rs`, `src/protocol.rs` | O aviso segue pelo mesmo caminho |
| `touch_session_with` | `src/daemon/state.rs` | A origem entra por um método à parte, para não mexer na assinatura usada em dezenas de testes |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| Hook → daemon | Campo novo `origin` (opcional) em `EventBody` e `PermissionBody`; hook antigo continua válido |
| Daemon → Orca | `orca worktree show`, `worktree activate`, `terminal list`, `terminal switch`, sempre com `--json` e argumentos separados |
| Widget | Não muda: chama `POST /v1/sessions/{id}/open` |

---

## Components

### Origem da sessão (protocolo)

- **Purpose**: o tipo que o hook grava e o daemon guarda; genérico por `kind`.
- **Location**: `src/protocol.rs`
- **Interfaces**:
  - `SessionOrigin { kind: String, id: Option<String>, target: Option<String> }`
  - `SessionOrigin::validated(self) -> Option<SessionOrigin>`: `kind` conhecido (só `orca`), `id` até 512 bytes sem caractere de controle, `target` até 128 bytes só com `0-9`, `a-f`, `-` e `:`.
  - `origin: Option<SessionOrigin>` em `EventBody` e `PermissionBody`, com `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- **Dependencies**: serde.
- **Reuses**: o padrão dos campos `claude_pid` e `claude_starttime`.

### Leitura da origem no hook

- **Purpose**: montar a origem a partir do ambiente dos processos da cadeia.
- **Location**: `src/hook.rs` (`origin_from_chain`) e `src/hook/translate.rs` (os dois corpos recebem a origem).
- **Interfaces**: `origin_from_chain(proc_root: &ProcRoot, claude: ProcId) -> Option<SessionOrigin>`: percorre `claude` e até 15 ancestrais (16 processos no total), lê `<root>/<pid>/environ`, pula o que não abre; o primeiro valor não vazio de cada variável vale (`ORCA_WORKTREE_ID` → `id`, `ORCA_PANE_KEY` → `target`). Devolve `orca` quando alguma das quatro variáveis (`ORCA_WORKTREE_ID`, `ORCA_PANE_KEY`, `ORCA_TERMINAL_HANDLE`, `ORCA_AGENT_SESSION_ID`) existe.
- **Dependencies**: `ProcRoot`.
- **Reuses**: `ProcRoot::chain` (limite de 16 processos no total da AD-028: o processo e até 15 ancestrais).

### Origem guardada na sessão

- **Purpose**: guardar a última origem recebida de cada sessão, só na memória.
- **Location**: `src/daemon/state.rs` (campo e `set_origin`/`origin`), `src/daemon/events.rs` e `src/daemon/permission.rs` (chamam `set_origin(session, body.origin.validated(), body.claude_pid.is_some())` logo depois de `touch_session`).
- **Interfaces**: `State::set_origin(&mut self, session_id: &str, origin: Option<SessionOrigin>, claude_found: bool)` (origem presente troca; ausente com `claude_found` apaga; ausente sem `claude_found` mantém); `Session.origin: Option<SessionOrigin>`; fora do `SessionInfo`, do stream e do `LogEntry`.
- **Reuses**: o modelo de `set_snippet`.

### Abrir sessão do Orca

- **Purpose**: a regra nova do `Abrir` para `kind = orca`.
- **Location**: `src/focus/orca.rs` (novo, declarado em `src/focus.rs` com `mod orca;`), chamado de `focus::open_session` antes do passo de X11. `Target` ganha `origin: Option<SessionOrigin>`; `session_actions::open_session` o preenche.
- **Interfaces**:
  - `async fn open_orca(origin, target, env, notifier) -> FocusOutcome`
  - `enum Probe { Exists, Gone, Unavailable }` e `fn probe_worktree(cli, id) -> Probe` (`worktree show`: `ok: true` e `isArchived` falso é `Exists`; `error.code == "selector_not_found"` ou arquivado é `Gone`; o resto é `Unavailable`)
  - `enum Reason` com `fn text(&self) -> &'static str` (os textos de ABR-40 a ABR-45) e `fn notice(reason, dir) -> String`
  - `fn valid_worktree_id(&str) -> bool`
  - `fn switch_terminal(cli, id, target) -> bool` (P2)
- **Dependencies**: `run_with_timeout`, `worktree_by_path`, `activate_worktree` de `focus.rs`.
- **Reuses**: o CLI resolvido por `FocusEnv::orca_cli`, o timeout de 5 s e a regra de nunca matar o grupo (AD-028).

### Aviso com motivo

- **Purpose**: todo aviso do `Abrir` diz por que não abriu.
- **Location**: `src/focus.rs` (final de `open_session`) e `src/focus/orca.rs` (`Reason`).
- **Interfaces**: os dois caminhos (Orca e de fora) montam o corpo com `Reason::notice`; a cópia do diretório para a área de transferência continua como hoje (ABR-46).

---

## Data Models

```rust
// src/protocol.rs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOrigin {
    pub kind: String,          // "orca"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,    // ORCA_WORKTREE_ID: "<repoId>::<caminho>"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String> // ORCA_PANE_KEY: "<tabId>:<leafId>"
}
```

**Relationships**: uma origem por sessão, trocada a cada evento. O `id` é o mesmo texto que o `worktree ps` chama de `worktreeId`.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| `environ` ilegível ou processo sumiu na subida | O hook pula o processo | Sem origem naquele evento; a sessão segue a AD-028 |
| Origem inválida no corpo | O daemon descarta a origem | Igual a sem origem |
| CLI do Orca ausente | `Reason::NoCli` | Aviso `Não achei o CLI do Orca.` |
| CLI sem resposta em 5 s, ou resposta que não é JSON | `Reason::Unresponsive` | Aviso `O Orca não respondeu.` |
| Worktree sumiu ou arquivado | `Reason::Gone` | Aviso e nada mais |
| `worktree activate` com `ok: false` | `Reason::Refused` | Aviso `O Orca recusou abrir o worktree.` |
| Terminal da origem não existe mais | Nada | O worktree abriu; sem aviso |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| `terminal switch` pode não focar o painel exato, ou nem a aba, com dois agentes no mesmo worktree: só li a documentação e o formato de `terminal list` | `src/focus.rs` (novo ramo) | O terminal exato (P2) seria promessa vazia | T12 prova no desktop, com o OK do dono; sem prova, ABR-20 a ABR-22 saem |
| `ORCA_PANE_KEY`, `ORCA_WORKTREE_ID` e as outras variáveis são internas do Orca, não um contrato documentado (lidas no Orca 1.4.311) | `src/hook.rs` (novo) | Se o Orca as renomear, a origem some | A sessão cai na AD-028 sozinha; o aviso diz o motivo; a tabela de variáveis fica em `docs/widget.md` |
| Chats de bots e workers do Orca não têm `ORCA_WORKTREE_ID`, só `ORCA_AGENT_SESSION_ID` ou `ORCA_TERMINAL_HANDLE` | `src/focus.rs:238` (leitura de hoje) | Sem `id`, o worktree sai do diretório | `worktree ps` e o worktree mais profundo (como hoje); aviso quando nenhum contém o diretório |
| `src/focus.rs` tem 1317 linhas, a maior parte teste | `src/focus.rs` | Mais um ramo inflaria o arquivo | O ramo novo vai para `src/focus/orca.rs`; `focus.rs` só chama |
| O hook roda a cada evento e agora lê até 17 arquivos de `/proc` | `src/hook.rs` | Latência no hook | Leitura de `/proc` é de microssegundos; qualquer erro vira "sem origem" e o hook nunca falha por isso |
| O id do worktree contém o caminho e o nome do dono | `src/daemon/events.rs` | Vazamento em log ou API | A origem fica fora de `GET /v1/sessions`, do stream, de `events.jsonl` e de `status` (ABR-06), com teste |
| `environ` ilegível no hook (risco conhecido da Fase 1; decisão do dono pendente) | `src/hook.rs`, `src/daemon/state.rs` | O hook manda `claude_pid` sem `origin` e o daemon apaga a origem guardada; é coerente com ABR-03/04, mas perde a origem até o próximo evento com marcadores | A Fase 2 não muda o comportamento; fica para o dono decidir se o hook diferencia "não consegui ler" de "li e não tem marcador" |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Onde ler o ambiente | No hook, na hora do evento, pelo `ProcRoot` | Depois que o Claude morre o `environ` some; o hook, descendente do `claude`, sempre o alcança (mesma razão da AD-028) |
| Como a origem entra no estado | `set_origin` à parte de `touch_session_with` | A assinatura de `touch_session_with` aparece em dezenas de testes; um método novo não mexe em nenhum |
| Origem de sessão de fora do Orca | Ausente, não um `kind` "external" | Nada decide por ela hoje; o campo ausente já é "segue a AD-028" |
| Existência do worktree | `worktree show --worktree id:<id>` | Distingue `selector_not_found` de falha do CLI, o que `worktree ps` não faz |
| Achar o worktree sem `id` | `worktree ps`, o mais profundo que contém o diretório | Mesma fonte e mesma regra de hoje; `worktree list` não serve, porque chama o campo de `id` e não de `worktreeId` |
| Aviso | Um texto fixo por motivo, mais o diretório | Teste simples e o dono lê a mesma frase sempre |

> Decisão de projeto: registrada como AD-048 em `.specs/STATE.md`.
