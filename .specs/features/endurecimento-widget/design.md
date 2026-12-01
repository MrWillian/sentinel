# Endurecimento do widget Design

**Spec**: `.specs/features/endurecimento-widget/spec.md`
**Context**: `.specs/features/endurecimento-widget/context.md`
**Status**: Approved

---

## Architecture Overview

Quatro mudanças pequenas sobre o que a `widget-flutuante` entregou, mais testes que provam o que já estava certo:

1. **Dono da porta nos cliques (AD-013):** `widget/src/api.rs` ganha o mesmo `check` injetável do `sse.rs`; `post` só lê o token e conecta depois de `Ownership::Mine`.
2. **Ack de exibição (AD-014):** cada pedido pendente no `State` ganha um sinal `seen`. A rota `POST /v1/requests/{id}/seen` liga o sinal. A fase `quiet` do `permission::handle` ganha um quarto ramo: prazo de 3 s desde a chegada sem `seen` → `Quiet::Show`. No widget, o `Model` guarda quais pedidos já foram confirmados, e o `paint` (thread da UI) manda o `seen` dos novos depois de desenhá-los.
3. **Texto da sessão escapado (AD-015):** o `snapshot` aplica `render::escape` ao `display_name` (só na saída; o nome cru continua para o título da notificação, que já escapa, e para o foco de janela). Uma função pura `render::snippet` produz o trecho, já escapado, com a mesma regra do corpo da notificação de status; `events.rs` grava o trecho e o `UserPromptSubmit` limpa.
4. **Testes adversariais (AD-016, AD-017):** `tests/widget_audit.rs` e testes unitários em `persist.rs` e `sse.rs`.

```mermaid
sequenceDiagram
  participant Hook
  participant Perm as permission.rs (quiet)
  participant State
  participant Stream
  participant UI as widget (thread da UI)
  participant Notif as Notifier
  Hook->>Perm: POST /v1/permission
  Perm->>State: add_pending (seen = false)
  State-->>Stream: request pending
  Stream->>UI: event: request
  alt UI viva
    UI->>UI: paint desenha o pedido
    UI->>State: POST /v1/requests/r-41/seen (dono da porta checado)
    State-->>Perm: seen
    Note over Perm: continua em quiet, sem show
  else UI travada (thread do stream viva)
    Note over Perm: 3 s desde a chegada sem seen
    Perm->>Notif: show (prazo de 120 s continua da chegada)
  end
```

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `sse::connect_for(.., check, ..)` | `widget/src/sse.rs:124-160` | Mesmo padrão de `check: impl Fn(u16) -> Ownership` para `api.rs` |
| `portcheck::check` | `src/portcheck.rs:44` | Produção; erro de leitura vira `Ownership::Absent`, como no `sse.rs` |
| `permission::quiet` / `Quiet::Show` | `src/daemon/permission.rs:100-125` | Ganha o ramo do prazo do ack; `show_and_wait` não muda |
| `State::find_public`, `resolve_from` | `src/daemon/state.rs:350-357` | `mark_seen` usa o mesmo `find_public`; nunca chama `resolve` |
| `decision::handle` | `src/daemon/decision.rs` | Modelo para `seen::handle` (409 para inexistente/resolvido) |
| `render::escape`, `render::tail`, `LIMIT`, `WAITING_TYPES` | `src/render.rs:24, 103, 240` | `snippet` e nome escapado |
| `render::status` | `src/render.rs:250-282` | Passa a montar o corpo a partir de `render::snippet` (mesmo texto) |
| `transcript::last_assistant_text` | `src/transcript.rs` | Fallback do `Stop` já usado em `events::notify` |
| `tests/common::Daemon`, `SseClient` | `tests/common/mod.rs:51, 208` | Testes de integração |
| `Model::apply` / `view` | `widget/src/model.rs:54, 118` | Ganha `unseen()` e `mark_seen()` |

### Integration Points

| System | Integration Method |
| ------ | ------------------ |
| `sentinel status` | Lê o `name` já escapado de `/v1/sessions`; formatação não muda |
| Notificação de status/permissão | Continua recebendo o nome cru de `display_name` e escapando no `render` (título igual ao de hoje) |
| Foco de janela (AD-003) | Continua usando o nome cru |

---

## Components

### Sinal `seen` no State

- **Purpose**: Saber se o widget mostrou o pedido (WSEC-06, WSEC-07, WSEC-09).
- **Location**: `src/daemon/state.rs`
- **Interfaces**:
  - `PendingRequest` ganha `seen: watch::Sender<bool>`
  - `State::seen_receiver(id) -> Option<watch::Receiver<bool>>`
  - `State::mark_seen(public_id) -> bool`: `false` para inexistente; marca e retorna `true` para pendente; não chama `bump()` nem `resolve`
- **Reuses**: `find_public`

### Rota `seen`

- **Purpose**: `POST /v1/requests/{id}/seen` (WSEC-08, WSEC-23).
- **Location**: `src/daemon/seen.rs` (novo), registrada em `server.rs` sob o middleware `auth`
- **Interfaces**: sem corpo; `200 {"ok": true}`; `409` inexistente ou já resolvido; `401` sem token (middleware).

### Prazo do ack na fase `quiet`

- **Purpose**: Notificação mesmo com cliente conectado quando a UI não confirma (WSEC-06, WSEC-07, WSEC-10, WSEC-25).
- **Location**: `src/daemon/permission.rs`
- **Interfaces**: `const ACK_WINDOW: Duration = Duration::from_secs(3)`; `quiet` recebe `started` e o `seen_receiver`; novo ramo `_ = sleep_until(started + ACK_WINDOW), if !*seen.borrow()` → `Quiet::Show`. Um `seen` depois do prazo não reverte o `show`. Sem clientes, o caminho atual (show imediato) não muda (WSEC-25).
- **Reuses**: `show_and_wait`, `deadline` da chegada

### Nome escapado na saída

- **Purpose**: WSEC-11, WSEC-12.
- **Location**: `src/daemon/state.rs` (`snapshot`, linha ~394)
- **Interfaces**: `name` usa os escapes de AD-006 (`render::visible(&self.display_name(&s.id)).concat()`), não `render::escape`. `display_name` continua cru.

### Trecho da sessão

- **Purpose**: WSEC-13 a WSEC-16 (WID-39).
- **Location**: `src/render.rs` (`snippet`), `src/daemon/events.rs` (grava)
- **Interfaces**:
  - `pub fn snippet(event: &EventBody, transcript_fallback: Option<&str>) -> Option<String>`: `Stop` → `visible(tail(texto, LIMIT)).concat()` ou `Turno encerrado.`; `Notification` de espera → `visible(message).concat()`; outro → `None`. O escape de markup não entra no trecho.
  - `render::status` aplica o escape de markup no corpo da notificação (`escape` do texto cru). O trecho guardado não passa por esse escape.
  - `events::handle`: `UserPromptSubmit` → `set_snippet(id, None)`; `events::notify` calcula o fallback (já calcula) e chama `set_snippet` antes do `show`
- **Reuses**: `tail`, `escape`, `WAITING_TYPES`, `transcript::last_assistant_text`

### Cliente com dono da porta

- **Purpose**: WSEC-01, WSEC-02, WSEC-03.
- **Location**: `widget/src/api.rs`
- **Interfaces**: `post_with(paths, cfg, path, body, check)`; `decide`, `open`, `dismiss`, `seen` usam `check = owner_of_port` (`portcheck::check` com erro → `Absent`); `Outcome::Down` quando a checagem falha, sem ler o token nem conectar.
- **Reuses**: `sse.rs` (`Ownership`)

### Ack no widget

- **Purpose**: WSEC-05, WSEC-24.
- **Location**: `widget/src/model.rs` (regra), `widget/src/ui.rs` (envio)
- **Interfaces**:
  - `Model::unseen(&self) -> Vec<String>`: pedidos pendentes visíveis ainda não confirmados
  - `Model::mark_seen(id)`; `apply(Snapshot)` limpa o conjunto (reconexão → manda de novo)
  - `ui::paint`, depois de desenhar, pega `unseen()`, marca e manda `api::seen` numa thread; `Outcome::Down` → `down.set(true)` (`Daemon parado`); `409` ignorado
- **Reuses**: thread de `send_decision`

---

## Data Models

```rust
// state.rs
pub struct PendingRequest {
    // ...campos atuais
    pub seen: watch::Sender<bool>,   // false na criação
}

// widget/src/api.rs
pub enum Outcome { Ok, AlreadyResolved, Failed, Down }

// widget/src/model.rs
pub struct Model {
    // ...campos atuais
    seen: HashSet<String>,           // ids já confirmados nesta conexão
}
```

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Porta de outro uid ou sem LISTEN num clique | `Outcome::Down`, nada enviado | `Daemon parado`; o pedido segue pendente |
| `seen` de pedido que não existe mais | `409`, ignorado pelo widget | Nenhum |
| UI travada com pedido novo | Prazo de 3 s → notificação | Pedido aparece como notificação |
| `seen` chega depois do prazo | Notificação fica; primeiro clique decide | Pedido nos dois lugares |
| Daemon reinicia | Snapshot novo limpa o conjunto de vistos; `seen` de ids antigos → `409` | Nenhum |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| `quiet` já tem quatro saídas (decisão, prazo, shutdown, último cliente) | `src/daemon/permission.rs:100-125` | Regressão em WID-19–22 | Ramo novo só leva a `Quiet::Show`, que já existe; testes de `tests/widget_fallback.rs` sem mudança; teste novo para `seen` depois do prazo |
| Testes atuais de `widget_fallback.rs` conectam um cliente SSE que não manda `seen` | `tests/widget_fallback.rs` | O teste "cliente conectado suprime a notificação" passa a ver `show` em 3 s | O teste passa a mandar `seen`; é a única mudança de teste esperada, listada na T3 |
| Testes que comparam `name` com o nome cru | `tests/sessions_fields.rs`, `tests/widget_sessions.rs`, `tests/status_cli.rs` | Só com nomes não ASCII; hoje usam ASCII | Conferir na T4; nomes ASCII não mudam |
| `render::status` passa a usar `snippet` | `src/render.rs:250` | Mudança de texto da notificação de status | Testes atuais de `render::status` sem mudança provam o mesmo texto |
| Teste de SIGKILL do widget precisa de um processo filho | `tests/widget_audit.rs` | Teste frágil | O teste re-executa o próprio binário de teste (`current_exe()` + filtro exato + variável de ambiente) como filho que segura o stream; mata com `Child::kill` |
| Janela de AD-008 entre checagem e conexão | `widget/src/api.rs` | Já aceita | Sem mudança (AD-013) |
| Trecho é texto do agente; só fica em memória | `src/daemon/state.rs` | Nenhum disco | RNW-11 do widget continua; o widget não grava o trecho |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Sinal do ack | `watch::Sender<bool>` por pedido | Pode ser lido antes ou depois de chegar; não exige ordem entre `seen` e o `select!` |
| Onde escapar o nome | Só na saída do `snapshot` | O título da notificação já escapa (VIS-06) e o foco de janela precisa do nome cru |
| Onde mora a regra do trecho | `render::snippet`, puro | Uma regra para a notificação de status e para o widget |
| Quem manda o `seen` | `ui::paint` | É o que prova que a UI desenhou; a thread do stream não manda |
