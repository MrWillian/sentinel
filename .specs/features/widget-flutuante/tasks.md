# Widget flutuante Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/widget-flutuante/design.md`
**Status**: Approved
**Approved**: 2026-11-28 - user: "Certo, Tasks aprovadas!"
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: none (sem `AGENTS.md`, `CONTRIBUTING.md` ou CI no repo) - strong defaults applied; estilo e locais copiados de `src/render.rs`, `src/daemon/state.rs` (`#[cfg(test)]`) e `tests/permission_flow.rs`, `tests/install.rs`, `tests/common/mod.rs`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Domínio do daemon (`state.rs`, `protocol.rs`, `stream::diff`, `render.rs`) | unit | Todos os ramos; 1:1 com os ACs; todo edge case listado | `src/**/*.rs` (`#[cfg(test)] mod tests`) | `dev/cargo test --workspace --all-targets` |
| Rotas do daemon (`stream`, `decision`, `session_actions`, `permission`, `events`) | integration | Toda rota: caminho feliz + edge + erro (`400`/`401`/`404`/`409`), com `FakeNotifier` e servidor em `127.0.0.1:0` | `tests/widget_*.rs` | `dev/cargo test --workspace --all-targets` |
| Hook e instalador | integration | Evento novo, malformado e idempotência | `tests/hook_cli.rs`, `tests/install.rs` | `dev/cargo test --workspace --all-targets` |
| Camada pura do widget (`model.rs`, `sse.rs`, `persist.rs`, `api.rs`) | unit | Todos os ramos; 1:1 com os ACs; sem display | `widget/src/*.rs` (`#[cfg(test)] mod tests`) | `dev/cargo test --workspace --all-targets` |
| UI GTK (`ui.rs`, `main.rs`) | none | Walk manual no GNOME 46 Wayland (RNW-09) | - | walk |
| Docs, spikes, Dockerfile, Cargo workspace | none | Build gate | - | build gate only |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tarefas só com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Tarefas com testes de integração | `dev/cargo test --workspace --all-targets` |
| Build | Fim de fase, docs, config | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Phases are ordered and run sequentially - each phase completes before the next begins, and tasks within a phase execute in order.

### Phase 1: Validação do MVP

```
T1 → T2
```

### Phase 2: Fundação e spike D-4

```
T3 → T4 → T5
```

### Phase 3: Contrato e estado do daemon

```
T6 → T7 → T8 → T9 → T10
```

### Phase 4: Stream, fallback e eventos

```
T11 → T12 → T13 → T14 → T15 → T16 → T17
```

### Phase 5: Camada pura do widget

```
T18 → T19 → T20 → T21 → T22 → T23
```

### Phase 6: UI, walks e documentação

```
T24 → T25 → T26
```

---

## Task Breakdown

### T1: Spike T2 do MVP

**What**: Executar a tarefa T2 de `notificador-mvp` (GNOME 46 mostra 3 ações sem expandir; diálogo do terminal em paralelo com o hook que espera) e registrar o resultado.
**Where**: `.specs/features/notificador-mvp/spike.md`
**Depends on**: None
**Reuses**: `.specs/features/notificador-mvp/tasks.md` T2
**Requirement**: WID-15, WID-53

**Done when**:

- [x] `spike.md` responde às duas perguntas da T2 do MVP com o que foi observado
- [x] O hook de teste foi removido (`settings.json` igual ao de antes)
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(spike): record GNOME actions and parallel terminal dialog`

---

### T2: Walk C64 do MVP

**What**: Fazer o walk C64 (pedido real `rm -rf build/` mostra os 3 botões e Negar chega ao agente) e marcar o resultado.
**Where**: `.specs/features/notificador-mvp/verification.md`
**Depends on**: T1
**Reuses**: `.specs/features/notificador-mvp/tasks.md` C64
**Requirement**: WID-21

**Done when**:

- [x] Linha C64 de `verification.md` diz `pass` ou `fail` com o que a tela mostrou
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): walk C64 on GNOME 46`

---

### T3: Workspace Cargo e imagem com GTK4

**What**: Transformar o repo num workspace (`[workspace] members = [".", "widget"]`), criar `widget/` com `main.rs` vazio, trocar a imagem do `dev/cargo` para `sentinel-dev:1.95-gtk` com `libgtk-4-dev` e `libadwaita-1-dev`, e registrar AD-011 em `.specs/STATE.md`.
**Where**: `dev/Dockerfile`
**Depends on**: None
**Reuses**: `dev/cargo`, AD-005
**Requirement**: WID-37

**Done when**:

- [x] `dev/cargo build --workspace` gera `target/debug/sentinel` e `target/debug/sentinel-widget`
- [x] AD-011 escrita (supersede o "um crate" de AD-004 e o "Tauri" de AD-002)
- [x] Todos os testes do MVP passam sem mudança
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `build: cargo workspace with sentinel-widget and GTK4 dev image`

---

### T4: Janela GTK4 vazia

**What**: `sentinel-widget` abre uma `adw::ApplicationWindow` sem decoração de 310 px, arrastável, com as features `gtk4/v4_8` e `libadwaita/v1_2` que compilam na imagem.
**Where**: `widget/src/main.rs`
**Depends on**: T3
**Reuses**: -
**Requirement**: WID-42

**Done when**:

- [x] A janela abre no host GNOME 46 a partir do binário do container
- [x] `ldd target/release/sentinel` não lista `libgtk-4`
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): empty undecorated GTK4 window`

---

### T5: Spike D-4 (sempre no topo)

**What**: Com a janela de T4, testar no GNOME 46 Wayland (a) `GDK_BACKEND=x11` + `_NET_WM_STATE_ABOVE` e (c) Alt+Espaço "Sempre no topo", sobre um navegador em tela cheia; registrar em `spike.md` e em AD-012.
**Where**: `.specs/features/widget-flutuante/spike.md`
**Depends on**: T4
**Reuses**: `src/focus.rs` (x11rb/EWMH)
**Requirement**: WID-43

**Done when**:

- [x] `spike.md` diz qual opção manteve a janela no topo e em que condições
- [x] AD-012 registra a abordagem escolhida
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(spike): always-on-top on GNOME 46 Wayland`

---

### T6: Campos novos no contrato

**What**: `PendingInfo` ganha `id`, `created_at`, `can_always`, `title`, `body`; `SessionInfo` ganha `state`, `state_since`, `snippet`; tipos `StreamEvent` e `RequestEvent`; todos os campos novos com `#[serde(default)]`.
**Where**: `src/protocol.rs`
**Depends on**: None
**Reuses**: tipos atuais
**Requirement**: WID-23, WID-24

**Done when**:

- [x] Teste de contrato desserializa o JSON antigo de `/v1/sessions` e o novo
- [x] `sentinel status` imprime o mesmo texto para o JSON novo
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(protocol): request ids, state and snippet in sessions`

---

### T7: Fase da sessão

**What**: `Phase`, `Phase::after_event`, `Phase::after_resolution`, `phase_since`, `snippet` e `State::state_of`.
**Where**: `src/daemon/state.rs`
**Depends on**: T6
**Reuses**: `render::WAITING_TYPES` (fica `pub`)
**Requirement**: WID-02, WID-03, WID-04, WID-05

**Done when**:

- [x] Um teste por transição de fase, incluindo `Notification` fora de `WAITING_TYPES` e pedido sem decisão
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(state): session phase, phase_since and snippet`

---

### T8: Versão de mudanças e origem da decisão

**What**: `watch` de versão no `State` com `bump()` em toda mutação, `State::subscribe`, `Origin`, `resolve_from` e `origin(id)`.
**Where**: `src/daemon/state.rs`
**Depends on**: T7
**Reuses**: `State::resolve`
**Requirement**: WID-07, WID-14, WID-50

**Done when**:

- [x] Teste por método mutante confere que a versão sobe
- [x] Segunda `resolve_from` devolve `false` e não troca a origem
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(state): change version and decision origin`

---

### T9: Snapshot com campos novos

**What**: `add_pending` guarda `title`/`body` de `render::permission`, `can_always` (regra `addRules`/`allow` e sem sandbox desligado) e `created_at` de relógio; `snapshot` preenche os campos de T6.
**Where**: `src/daemon/state.rs`
**Depends on**: T8
**Reuses**: `render::permission`, `protocol::first_allow_rule`, `render::sandbox_disabled`
**Requirement**: WID-10, WID-12, WID-23

**Done when**:

- [x] Teste de integração: `GET /v1/sessions` traz `title`/`body` iguais aos de `Notifier::show` do mesmo pedido
- [x] `can_always` falso sem sugestão e com `dangerouslyDisableSandbox`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): rendered text, can_always and timestamps in sessions`

---

### T10: Rota de decisão

**What**: `POST /v1/requests/{id}/decision` com `approve`/`deny`/`always`, `200`/`400`/`409`, registrada no router com o middleware de token; `log_fields` passa a usar a origem.
**Where**: `src/daemon/decision.rs`
**Depends on**: T9
**Reuses**: `State::resolve_from`, `permission::response`, `server::auth`
**Requirement**: WID-13, WID-14, WID-16, WID-26, WID-27, WID-28, WID-50

**Done when**:

- [x] Para cada ação, stdout do hook igual ao da notificação
- [x] `409` na segunda decisão, em id inexistente e em `always` sem regra; `400` em ação inválida; `401` sem token
- [x] Log com `source = widget` e `latency_ms`
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): POST /v1/requests/{id}/decision`

---

### T11: Diff de snapshots

**What**: `stream::diff(before, after) -> Vec<StreamEvent>` puro: sessão nova ou mudada → `session`; sessão que sumiu → `gone`; pedido novo → `request pending`; pedido que sumiu → `request resolved`.
**Where**: `src/daemon/stream.rs`
**Depends on**: None
**Reuses**: `SessionsResponse`
**Requirement**: WID-08, WID-15, WID-25

**Done when**:

- [x] Um teste por tipo de evento e um para snapshots iguais (nenhum evento)
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(stream): snapshot diff`

---

### T12: Rota `GET /v1/stream`

**What**: Handler SSE: `snapshot` inicial, diffs a cada versão, `: ping` a cada 15 s, `ClientGuard` com `watch<usize>` de clientes, task de `expire` a cada 30 s; cliente SSE de teste em `tests/common`.
**Where**: `src/daemon/stream.rs`
**Depends on**: T11
**Reuses**: `State::subscribe`, `server::auth`
**Requirement**: WID-07, WID-08, WID-25, WID-26, WID-32

**Done when**:

- [x] Teste: primeiro evento é `snapshot`; pedido novo chega como `request` em até 500 ms
- [x] Teste: sessão expirada chega como `gone`; `401` sem token
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): GET /v1/stream SSE`

---

### T13: Notificação só sem widget

**What**: Fase `quiet` no `permission::handle`: com clientes no stream, sem `show`; quando clientes chega a 0, `ShowTask` com o mesmo prazo da chegada.
**Where**: `src/daemon/permission.rs`
**Depends on**: T12
**Reuses**: `ShowTask`, `PendingGuard`, `wait`, `finish`
**Requirement**: WID-19, WID-20, WID-21, WID-22, WID-33

**Done when**:

- [x] Teste: cliente conectado → nenhum `show`; cliente fecha → `show` do pendente
- [x] Teste: prazo conta da chegada mesmo com `show` tardio; shutdown em `quiet` responde `decision: null`
- [x] Todos os testes do MVP sem mudança
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): skip notifications while a widget is connected`

---

### T14: Abrir e Dispensar pelo widget

**What**: `POST /v1/sessions/{id}/open` e `/dismiss`, extraindo `open_session`/`dismiss_session` de `events::on_event`; `dismiss` põe a fase em `dispensada` e fecha a notificação de status.
**Where**: `src/daemon/session_actions.rs`
**Depends on**: T13
**Reuses**: `events::on_event`, `focus::open_session`
**Requirement**: WID-40, WID-41

**Done when**:

- [x] Teste: `dismiss` chama `Notifier::close` do status e muda `state` para `dispensada`; `404` para sessão desconhecida
- [x] Teste: clique da notificação continua igual
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): open and dismiss session routes`

---

### T15: Hook `UserPromptSubmit`

**What**: O hook encaminha `UserPromptSubmit` para `POST /v1/event`; o daemon marca `rodando` sem notificação.
**Where**: `src/hook.rs`
**Depends on**: T14
**Reuses**: `translate::event_body`, `events::handle`
**Requirement**: WID-29, WID-31

**Done when**:

- [x] Teste: `UserPromptSubmit` → `202`, `state = rodando`, nenhum `show`
- [x] Teste: entrada malformada → exit 0 sem saída
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(hook): forward UserPromptSubmit`

---

### T16: Instalador registra `UserPromptSubmit`

**What**: `UserPromptSubmit` entra em `EVENTS` de `add_hooks`/`remove_hooks`.
**Where**: `src/installer/settings.rs`
**Depends on**: T15
**Reuses**: `add_hooks`, `remove_hooks`
**Requirement**: WID-30

**Done when**:

- [x] Teste: `install` duas vezes deixa um só handler `UserPromptSubmit`; `uninstall` remove
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(install): register UserPromptSubmit hook`

---

### T17: Autostart do widget

**What**: `installer/autostart.rs` cria e remove `~/.config/autostart/sentinel-widget.desktop`; sem o binário ao lado do `sentinel`, reporta e segue.
**Where**: `src/installer/autostart.rs`
**Depends on**: T16
**Reuses**: padrão de `installer/systemd.rs`
**Requirement**: WID-48

**Done when**:

- [x] Teste: install cria o arquivo com `Exec=` absoluto; uninstall remove; binário ausente → relatório sem arquivo
- [x] Gate check passes: full

**Tests**: integration
**Gate**: full

**Commit**: `feat(install): autostart desktop entry for the widget`

---

### T18: Parser SSE

**What**: `sse::Parser::feed` monta `(event, data)` de linhas SSE, ignora comentários e junta `data:` multilinha.
**Where**: `widget/src/sse.rs`
**Depends on**: None
**Reuses**: -
**Requirement**: WID-25, WID-54

**Done when**:

- [x] Testes: evento simples, multilinha, comentário `: ping`, linha partida entre dois `feed`
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): SSE parser`

---

### T19: Modelo e lista

**What**: `Model::apply` (snapshot substitui tudo, `session`, `gone`, `request`) e `Model::view` com ordem de WID-06, rótulos, filtro de `dispensada` e `Nenhuma sessão ativa`.
**Where**: `widget/src/model.rs`
**Depends on**: T18
**Reuses**: `protocol::StreamEvent`
**Requirement**: WID-01, WID-06, WID-09, WID-11, WID-15, WID-49, WID-51, WID-52

**Done when**:

- [x] Um teste por regra listada
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): session model and ordering`

---

### T20: Pílula, tempo, teclas e "Já resolvido"

**What**: `ViewModel` da pílula `N pendentes · M rodando`, tempo no estado, `Model::key` (Enter/Esc/setas) e `mark_resolved` por 2 s.
**Where**: `widget/src/model.rs`
**Depends on**: T19
**Reuses**: `Model`
**Requirement**: WID-01, WID-17, WID-18, WID-44, WID-46

**Done when**:

- [x] Um teste por regra listada, incluindo tecla sem pedido selecionado (nenhuma ação)
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): pill, elapsed time, keys and already-resolved`

---

### T21: Conexão e reconexão

**What**: `sse::connect` com `check` injetável: porta de outro uid ou ausente, `401`, queda e 45 s mudo → `Disconnected` e nova tentativa em 2 s; `Authorization: Bearer` em toda chamada.
**Where**: `widget/src/sse.rs`
**Depends on**: T20
**Reuses**: `portcheck::check`, `token::read`
**Requirement**: WID-35, WID-36, WID-47, WID-54

**Done when**:

- [x] Testes com `check` falso e servidor TCP local de teste para cada caso
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): stream connection with port check and retry`

---

### T22: Cliente das ações

**What**: `api::decide`, `api::open`, `api::dismiss` com token e mapeamento `200`/`409`.
**Where**: `widget/src/api.rs`
**Depends on**: T21
**Reuses**: `ureq`, `token::read`
**Requirement**: WID-13, WID-17

**Done when**:

- [x] Testes contra servidor TCP local: corpo enviado, header, `409` → `AlreadyResolved`
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): decision and session action client`

---

### T23: Posição e modo persistidos

**What**: `persist::load`/`save` de `{x, y, collapsed}` em `$XDG_STATE_HOME/sentinel/widget.json`; arquivo ausente ou inválido → padrão.
**Where**: `widget/src/persist.rs`
**Depends on**: T22
**Reuses**: `Paths`
**Requirement**: WID-38, WID-45

**Done when**:

- [x] Testes: ida e volta, arquivo ausente, JSON inválido, e o arquivo só tem as 3 chaves
- [x] Gate check passes: quick

**Tests**: unit
**Gate**: quick

**Commit**: `feat(widget): persist window position and mode`

---

### T24: UI GTK

**What**: `ui.rs` desenha o `ViewModel` (lista, pedidos com botões, detalhe, pílula, `Daemon parado`), liga botões e teclas a `api`, aplica sempre no topo conforme AD-012. O GTK4 não tem API de keep-above: `GDK_BACKEND=x11` entra antes de iniciar o GTK, e `_NET_WM_STATE_ABOVE` sai num ClientMessage via x11rb depois do map, como em `src/focus.rs`. O walk C43 usa o navegador que o dono usa, em tela cheia, do jeito que ele abre.
**Where**: `widget/src/ui.rs`
**Depends on**: None
**Reuses**: `model`, `sse`, `api`, `persist`
**Requirement**: WID-11, WID-18, WID-39, WID-42, WID-43, WID-44

**Done when**:

- [x] Walk: os 5 walks de Success Criteria da spec registrados em `## Handoff`
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `feat(widget): GTK4 UI`

---

### T25: Medidas e walk final

**What**: Medir RSS do widget aberto e do daemon ocioso, latência clique → hook, e confirmar `ldd` do hook; registrar em `verification.md`.
**Where**: `.specs/features/widget-flutuante/verification.md`
**Depends on**: T24
**Reuses**: -
**Requirement**: WID-34, WID-37

**Done when**:

- [ ] RSS ≤ 80 MB (widget) e ≤ 30 MB (daemon) registrados
- [ ] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(verify): widget resource and latency measurements`

---

### T26: Documentação do widget

**What**: Escrever `docs/widget.md` em português explicando o widget como foi entregue: para que serve, como instalar e iniciar (autostart), estados da sessão e de onde vêm (`UserPromptSubmit`, `Stop`, `Notification`, pedido), decisão pelo widget e a regra "notificação só sem widget", teclado, Abrir sessão e Dispensar, o contrato novo (`/v1/sessions` ampliado, `GET /v1/stream` com exemplos de `snapshot`/`session`/`request`, `POST /v1/requests/{id}/decision`, `/v1/sessions/{id}/open` e `/dismiss`), segurança (token, loopback, dono da porta), arquivos gravados, limites (sempre no topo conforme AD-012, Wayland e AD-003) e como depurar. Cada afirmação confere com o código em `HEAD`.
Também inclui em `docs/`, ao lado do PDF do PRD do MVP, os dois documentos que o dono forneceu, com o mesmo nome de arquivo: `/home/will-cavern/Downloads/PRD Sentinel Widget flutuante (passo 3).md` → `docs/PRD Sentinel Widget flutuante (passo 3).md` e `/home/will-cavern/Downloads/Sentinel — Tutorial de Arquitetura.md` → `docs/Sentinel — Tutorial de Arquitetura.md`. O texto é copiado sem mudança; só os marcadores `[embedded content: …]` (diagramas que não vieram no export) viram diagramas mermaid equivalentes. `docs/widget.md` liga para os dois.
**Where**: `docs/widget.md`
**Depends on**: T25
**Reuses**: `design.md`, `spike.md`, `.specs/STATE.md` AD-011/AD-012, os dois documentos de origem acima, estilo do "Sentinel — Tutorial de Arquitetura"
**Requirement**: WID-01, WID-19, WID-25, WID-43

**Done when**:

- [ ] `docs/widget.md` cobre todos os tópicos de **What**, com diagramas mermaid da arquitetura e do fluxo de um pedido com o widget
- [ ] `docs/` tem o PRD do widget e o tutorial de arquitetura, com texto idêntico ao dos arquivos de origem salvo os marcadores `[embedded content: …]` trocados por mermaid
- [ ] Rotas, campos, códigos de resposta, caminhos de arquivo e rótulos citados conferem com o código em `HEAD`
- [ ] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs: widget flutuante guide`

---

## Checks

**C1** - Snapshot lista cada sessão com `display_name`, estado e tempo no estado (WID-01, P1 Sessões AC 1)
Proof: run unit | test model::tests::view_lists_name_state_and_elapsed ... ok

**C2** - Sessão com pedido pendente tem `state = pede_permissao` (WID-02, P1 Sessões AC 2)
Proof: run unit | test daemon::state::tests::pending_request_means_pede_permissao ... ok

**C3** - `Notification` de um dos 4 tipos leva a `esperando`; `permission_prompt` não muda a fase (WID-03, P1 Sessões AC 3)
Proof: run unit | test daemon::state::tests::waiting_notification_types_mean_esperando ... ok

**C4** - `UserPromptSubmit` e decisão de permissão levam a `rodando` (WID-04, P1 Sessões AC 4)
Proof: run unit | test daemon::state::tests::prompt_or_decision_means_rodando ... ok

**C5** - `Stop` leva a `terminou` (WID-05, P1 Sessões AC 5)
Proof: run unit | test daemon::state::tests::stop_means_terminou ... ok

**C6** - Ordem Pede permissão, Esperando você, Rodando, Terminou; mais antigo primeiro no grupo (WID-06, P1 Sessões AC 6)
Proof: run unit | test model::tests::view_orders_by_state_then_oldest ... ok

**C7** - Pedido novo chega ao stream como `request` em até 500 ms (WID-07, P1 Sessões AC 7)
Proof: run unit | test stream_sends_new_request_within_500ms ... ok

**C8** - Sessão expirada pelo TTL chega como `gone` e sai do modelo (WID-08, P1 Sessões AC 8)
Proof: run unit | test stream_sends_gone_for_expired_session ... ok

**C9** - Rótulos `Pede permissão`, `Esperando você`, `Rodando`, `Terminou` (WID-09, P1 Sessões AC 9)
Proof: run unit | test model::tests::state_labels_in_portuguese ... ok

**C10** - `title`/`body` do pedido em `/v1/sessions` iguais aos de `Notifier::show` (escapes, corte, conteúdo, sandbox) (WID-10, P1 Decidir AC 1)
Proof: run unit | test sessions_request_text_matches_notification ... ok

**C11** - `Sempre permitir` só aparece com `can_always = true` (WID-11, P1 Decidir AC 2)
Proof: run unit | test model::tests::always_button_only_when_can_always ... ok

**C12** - `can_always` falso sem sugestão `addRules`/`allow` e com sandbox desligado (WID-12, P1 Decidir AC 3)
Proof: run unit | test sessions_can_always_false_without_rule_or_with_sandbox_off ... ok

**C13** - Decisão pelo widget produz no stdout do hook a mesma saída da notificação, para as 3 ações (WID-13, P1 Decidir AC 4)
Proof: run unit | test widget_decision_output_matches_notification ... ok

**C14** - Log registra `source = widget` e `latency_ms` (WID-14, P1 Decidir AC 5)
Proof: run unit | test widget_decision_logs_source_widget ... ok

**C15** - Pedido resolvido por timeout, notificação ou desconexão do hook sai do stream como `resolved` (WID-15, P1 Decidir AC 6)
Proof: run unit | test stream_reports_resolution_from_any_path ... ok

**C16** - Segunda decisão recebe `409` e não muda a saída do hook (WID-16, P1 Decidir AC 7)
Proof: run unit | test second_decision_gets_409 ... ok

**C17** - `409` mostra `Já resolvido` por 2 s (WID-17, P1 Decidir AC 8)
Proof: run unit | test model::tests::already_resolved_shows_for_two_seconds ... ok

**C18** - O modelo só gera ação a partir de clique ou tecla sobre um pedido visível (WID-18, P1 Decidir AC 9)
Proof: run unit | test model::tests::no_action_without_visible_selection ... ok

**C19** - Com cliente no stream, pedido novo não chama `Notifier::show` (WID-19, P1 Notificação AC 1)
Proof: run unit | test connected_widget_suppresses_notification ... ok

**C20** - Último cliente cai → pedido pendente gera `show` (WID-20, P1 Notificação AC 2)
Proof: run unit | test last_client_leaving_shows_pending_notification ... ok

**C21** - Sem clientes, notificação como no MVP (WID-21, P1 Notificação AC 3)
Proof: run unit | test no_widget_shows_notification_as_before ... ok

**C22** - Prazo conta da chegada mesmo quando o `show` vem depois da queda do widget (WID-22, P1 Notificação AC 4)
Proof: run unit | test late_fallback_keeps_arrival_deadline ... ok

**C23** - `/v1/sessions` traz os campos novos e mantém os antigos (WID-23, P1 Contrato AC 1)
Proof: run unit | test sessions_has_new_and_old_fields ... ok

**C24** - `sentinel status` imprime o mesmo texto com o JSON novo (WID-24, P1 Contrato AC 2)
Proof: run unit | test status::tests::format_ignores_new_fields ... ok

**C25** - Primeiro evento do stream é `snapshot` com o corpo de `/v1/sessions` (WID-25, P1 Contrato AC 3)
Proof: run unit | test stream_starts_with_snapshot ... ok

**C26** - Stream e rota de decisão sem token → `401` (WID-26, P1 Contrato AC 4)
Proof: run unit | test stream_and_decision_require_token ... ok

**C27** - Ação inválida → `400` e pedido pendente (WID-27, P1 Contrato AC 5)
Proof: run unit | test decision_invalid_action_is_400 ... ok

**C28** - `always` com `can_always = false` → `409` e pedido pendente (WID-28, P1 Contrato AC 6)
Proof: run unit | test decision_always_without_rule_is_409 ... ok

**C29** - `UserPromptSubmit` → `202`, `rodando`, sem notificação (WID-29, P1 Contrato AC 7)
Proof: run unit | test user_prompt_submit_marks_rodando ... ok

**C30** - `install` registra `UserPromptSubmit` uma vez; `uninstall` remove (WID-30, P1 Contrato AC 8)
Proof: run unit | test install_registers_user_prompt_submit_once ... ok

**C31** - `UserPromptSubmit` malformado → exit 0 sem saída (WID-31, P1 Contrato AC 9)
Proof: run unit | test hook_malformed_user_prompt_submit_is_silent ... ok

**C32** - O daemon escuta só em `127.0.0.1` (WID-32, P1 Contrato AC 10)
Proof: run unit | test daemon_listens_on_loopback_only ... ok

**C33** - Testes do MVP passam sem alteração (WID-33, P1 Garantias AC 1)
Proof: `git diff --exit-code 605af4f -- tests/permission_flow.rs tests/event_flow.rs tests/hook_cli.rs tests/daemon_bin.rs tests/status_cli.rs && dev/cargo test --workspace --all-targets`

**C34** - O binário `sentinel` não linka GTK (WID-34, P1 Garantias AC 2)
Proof: `dev/cargo build --release -p sentinel && ! ldd target/release/sentinel | grep -q libgtk`

**C35** - O widget manda `Authorization: Bearer` no stream e nas ações (WID-35, P1 Garantias AC 3)
Proof: run unit | test sse::tests::sends_bearer_token ... ok

**C36** - Porta de outro uid → widget não manda token e fica `Daemon parado` (WID-36, P1 Garantias AC 4)
Proof: run unit | test sse::tests::other_uid_port_sends_no_token ... ok

**C37** - `sentinel-widget` compila no container e abre no host GNOME 46 (WID-37, P1 Garantias AC 5)
Proof: walk - binário de `dev/cargo build --release -p sentinel-widget` abre no host sem instalar pacotes

**C38** - O arquivo do widget guarda só `x`, `y` e `collapsed` (WID-38, P1 Garantias AC 6)
Proof: run unit | test persist::tests::file_holds_only_position_and_mode ... ok

**C39** - Detalhe mostra o `snippet` do `Stop` (RF-11) ou a mensagem da `Notification` (WID-39, P2 Detalhe AC 1)
Proof: run unit | test sessions_snippet_follows_rf11 ... ok

**C40** - `Abrir sessão` chama o comportamento de AD-003 (WID-40, P2 Detalhe AC 2)
Proof: run unit | test open_route_uses_focus_open_session ... ok

**C41** - `Dispensar` muda o estado e fecha a notificação de status (WID-41, P2 Detalhe AC 3)
Proof: run unit | test dismiss_route_closes_status_notification ... ok

**C42** - Janela sem decoração, ~310 px, arrastável (WID-42, P2 Janela AC 1)
Proof: walk - janela abre sem barra de título, ~310 px, e muda de lugar ao arrastar

**C43** - Widget fica no topo sobre navegador em tela cheia conforme AD-012 (WID-43, P2 Janela AC 2)
Proof: walk - widget visível sobre o navegador que o dono usa, em tela cheia, aberto do jeito que ele abre

**C44** - Pílula `N pendentes · M rodando` e clique expande (WID-44, P2 Janela AC 3)
Proof: run unit | test model::tests::pill_counts_pending_and_running ... ok

**C45** - Posição e modo restaurados ao abrir (WID-45, P2 Janela AC 4)
Proof: run unit | test persist::tests::round_trip_position_and_mode ... ok

**C46** - Enter aprova, Esc nega, setas mudam a seleção (WID-46, P2 Janela AC 5)
Proof: run unit | test model::tests::keys_map_to_actions ... ok

**C47** - Daemon parado, `401` ou porta de outro uid → `Daemon parado` e nova tentativa em 2 s (WID-47, P2 Janela AC 6)
Proof: run unit | test sse::tests::retries_every_two_seconds_when_down ... ok

**C48** - `install` cria e `uninstall` remove o `.desktop` de autostart (WID-48, P2 Janela AC 7)
Proof: run unit | test install_creates_and_uninstall_removes_autostart ... ok

**C49** - Rótulos `Aprovar`, `Negar`, `Sempre permitir`, `Abrir sessão`, `Dispensar` (WID-49, P2 Janela AC 8)
Proof: run unit | test model::tests::action_labels_in_portuguese ... ok

**C50** - Widget e notificação ao mesmo tempo: só a primeira decide (WID-50, Edge 1)
Proof: run unit | test widget_and_notification_race_first_wins ... ok

**C51** - Lista vazia mostra `Nenhuma sessão ativa` (WID-51, Edge 2)
Proof: run unit | test model::tests::empty_list_message ... ok

**C52** - Reconexão substitui a lista pelo novo snapshot (WID-52, Edge 3)
Proof: run unit | test model::tests::snapshot_replaces_everything ... ok

**C53** - Resposta no terminal (hook desconecta) tira o pedido do stream (WID-53, Edge 4)
Proof: run unit | test hook_disconnect_resolves_in_stream ... ok

**C54** - 45 s sem dados nem ping → reconecta (WID-54, Edge 5)
Proof: run unit | test sse::tests::silent_stream_reconnects ... ok

---

## Handoff

**Settled mid-build:** Dono (2026-11-29), depois de ver a janela: "Tudo certo com a janela", "Ok, tudo bem" sobre ela não ficar por cima, e "Pode prosseguir para o pr". Os cinco walks de cenário não rodaram: não havia sessão nem pedido. C33 (WID-33) não cobre três testes do MVP que a fase 4 mudou, porque WID-30 e WID-48 pedem comportamento novo no instalador:
- `tests/install.rs` `install_adds_the_hooks_and_preserves_existing` (antes `install_adds_three_hooks_and_preserves_existing`, por volta da linha 158): o esperado passa a juntar o grupo `UserPromptSubmit` do Sentinel ao hook que o fixture já tinha (WID-30).
- `src/installer/settings.rs` `permission_hook_timeout_is_timeout_plus_10` (por volta da linha 172): o laço dos eventos sem timeout inclui `UserPromptSubmit` (WID-30).
- `tests/install.rs` `install_writes_and_enables_user_unit` (por volta da linha 507): `warnings.is_empty()` passou a aceitar só o aviso `widget não encontrado`, porque o binário de teste `/opt/sentinel/bin/sentinel` não tem um `sentinel-widget` ao lado (WID-48). O restante do teste do systemd não mudou.
**Dispatched:** none
**Walked:** C64 em 2026-11-28 no GNOME 46: banner com Aprovar e Negar para `rm -rf build/`; sugestões `addDirectories` e `setMode`, sem `addRules`. Negar não chegou ao daemon. Detalhe em `notificador-mvp/verification.md`. Em 2026-11-29, no mesmo GNOME 46, o `sentinel-widget` desta branch abriu sem barra de título, 310×420, com `Nenhuma sessão ativa` (`GET /v1/sessions` vazio). O dono confirmou a janela. `_NET_WM_STATE` estava vazio: outros apps cobrem a janela, e ao perder o foco ela segue como as outras. WID-43 continua o caso XWayland do AD-012; minimizar ao perder o foco não está na spec. Os walks de pedido real, fechar com pedido aberto, resposta no terminal, navegador em tela cheia e três sessões não foram executados.

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6

Phase 1:  T1 → T2
Phase 2:  T3 → T4 → T5
Phase 3:  T6 → T7 → T8 → T9 → T10
Phase 4:  T11 → T12 → T13 → T14 → T15 → T16 → T17
Phase 5:  T18 → T19 → T20 → T21 → T22 → T23
Phase 6:  T24 → T25 → T26
```

Execution is strictly sequential. 26 tarefas em 6 fases; no Execute vira ~4 lotes de sub-agente (Fases 1–2, 3, 4, 5–6), com oferta antes de despachar.
