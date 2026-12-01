# Endurecimento do widget Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/endurecimento-widget/design.md`
**Status**: Approved
**Approved**: 2026-11-30 - user: "Tarefas aprovadas, o Dev II irá realizar a implementação e você ficará encarregado dos reviews, como na entrega passada"
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: none (sem `AGENTS.md`, `CONTRIBUTING.md` ou CI) - strong defaults applied; estilo de `src/render.rs`, `src/daemon/state.rs`, `widget/src/*.rs` (`#[cfg(test)]`) e `tests/widget_fallback.rs`, `tests/decision_route.rs`, `tests/common/mod.rs`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Domínio do daemon (`state.rs`, `render.rs`) | unit | Todos os ramos; 1:1 com os ACs | `src/**/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Rotas e handlers do daemon (`seen.rs`, `permission.rs`, `events.rs`) | integration | Caminho feliz + edge + erro (`401`/`409`), `FakeNotifier`, `127.0.0.1:0` | `tests/widget_audit.rs`, `tests/widget_fallback.rs` | `dev/cargo test --workspace --all-targets` |
| Camada pura do widget (`api.rs`, `model.rs`, `persist.rs`, `sse.rs`) | unit | Todos os ramos; 1:1 com os ACs; sem display | `widget/src/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| UI GTK (`ui.rs`) | none | Walk manual no GNOME 46 Wayland | - | walk |
| Docs, verificação | none | Build gate | - | build gate only |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tarefas só com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Tarefas com testes de integração | `dev/cargo test --workspace --all-targets` |
| Build | Fim de fase, docs, UI | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Phases are ordered and run sequentially - each phase completes before the next begins, and tasks within a phase execute in order.

### Phase 1: Daemon

```
T1 → T2 → T3 → T4 → T5 → T6
```

### Phase 2: Widget

```
T7 → T8 → T9 → T10
```

### Phase 3: Garantias com teste

```
T11 → T12 → T13 → T14
```

### Phase 4: Fechamento

```
T15 → T16
```

---

## Task Breakdown

### T1: Sinal `seen` no State

**What**: `PendingRequest.seen` (`watch::Sender<bool>`), `State::seen_receiver(id)` e `State::mark_seen(public_id) -> bool`, sem resolver o pedido.
**Where**: `src/daemon/state.rs`
**Depends on**: None
**Reuses**: `find_public`
**Requirement**: WSEC-09

**Done when**:

- [x] Testes: `mark_seen` de pendente → `true` e receiver vê `true`; de inexistente → `false`; o pedido continua pendente e `resolve` ainda funciona depois
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(state): seen signal per pending request`

---

### T2: Rota `POST /v1/requests/{id}/seen`

**What**: `seen::handle` registrado no router sob `auth`: `200`, `409` para inexistente ou resolvido.
**Where**: `src/daemon/seen.rs`
**Depends on**: T1
**Reuses**: `decision::handle`
**Requirement**: WSEC-08, WSEC-09, WSEC-23

**Done when**:

- [x] Testes: `seen` de pendente → `200` e o pedido segue pendente; de resolvido e de id desconhecido → `409`; sem token → `401`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): POST /v1/requests/{id}/seen`

---

### T3: Prazo do ack na fase `quiet`

**What**: Ramo de 3 s desde a chegada sem `seen` → `Quiet::Show`; testes de `tests/widget_fallback.rs` que conectam um cliente passam a mandar `seen` (única mudança de teste existente permitida).
**Where**: `src/daemon/permission.rs`
**Depends on**: T2
**Reuses**: `quiet`, `show_and_wait`
**Requirement**: WSEC-06, WSEC-07, WSEC-10, WSEC-25

**Done when**:

- [x] Testes: cliente sem `seen` → `show` entre 3 s e 4 s; `seen` em 1 s → nenhum `show` até o timeout; prazo de 120 s continua da chegada; sem cliente → `show` imediato
- [x] Diff de `tests/widget_fallback.rs` só acrescenta o `seen`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): notify when the widget does not confirm a request in 3 s`

---

### T4: Nome da sessão escapado na saída

**What**: `snapshot` usa `render::escape(display_name)`; `display_name` continua cru para notificação e foco.
**Where**: `src/daemon/state.rs`
**Depends on**: T3
**Reuses**: `render::escape`
**Requirement**: WSEC-11, WSEC-12

**Done when**:

- [x] Testes: `cwd` com U+202E → `name` com `\u{202e}` em `/v1/sessions` e no stream; título da notificação para nome ASCII igual ao de antes
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `fix(daemon): escape session names in sessions and stream`

---

### T5: Regra pura do trecho

**What**: `render::snippet(event, fallback)` com `tail` 200 + `escape`, `Turno encerrado.` e `message` de espera; `render::status` passa a usá-la.
**Where**: `src/render.rs`
**Depends on**: T4
**Reuses**: `tail`, `escape`, `WAITING_TYPES`
**Requirement**: WSEC-13, WSEC-14, WSEC-15

**Done when**:

- [x] Um teste por ramo, incluindo U+2028 no texto e texto com mais de 200 caracteres
- [x] Testes atuais de `render::status` sem mudança
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(render): session snippet rule`

---

### T6: Daemon grava e limpa o trecho

**What**: `events.rs` chama `set_snippet` com `render::snippet` em `Stop`/`Notification` e `set_snippet(None)` em `UserPromptSubmit`.
**Where**: `src/daemon/events.rs`
**Depends on**: T5
**Reuses**: `transcript::last_assistant_text`
**Requirement**: WSEC-13, WSEC-14, WSEC-16

**Done when**:

- [x] Testes: `Stop` com mensagem → snippet em `/v1/sessions`; `Stop` sem mensagem com JSONL → fim do JSONL; sem os dois → `Turno encerrado.`; `UserPromptSubmit` → `null`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `fix(daemon): fill the session snippet (WID-39)`

---

### T7: Dono da porta em toda chamada do widget

**What**: `api::post_with(.., check)`; `Outcome::Down` sem ler token nem conectar quando o dono não é o usuário.
**Where**: `widget/src/api.rs`
**Depends on**: None
**Reuses**: `sse.rs` (`Ownership`), `portcheck::check`
**Requirement**: WSEC-01, WSEC-02

**Done when**:

- [x] Testes: `Ownership::Other` e `Absent` → servidor TCP de teste não recebe conexão e o resultado é `Down`; `Mine` → requisição com `Authorization`
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `fix(widget): check the port owner before every action`

---

### T8: Cliente do `seen`

**What**: `api::seen(paths, cfg, id)` via `post_with`; `409` → `AlreadyResolved`.
**Where**: `widget/src/api.rs`
**Depends on**: T7
**Reuses**: `post_with`
**Requirement**: WSEC-05, WSEC-23

**Done when**:

- [x] Testes: caminho `/v1/requests/r-1/seen` com Bearer; `409` → `AlreadyResolved`
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): seen client`

---

### T9: Regra do ack no modelo

**What**: `Model::unseen`, `Model::mark_seen`; snapshot limpa o conjunto.
**Where**: `widget/src/model.rs`
**Depends on**: T8
**Reuses**: `Model::apply`
**Requirement**: WSEC-05, WSEC-24

**Done when**:

- [x] Testes: pedido novo aparece uma vez em `unseen`; depois de `mark_seen` não aparece; snapshot novo o devolve; pedido resolvido não aparece
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): track which requests were shown`

---

### T10: UI manda o `seen` e mostra `Daemon parado`

**What**: `ui::paint` manda `api::seen` dos `unseen()` depois de desenhar; `Outcome::Down` de qualquer ação liga `Daemon parado`.
**Where**: `widget/src/ui.rs`
**Depends on**: T9
**Reuses**: thread de `send_decision`
**Requirement**: WSEC-03, WSEC-05

**Done when**:

- [x] Walk: com o widget aberto, um pedido real não gera notificação; com `kill -STOP` no widget, a notificação aparece em até 4 s
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): confirm shown requests from the UI thread`

---

### T11: Stream sem token não vaza nem conta

**What**: Teste adversarial: `GET /v1/stream` sem token com pedido pendente → `401`, corpo sem dados do pedido, contagem de clientes igual (pedido seguinte ainda gera notificação).
**Where**: `tests/widget_audit.rs`
**Depends on**: None
**Reuses**: `tests/common`
**Requirement**: WSEC-17

**Done when**:

- [x] Teste passa e falharia se o stream saísse do middleware `auth`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `test(audit): unauthenticated stream leaks nothing`

---

### T12: `always` com sandbox desligado e decisões simultâneas

**What**: Testes adversariais de WSEC-18 e WSEC-19 (duas decisões diferentes disparadas juntas).
**Where**: `tests/widget_audit.rs`
**Depends on**: T11
**Reuses**: `tests/common`, `permission_json`
**Requirement**: WSEC-18, WSEC-19

**Done when**:

- [x] `always` em Bash com `dangerouslyDisableSandbox` → `409`, pedido pendente
- [x] Duas decisões simultâneas: um `200`, um `409`, stdout do hook bate com o `200`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `test(audit): always on unsandboxed bash and concurrent decisions`

---

### T13: Widget morto não aprova

**What**: Teste que re-executa o próprio binário de teste como filho segurando o stream, mata com `Child::kill` e confere `decision` sem `allow` e `show` do pedido.
**Where**: `tests/widget_audit.rs`
**Depends on**: T12
**Reuses**: `tests/common`
**Requirement**: WSEC-20

**Done when**:

- [x] Teste passa; nenhum `allow` no stdout do hook; `show` depois do kill
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `test(audit): killed widget never approves`

---

### T14: Arquivo corrompido e checagem na reconexão

**What**: Testes de `persist::load` com JSON inválido, tipos errados, chaves a mais e números fora de `i32`; teste de `sse` que confere a checagem do dono em cada reconexão.
**Where**: `widget/src/persist.rs`
**Depends on**: T13
**Reuses**: testes atuais de `persist.rs` e `sse.rs`
**Requirement**: WSEC-04, WSEC-21

**Done when**:

- [x] Cada arquivo inválido → `Placement::default()` sem pânico
- [x] Teste de `sse` conta uma chamada de `check` por tentativa de conexão
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `test(audit): corrupted widget.json and port check on reconnect`

---

### T15: `ldd` e walks

**What**: Rodar `ldd` nos dois binários de release, comparar com a lista registrada na fase 6 e fazer os walks de Success Criteria; registrar em `verification.md`.
**Where**: `.specs/features/endurecimento-widget/verification.md`
**Depends on**: None
**Reuses**: `.specs/features/widget-flutuante/verification.md`
**Requirement**: WSEC-22

**Done when**:

- [x] Saída do `ldd` dos dois binários e diferenças (se houver) registradas
- [ ] Walks do `nc` de outro usuário e do `kill -STOP` registrados
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): widget audit ldd and walks`

---

### T16: Documentação da auditoria

**What**: Atualizar `docs/widget.md` (seção de segurança: dono da porta em todo clique, ack de exibição de 3 s, nome e trecho escapados, rota `seen`) e incluir em `docs/` o PRD `docs/PRD Auditoria de seguranca do widget.md`, copiado sem mudança do checkout principal (`/home/will-cavern/orca/projects/sentinel/docs/`), com link a partir de `docs/widget.md`.
**Where**: `docs/widget.md`
**Depends on**: T15
**Reuses**: `design.md`, AD-013 a AD-018
**Requirement**: WSEC-05, WSEC-11

**Done when**:

- [x] `docs/widget.md` descreve as quatro mudanças e cita AD-013 a AD-018
- [x] `docs/PRD Auditoria de seguranca do widget.md` tem texto idêntico ao arquivo de origem
- [x] Rotas, prazos e comportamentos citados conferem com o código em `HEAD`
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs: widget security audit`

---

## Checks

**C1** - Clique só conecta depois de `Ownership::Mine` (WSEC-01, P1 Token AC 1)
Proof: run unit | test api::tests::checks_owner_before_connecting ... ok

**C2** - Porta de outro uid ou ausente: nenhuma conexão e resultado `Down` (WSEC-02, P1 Token AC 2)
Proof: run unit | test api::tests::other_or_absent_owner_sends_nothing ... ok

**C3** - `Down` de uma ação mostra `Daemon parado` (WSEC-03, P1 Token AC 3)
Proof: walk - com o daemon parado e `nc -l 127.0.0.1 7777` de outro usuário, clicar Negar mostra `Daemon parado` e o `nc` não recebe nada

**C4** - O stream checa o dono em cada reconexão (WSEC-04, P1 Token AC 4)
Proof: run unit | test sse::tests::checks_owner_on_every_reconnect ... ok

**C5** - Cada pedido novo aparece uma vez em `unseen` e volta depois de um snapshot (WSEC-05, P1 Visível AC 1)
Proof: run unit | test model::tests::unseen_lists_each_new_request_once ... ok

**C6** - Cliente conectado sem `seen`: `show` entre 3 s e 4 s (WSEC-06, P1 Visível AC 2)
Proof: run unit | test unacknowledged_request_is_shown_after_3s ... ok

**C7** - `seen` em até 3 s: nenhum `show` (WSEC-07, P1 Visível AC 3)
Proof: run unit | test acknowledged_request_is_not_shown ... ok
Proof: run unit | test daemon::state::tests::mark_seen_before_subscribe_sticks ... ok

**C8** - `seen` de pedido inexistente ou resolvido → `409` (WSEC-08, P1 Visível AC 4)
Proof: run unit | test seen_unknown_or_resolved_is_409 ... ok

**C9** - `seen` não resolve o pedido (WSEC-09, P1 Visível AC 5)
Proof: run unit | test daemon::state::tests::mark_seen_keeps_request_pending ... ok

**C10** - Timeout conta da chegada quando a notificação sai pelo prazo do ack (WSEC-10, P1 Visível AC 6)
Proof: run unit | test ack_fallback_keeps_arrival_deadline ... ok

**C11** - `name` escapado em `/v1/sessions` e no stream (WSEC-11, P1 Texto AC 1)
Proof: run unit | test session_name_is_escaped_in_sessions_and_stream ... ok

**C12** - Título da notificação igual ao de antes para nome ASCII (WSEC-12, P1 Texto AC 2)
Proof: run unit | test ascii_session_name_keeps_notification_title ... ok

**C13** - `Stop`: fim da mensagem, fallback do JSONL ou `Turno encerrado.` (WSEC-13, P1 Texto AC 3)
Proof: run unit | test stop_fills_snippet_per_rf11 ... ok

**C14** - `Notification` de espera: `snippet` é a `message` (WSEC-14, P1 Texto AC 4)
Proof: run unit | test waiting_notification_stores_each_message ... ok

**C15** - `snippet` sai com escapes de AD-006 (WSEC-15, P1 Texto AC 5)
Proof: run unit | test stored_snippet_uses_visible_escapes ... ok

**C16** - `UserPromptSubmit` limpa o `snippet` (WSEC-16, P1 Texto AC 6)
Proof: run unit | test user_prompt_submit_clears_snippet ... ok

**C17** - Stream sem token → `401`, sem dados do pedido, contagem igual (WSEC-17, P2 Garantias AC 1)
Proof: run unit | test unauthenticated_stream_leaks_nothing ... ok

**C18** - `always` com sandbox desligado → `409`, pedido pendente (WSEC-18, P2 Garantias AC 2)
Proof: run unit | test always_on_unsandboxed_bash_is_409 ... ok

**C19** - Duas decisões simultâneas: um `200`, um `409`, hook bate com o `200` (WSEC-19, P2 Garantias AC 3)
Proof: run unit | test concurrent_decisions_one_wins ... ok

**C20** - Widget morto: sem `allow`, notificação aparece (WSEC-20, P2 Garantias AC 4)
Proof: run unit | test killed_widget_never_approves ... ok

**C21** - `widget.json` inválido → padrão, sem pânico (WSEC-21, P3 AC 1)
Proof: run unit | test persist::tests::corrupted_files_use_the_default ... ok

**C22** - `sentinel` sem `libgtk-4`; `sentinel-widget` só com as bibliotecas registradas (WSEC-22, P3 AC 2)
Proof: `dev/cargo build --release --workspace && ! ldd target/release/sentinel | grep -q libgtk-4 && test "$(readelf -d target/release/sentinel-widget | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | sort)" = "$(printf '%s\n' ld-linux-x86-64.so.2 libadwaita-1.so.0 libc.so.6 libgcc_s.so.1 libgio-2.0.so.0 libglib-2.0.so.0 libgobject-2.0.so.0 libgtk-4.so.1 | sort)"`

**C23** - `seen` de id de antes de reiniciar o daemon → `409`, sem erro visível (WSEC-23, Edge 1)
Proof: run unit | test api::tests::seen_conflict_is_already_resolved ... ok
Proof: run unit | test ui::tests::seen_conflict_is_not_announced ... ok

**C24** - Reconexão manda `seen` de novo (WSEC-24, Edge 2)
Proof: run unit | test model::tests::snapshot_resets_seen ... ok

**C25** - Sem cliente no stream, notificação imediata (WSEC-25, Edge 3)
Proof: run unit | test no_client_shows_without_ack_wait ... ok

---

## Handoff

**Settled mid-build:** none
**Dispatched:** Verifier for endurecimento-widget after T16. No screen capture is cited, so no screens pass.
**Walked:** On 2026-12-01 the owner triggered `curl -I https://example.com` against the phase-4 daemon. With `sentinel-widget` running, the request stayed on the widget and Sentinel showed no notification (a Claude Code banner was set aside). Then `kill -STOP` on pid 271011 froze the widget, the same trigger showed Sentinel's notification with Aprovar and Negar, and `kill -CONT` resumed it. The `nc` walk (another uid on 127.0.0.1:7777) was not run.

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4

Phase 1:  T1 → T2 → T3 → T4 → T5 → T6
Phase 2:  T7 → T8 → T9 → T10
Phase 3:  T11 → T12 → T13 → T14
Phase 4:  T15 → T16
```

Execution is strictly sequential. 16 tarefas em 4 fases; com o fluxo do dono, um PR por fase (empilhados).
