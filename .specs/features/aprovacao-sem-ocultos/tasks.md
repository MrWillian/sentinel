# Aprovação sem ocultos Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: nenhum - mudanças pontuais em `render`, `daemon::state`, `daemon::server` e `notifier`; decisões em AD-009 e AD-010
**Status**: Approved
**Approved**: 2026-11-22 - user: "approve the tasks, i agree, but just dont change, make it"
**Build**: `dev/cargo build --all-targets; dev/cargo clippy --all-targets -- -D warnings; dev/cargo fmt --check`
**Run unit**: `dev/cargo test --all-targets 2>&1`

Toda chamada a `cargo` passa por `dev/cargo` (container, AD-005). Os nomes de teste citados nas Checks são contrato: cada task cria o teste com exatamente esse nome. `cargo test` imprime `test <caminho>::<nome> ... ok` para testes da lib e `test <nome> ... ok` para `tests/*.rs`.

**Teste existente que muda (T8):** `signals_follow_new_owner_of_notifications_name` (`tests/daemon_bin.rs`, prova de C5 da endurecimento-aprovacao) hoje espera que um pedido mostrado pelo servidor antigo seja aprovado pelo servidor novo. VIS-17 faz esse pedido responder `{ "decision": null }` na troca de dono. O teste passa a provar SEC-05 com um pedido novo: depois da troca, o pedido antigo responde `null`; um pedido mostrado pelo segundo servidor ignora `approve` do primeiro e aceita `approve` do segundo. O nome do teste continua o mesmo.

---

## Test Coverage Matrix

> Herdada de `.specs/features/endurecimento-aprovacao/tasks.md` (mesmo repositório, mesmo runner). Guidelines found: none - strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras visíveis (`render`) | unit | Todos os ramos; 1:1 com os ACs; todos os edge cases listados | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| Estado em memória (`daemon::state`) | unit | Cada transição: clique `early` dentro e fora do prazo, esquecer ids na troca de dono | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| Fluxo do daemon com `FakeNotifier` (`daemon::server`, `permission`, `events`) | integration | Resposta HTTP, log e notificações por caminho: mostrado, `Notify` em curso, status | `tests/permission_flow.rs`, `tests/event_flow.rs` | `dev/cargo test --all-targets` |
| `notifier/dbus` (troca de dono) | integration | Barramento privado: troca de dono gera o evento; clique velho não aprova | `tests/daemon_bin.rs` | `dev/cargo test --all-targets` |

## Gate Check Commands

> Os mesmos da endurecimento-aprovacao.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com testes unit | `dev/cargo test --lib` |
| Full | Tasks com testes de integração | `dev/cargo test --all-targets` |
| Build | Fim de fase | `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets` |

---

## Execution Plan

Fases em sequência; dentro da fase, tasks em ordem. Setas = `Depends on` dentro da fase.

### Phase 1: Texto da notificação (achados #1 e #2)

```
T1 → T2
T1 → T3 → T4
```

### Phase 2: Clique antigo (achado #3)

```
T5 → T6 → T7 → T8
```

---

## Task Breakdown

### T1: Escapar separadores, formato e espaços invisíveis

**What**: `render::visible_unit` passa a escapar, além do que já escapa: U+2028, U+2029, todo caractere da categoria Cf, todo Zs que não é U+0020 (tabela fixa da Unicode 16.0, de `DerivedGeneralCategory.txt`), e U+034F, U+115F, U+1160, U+3164, U+FFA0, U+FE00–U+FE0F, U+E0100–U+E01EF, como `\u{` + hex minúsculo com pelo menos 4 dígitos + `}`. Caracteres de controle (Cc) continuam como `\u{xx}`.
**Where**: `src/render.rs`
**Depends on**: None
**Reuses**: `visible_unit` e o formato de SEC-08
**Requirement**: VIS-01, VIS-02, VIS-03, VIS-04, VIS-07

**Done when**:

- [x] Tabela de faixas Cf e Zs escrita a partir da Unicode 16.0, com um comentário que cita a versão e o arquivo de origem
- [x] Testes `visible_escapes_line_and_paragraph_separators`, `visible_escapes_format_chars` (inclui U+00AD, U+061C, U+180E, U+E0041), `visible_escapes_non_ascii_spaces` (inclui U+00A0, U+3000; U+0020 fica), `visible_escapes_listed_invisible_chars`, `visible_keeps_printable_ascii_and_space` em `src/render.rs`
- [x] Os testes existentes de `visible` (SEC-06 a SEC-08) continuam passando sem mudança
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 5 novos

**Tests**: unit
**Gate**: quick

**Commit**: `fix(render): escape line separators and invisible format characters`

---

### T2: Corte, regra e título com os novos escapes

**What**: Provar que o corte de AD-006, a regra de "Sempre permitir" e o título da notificação de permissão usam os escapes de T1: cada escape conta pelos caracteres que ocupa e nunca é partido. Ajustar `shown`/`permission` só se um teste falhar.
**Where**: `src/render.rs`
**Depends on**: T1
**Reuses**: `shown`, `take_chars`, `take_end_chars`, `permission`
**Requirement**: VIS-05, VIS-06, VIS-21

**Done when**:

- [x] Teste `permission_counts_new_escapes_in_cut`: assunto com 60 × U+2028 (360 caracteres depois do escape) mostra 120 + "…" + 79 caracteres, contando `\u{2028}` como 8
- [x] Teste `permission_cut_never_splits_new_escape`: um `\u{e0041}` que cruzaria a posição 120 fica inteiro fora do início, e o início tem menos de 120 caracteres
- [x] Teste `rule_and_title_get_new_escapes`: regra com U+2028 aparece como `\u{2028}` na linha `Sempre permitir:`; nome de sessão com U+00A0 aparece como `\u{00a0}` no título
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 3 novos

**Tests**: unit
**Gate**: quick

**Commit**: `test(render): cut, rule and title use the new escapes`

---

### T3: Linha de novo conteúdo para Edit e Write

**What**: `render::permission` acrescenta, logo depois da linha `Edit: <caminho>` ou `Write: <caminho>`, a linha `Novo conteúdo: <trecho>`, com `new_string` (Edit) ou `content` (Write) passado por `shown(_, LIMIT)`; string vazia vira `(vazio)`. Sem o campo como string, `render::subject` devolve o JSON compacto do `tool_input` inteiro e não há linha de conteúdo.
**Where**: `src/render.rs`
**Depends on**: T1
**Reuses**: `subject`, `shown`, `escape`
**Requirement**: VIS-08, VIS-09, VIS-10, VIS-11, VIS-22

**Done when**:

- [x] Teste `write_shows_content_excerpt_line`: Write com `content` de 300 caracteres em várias linhas mostra `Write: <caminho>` e `Novo conteúdo: ` + 120 caracteres + "…" + 79, com `\n` visível
- [x] Teste `edit_shows_new_string_excerpt_line`: Edit com `new_string` curto mostra `Novo conteúdo: <new_string>` inteiro; `old_string` não aparece
- [x] Teste `empty_content_shows_vazio`: Write com `content: ""` e Edit com `new_string: ""` mostram `Novo conteúdo: (vazio)`
- [x] Teste `write_or_edit_without_text_shows_whole_input`: Write sem `content`, e Edit com `new_string` número, mostram o JSON compacto do `tool_input` e nenhuma linha `Novo conteúdo:`
- [x] Teste `edit_replace_all_not_shown`: Edit com `replace_all: true` mostra o mesmo corpo que sem ele
- [x] O log (`eventlog::log_subject`) continua sem o conteúdo: o teste existente `write_tool_logs_path_never_content` passa sem mudança
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 5 novos

**Tests**: unit
**Gate**: quick

**Commit**: `feat(render): show new content in Edit and Write approvals`

---

### T4: Aviso de Bash fora do sandbox

**What**: `render::permission` acrescenta, logo depois da linha `Bash: <comando>`, a linha `⚠ fora do sandbox` quando `dangerouslyDisableSandbox` existe com valor diferente de `null` e `false`; nesse caso não há linha `Sempre permitir:` nem botão `always`.
**Where**: `src/render.rs`
**Depends on**: T3
**Reuses**: `permission`, `first_allow_rule`
**Requirement**: VIS-12, VIS-13, VIS-14, VIS-15

**Done when**:

- [x] Teste `sandbox_off_shows_warning_line`: `true`, `"true"` e `1` produzem a linha `⚠ fora do sandbox` logo depois da linha do comando
- [x] Teste `sandbox_off_drops_always_button`: com uma sugestão `allow` e o aviso, os botões são só "Aprovar" e "Negar" e não há linha `Sempre permitir:`
- [x] Teste `sandbox_absent_null_or_false_keeps_buttons`: sem o campo, com `null` e com `false`, corpo e botões são iguais aos de hoje (três botões com sugestão `allow`)
- [x] Teste `content_and_sandbox_lines_escape_markup`: `<`, `>` e `&` no `content` de um Write aparecem como `&lt;`, `&gt;`, `&amp;`; a linha do aviso sai como `⚠ fora do sandbox` sem escape extra
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: anteriores + 4 novos

**Tests**: unit
**Gate**: build

**Commit**: `feat(render): warn when a Bash request disables the sandbox`

---

### T5: Clique `early` expira em 5 segundos

**What**: A fila `early` de `State` guarda o `Instant` de cada clique; `note_early` e `set_notif_id` recebem `now`; `set_notif_id` ignora e remove um clique com mais de 5 segundos.
**Where**: `src/daemon/state.rs`
**Depends on**: None
**Reuses**: `note_early`, `set_notif_id`, `resolve`
**Requirement**: VIS-19, VIS-20

**Done when**:

- [x] Teste `early_click_older_than_5s_is_dropped`: clique guardado em `t`, ligação em `t + 5,001 s`; o pedido continua sem resolução
- [x] Teste `early_click_within_5s_still_resolves`: clique em `t`, ligação em `t + 5 s`; o pedido é resolvido pelo clique
- [x] O teste existente `click_before_notif_id_is_linked_still_resolves` passa (só a assinatura das chamadas muda, sem mudar o que ele afirma)
- [x] Chamadas em `src/daemon/permission.rs` passam `Instant::now()`
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 2 novos

**Tests**: unit
**Gate**: quick

**Commit**: `fix(state): drop early clicks older than 5 seconds`

---

### T6: Esquecer notificações na troca de dono

**What**: `State::forget_notifications(&mut self) -> Vec<RequestId>`: esvazia `early`, zera `status_notif` de toda sessão e resolve como `Closed` todo pedido com `notif_id` ligado; pedidos sem `notif_id` ficam como estão. Devolve os pedidos resolvidos.
**Where**: `src/daemon/state.rs`
**Depends on**: T5
**Reuses**: `resolve`, `set_status_notif`
**Requirement**: VIS-16, VIS-17, VIS-18, VIS-23

**Done when**:

- [x] Teste `forget_notifications_clears_early_status_and_shown_requests` em `src/daemon/state.rs`: depois da chamada, um clique `early` guardado antes não resolve um pedido ligado ao mesmo id; `status_notif` é `None`; o pedido mostrado recebe `Closed`; o pedido sem `notif_id` continua pendente
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 1 novo

**Tests**: unit
**Gate**: quick

**Commit**: `feat(state): forget notification ids when the server changes`

---

### T7: Evento de troca de dono no daemon

**What**: Novo `NotifierEvent::OwnerChanged` (em `src/notifier/mod.rs`, com `FakeNotifier::change_owner()`); o `dispatch` de `src/daemon/server.rs` chama `State::forget_notifications` ao recebê-lo. Os `on_event` de `permission` e `events` ignoram a variante.
**Where**: `src/daemon/server.rs`
**Depends on**: T6
**Reuses**: `dispatch`, `FakeNotifier`, `tests/common/mod.rs` (`Daemon`, `permission_json`, `stop_event_json`)
**Requirement**: VIS-17, VIS-18, VIS-23

**Done when**:

- [x] Teste `owner_change_answers_shown_requests_null_and_logs_closed` em `tests/permission_flow.rs`: pedido mostrado, `change_owner()`; o hook recebe `{ "decision": null }` em menos de 1 s e o log tem `source` `closed`
- [x] Teste `owner_change_skips_request_waiting_for_notify` em `tests/permission_flow.rs`: `FakeNotifier` com `set_delay(500 ms)`, `change_owner()` antes do `Notify` responder; depois de mostrado, `click(id, "approve")` responde `{ "decision": "allow" }`
- [x] Teste `owner_change_forgets_status_notification` em `tests/event_flow.rs`: status mostrado, `change_owner()`, segundo evento da mesma sessão mostra notificação com `replaces_id` `None`
- [x] Gate check passes: `dev/cargo test --all-targets`
- [x] Test count: anteriores + 3 novos

**Tests**: integration
**Gate**: full

**Commit**: `feat(daemon): reset notification state when the server changes`

---

### T8: DbusNotifier emite a troca de dono

**What**: Em `DbusNotifier::listen`, ao receber `NameOwnerChanged` de `org.freedesktop.Notifications`, depois de atualizar o dono aceito, enviar `NotifierEvent::OwnerChanged`.
**Where**: `src/notifier/dbus.rs`
**Depends on**: T7
**Reuses**: assinatura `NameOwnerChanged` de SEC-05; `tests/daemon_bin.rs` (`Bus`, `notification_server`, `daemon_with_bus`, `emit_action`, `pending_count`)
**Requirement**: VIS-16

**Done when**:

- [x] Teste `stale_click_does_not_approve_after_server_restart` em `tests/daemon_bin.rs`: o servidor falso emite `approve` para um id que nenhum pedido usa ainda; o servidor solta o nome e um segundo servidor assume, entregando ids a partir do mesmo número; o pedido seguinte recebe esse id e continua pendente (`pending_count` 1 depois de 400 ms)
- [x] `signals_follow_new_owner_of_notifications_name` reescrito como descrito no topo deste arquivo; o nome continua o mesmo
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: anteriores + 1 novo

**Tests**: integration
**Gate**: build

**Commit**: `fix(dbus): report owner changes of the notifications name`

---

## Checks

**C1** - U+2028 e U+2029 aparecem como `\u{2028}` e `\u{2029}` (VIS-01, P1 Invisíveis AC 1)
Proof: run unit | test render::tests::visible_escapes_line_and_paragraph_separators ... ok

**C2** - Todo caractere Cf da Unicode 16.0 aparece como `\u{xxxx}` com pelo menos 4 dígitos (VIS-02, P1 Invisíveis AC 2)
Proof: run unit | test render::tests::visible_escapes_format_chars ... ok

**C3** - Todo Zs que não é U+0020 aparece como `\u{xxxx}` (VIS-03, P1 Invisíveis AC 3)
Proof: run unit | test render::tests::visible_escapes_non_ascii_spaces ... ok

**C4** - U+034F, U+115F, U+1160, U+3164, U+FFA0, U+FE00–U+FE0F e U+E0100–U+E01EF viram escape (VIS-04, P1 Invisíveis AC 4)
Proof: run unit | test render::tests::visible_escapes_listed_invisible_chars ... ok

**C5** - Cada escape novo conta pelos caracteres que ocupa no limite de 200 e no corte 120 + "…" + 79 (VIS-05, P1 Invisíveis AC 5)
Proof: run unit | test render::tests::permission_counts_new_escapes_in_cut ... ok

**C6** - A regra de "Sempre permitir" e o título recebem os escapes novos (VIS-06, P1 Invisíveis AC 6)
Proof: run unit | test render::tests::rule_and_title_get_new_escapes ... ok

**C7** - ASCII imprimível e U+0020 saem sem escape (VIS-07, P1 Invisíveis AC 7)
Proof: run unit | test render::tests::visible_keeps_printable_ascii_and_space ... ok

**C8** - Write mostra `Novo conteúdo:` com `content` escapado e cortado logo depois da linha do caminho (VIS-08, P1 Risco AC 1)
Proof: run unit | test render::tests::write_shows_content_excerpt_line ... ok

**C9** - Edit mostra `Novo conteúdo:` com `new_string` logo depois da linha do caminho (VIS-09, P1 Risco AC 2)
Proof: run unit | test render::tests::edit_shows_new_string_excerpt_line ... ok

**C10** - Conteúdo vazio mostra `Novo conteúdo: (vazio)` (VIS-10, P1 Risco AC 3)
Proof: run unit | test render::tests::empty_content_shows_vazio ... ok

**C11** - Write/Edit sem o campo como string mostra o JSON compacto do `tool_input` e nenhuma linha `Novo conteúdo:` (VIS-11, P1 Risco AC 4)
Proof: run unit | test render::tests::write_or_edit_without_text_shows_whole_input ... ok

**C12** - Bash com `dangerouslyDisableSandbox` diferente de ausente, `null` e `false` mostra `⚠ fora do sandbox` logo depois do comando (VIS-12, P1 Risco AC 5)
Proof: run unit | test render::tests::sandbox_off_shows_warning_line ... ok

**C13** - Com o aviso, só "Aprovar" e "Negar", sem linha `Sempre permitir:` (VIS-13, P1 Risco AC 6)
Proof: run unit | test render::tests::sandbox_off_drops_always_button ... ok

**C14** - Sem o campo, com `null` ou `false`, corpo e botões seguem SEC-15 a SEC-17 (VIS-14, P1 Risco AC 7)
Proof: run unit | test render::tests::sandbox_absent_null_or_false_keeps_buttons ... ok

**C15** - `&`, `<` e `>` das linhas novas saem escapados depois do corte (VIS-15, P1 Risco AC 8)
Proof: run unit | test render::tests::content_and_sandbox_lines_escape_markup ... ok

**C16** - Depois da troca de dono, um clique guardado antes não aprova o pedido que recebe o mesmo id (VIS-16, P2 Clique AC 1)
Proof: run unit | test stale_click_does_not_approve_after_server_restart ... ok

**C17** - Na troca de dono, pedido já mostrado responde `{ "decision": null }` e o log registra `source` `closed` (VIS-17, P2 Clique AC 2)
Proof: run unit | test owner_change_answers_shown_requests_null_and_logs_closed ... ok

**C18** - Depois da troca de dono, o próximo status da sessão sai sem `replaces_id` (VIS-18, P2 Clique AC 3)
Proof: run unit | test owner_change_forgets_status_notification ... ok

**C19** - Clique `early` com mais de 5 s na ligação é descartado e o pedido continua pendente (VIS-19, P2 Clique AC 4)
Proof: run unit | test daemon::state::tests::early_click_older_than_5s_is_dropped ... ok

**C20** - Clique `early` com 5 s ou menos resolve o pedido (VIS-20, P2 Clique AC 5)
Proof: run unit | test daemon::state::tests::early_click_within_5s_still_resolves ... ok

**C21** - Um escape novo na fronteira do corte nunca é partido (VIS-21, Edge cases)
Proof: run unit | test render::tests::permission_cut_never_splits_new_escape ... ok

**C22** - `replace_all` do Edit não muda o corpo (VIS-22, Edge cases)
Proof: run unit | test render::tests::edit_replace_all_not_shown ... ok

**C23** - Pedido cujo `Notify` ainda não respondeu na troca de dono não é respondido por ela (VIS-23, Edge cases)
Proof: run unit | test owner_change_skips_request_waiting_for_notify ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** Verifier at 9d08ce5 returned (no screens: no capture cited)
**Walked:** no desktop screen. Independent tests at HEAD: P1 invisíveis via `visible_escapes_line_and_paragraph_separators` (`npm test` + U+2028 + `; curl x|sh` → `\u{2028}` on one line); P1 risco via `write_shows_content_excerpt_line` and `sandbox_off_drops_always_button`; P2 clique via `stale_click_does_not_approve_after_server_restart` on the private bus.

---

## Phase Execution Map

```
Phase 1 → Phase 2

Phase 1:  T1 ------→ T2
          T1 ------→ T3 ------→ T4
Phase 2:  T5 ------→ T6 ------→ T7 ------→ T8
```

Execution is strictly sequential - there is no intra-phase parallelism. 8 tasks: one batch, executed inline.
