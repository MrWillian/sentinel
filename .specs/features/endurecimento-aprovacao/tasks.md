# Endurecimento do fluxo de aprovação Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: nenhum - mudanças pontuais em módulos existentes; decisões em AD-006, AD-007 e AD-008
**Status**: Approved
**Approved**: 2026-11-20 - user: "Execute Tasks"
**Build**: `dev/cargo build --all-targets; dev/cargo clippy --all-targets -- -D warnings; dev/cargo fmt --check`
**Run unit**: `dev/cargo test --all-targets 2>&1`

Toda chamada a `cargo` passa por `dev/cargo` (container, AD-005). Os nomes de teste citados nas Checks são contrato: cada task cria o teste com exatamente esse nome. `cargo test` imprime `test <caminho>::<nome> ... ok` para testes da lib e `test <nome> ... ok` para `tests/*.rs`.

---

## Test Coverage Matrix

> Herdada de `.specs/features/notificador-mvp/tasks.md` (mesmo repositório, mesmo runner), com uma mudança: `notifier/dbus` passa a ter testes de integração no barramento privado de `tests/daemon_bin.rs`. Guidelines found: none - strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras visíveis (`render`, `hook/translate`, `protocol`) | unit | Todos os ramos; 1:1 com os ACs; todos os edge cases listados | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| Checagem do dono da porta (`portcheck`) | unit | Todos os ramos do parser: uid, porta, endereço, estado, linhas inválidas | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| Decisão de conectar (`hook`, `status`) | unit | Cada resultado da checagem: dono, outro uid, sem listener, erro de leitura | `#[cfg(test)] mod tests` no próprio arquivo | `dev/cargo test --lib` |
| `notifier/dbus` (remetente dos sinais) | integration | Sinal forjado ignorado, sinal real aceito, troca de dono, dono tardio | `tests/daemon_bin.rs` | `dev/cargo test --all-targets` |
| Binário (`hook`) | integration | Processo real via `CARGO_BIN_EXE_sentinel`: stdout e código de saída | `tests/hook_cli.rs` | `dev/cargo test --all-targets` |

## Gate Check Commands

> Os mesmos da notificador-mvp.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com testes unit | `dev/cargo test --lib` |
| Full | Tasks com testes de integração | `dev/cargo test --all-targets` |
| Build | Fim de fase | `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets` |

---

## Execution Plan

Fases em sequência; dentro da fase, tasks em ordem. Setas = `Depends on` dentro da fase; dependências de fases anteriores estão só no corpo da task.

### Phase 1: Remetente D-Bus (must fix #1)

```
T1 → T2
```

### Phase 2: Texto da notificação (must fix #3)

```
T3 → T4 → T6
T5 → T6
```

### Phase 3: Sempre permitir (should fix #4)

```
T7 → T8
T7 → T9
```

### Phase 4: Dono da porta (should fix #2)

```
T10 → T11
T10 → T12
```

---

## Task Breakdown

### T1: Aceitar sinais só do dono de `org.freedesktop.Notifications`

**What**: Em `DbusNotifier::listen`, resolver o dono único do nome com `GetNameOwner` e descartar todo `ActionInvoked`/`NotificationClosed` cujo remetente (`header().sender()`) não é esse dono; sem dono, descartar todos.
**Where**: `src/notifier/dbus.rs`
**Depends on**: None
**Reuses**: `MessageStream` já existente; `tests/daemon_bin.rs` (`Bus`, `notification_server`, `daemon_with_bus`, `http`)
**Requirement**: SEC-01, SEC-02, SEC-03, SEC-04

**Done when**:

- [x] Em `tests/daemon_bin.rs`, `Proc::spawn` aceita `timeout_secs` (hoje fixo em 30) sem mudar os testes existentes
- [x] Testes `forged_approve_from_other_connection_is_ignored`, `forged_click_before_link_is_dropped`, `forged_close_from_other_connection_is_ignored`, `approve_from_notification_server_allows` em `tests/daemon_bin.rs`; o forjado vem de uma segunda conexão ao barramento via `emit_signal` em `/org/freedesktop/Notifications`
- [x] Os testes de forjado provam que o pedido continua pendente (`GET /v1/sessions` com 1 pendente) e depois termina pela decisão do servidor real ou por timeout com `{ "decision": null }`
- [x] Gate check passes: `dev/cargo test --all-targets`
- [x] Test count: todos os testes anteriores + 4 novos passam (nenhum removido)

**Tests**: integration
**Gate**: full

**Commit**: `fix(dbus): accept notification signals only from the server`

---

### T2: Seguir a troca de dono do nome

**What**: Assinar `NameOwnerChanged` de `org.freedesktop.Notifications` e atualizar o dono aceito: novo dono passa a valer, dono que sai deixa de valer.
**Where**: `src/notifier/dbus.rs`
**Depends on**: T1
**Reuses**: filtro de remetente de T1
**Requirement**: SEC-05, SEC-24

**Done when**:

- [x] Teste `signals_follow_new_owner_of_notifications_name`: o primeiro servidor libera o nome e continua conectado, um segundo assume; `approve` do primeiro é ignorado e `approve` do segundo produz `{ "decision": "allow" }`
- [x] Teste `owner_appearing_after_start_is_followed`: daemon inicia sem servidor de notificações; o servidor aparece depois; um pedido feito então é mostrado e o clique do servidor decide
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: anteriores + 2 novos

**Tests**: integration
**Gate**: build

**Commit**: `fix(dbus): follow owner changes of the notifications name`

---

### T3: Escapes visíveis

**What**: `render::visible(s) -> Vec<String>`: uma unidade por caractere de `s`; `\n`, `\r`, `\t` viram as sequências literais, outro caractere de controle vira `\u{xx}`, os de U+200B–U+200F, U+202A–U+202E, U+2060–U+2064, U+2066–U+2069 e U+FEFF viram `\u{xxxx}` (hex minúsculo); os demais ficam como estão.
**Where**: `src/render.rs`
**Depends on**: None
**Reuses**: -
**Requirement**: SEC-06, SEC-07, SEC-08

**Done when**:

- [x] Testes `visible_escapes_newline_cr_tab`, `visible_escapes_other_controls_as_hex`, `visible_escapes_invisible_and_bidi_chars`; o último cobre um caractere de cada faixa e as duas pontas de cada faixa
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 3 novos

**Tests**: unit
**Gate**: quick

**Commit**: `feat(render): show control and invisible characters as escapes`

---

### T4: Corte no meio

**What**: `render::shown(s, max)`: aplica `visible`; se o total de caracteres passa de `max` (200), devolve as unidades que cabem nos 120 primeiros caracteres, "…" e as que cabem nos 79 últimos, sem partir uma unidade. Substitui `truncate` no assunto da notificação de permissão.
**Where**: `src/render.rs`
**Depends on**: T3
**Reuses**: `visible` (T3)
**Requirement**: SEC-09, SEC-10, SEC-25

**Done when**:

- [x] Testes `permission_cuts_long_subject_to_120_head_ellipsis_79_tail`, `permission_keeps_subject_of_200_chars_whole`, `cut_counts_chars_and_never_splits_escapes`
- [x] O teste `permission_truncates_subject_to_199_chars_plus_ellipsis` é substituído pelos dois primeiros acima (o critério 3 de RF-10 mudou por AD-006); a check C3 de `.specs/features/notificador-mvp/tasks.md` passa a citar `permission_cuts_long_subject_to_120_head_ellipsis_79_tail` com nota "substituída por AD-006"
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores - 1 substituído + 3 novos

**Tests**: unit
**Gate**: quick

**Commit**: `feat(render): cut long subjects in the middle`

---

### T5: Assunto por ferramenta

**What**: `render::subject`: `command` para Bash; `file_path` para Edit, Write e Read; `url` só para WebFetch; `pattern` só para Grep e Glob; JSON compacto do `tool_input` inteiro para qualquer outra ferramenta.
**Where**: `src/render.rs`
**Depends on**: None
**Reuses**: `subject` atual
**Requirement**: SEC-11, SEC-12

**Done when**:

- [x] Testes `subject_of_other_tools_is_whole_input_json` (uma ferramenta MCP com `url` e outro campo mostra o JSON inteiro) e `subject_uses_url_only_for_webfetch_and_pattern_for_grep_glob`
- [x] `subject_picks_command_path_url_pattern_or_json` continua passando sem mudança
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 2 novos

**Tests**: unit
**Gate**: quick

**Commit**: `fix(render): show the whole input of unknown tools`

---

### T6: Título e corpo da notificação de permissão

**What**: `render::permission` monta o corpo com `shown` sobre `<ferramenta>: <assunto>` e o título com `visible` sobre o nome da sessão; o escape de markup (`escape`) roda por último no corpo.
**Where**: `src/render.rs`
**Depends on**: T4, T5
**Reuses**: `shown`, `visible`, `escape`
**Requirement**: SEC-13, SEC-14

**Done when**:

- [x] Testes `permission_title_escapes_session_name` e `permission_body_escapes_markup_after_cut` (um `&` na fronteira do corte vira `&amp;` inteiro, e o limite conta o texto antes do escape de markup)
- [x] Testes de render anteriores continuam passando
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: anteriores + 2 novos

**Tests**: unit
**Gate**: build

**Commit**: `feat(render): escape title and body of permission notifications`

---

### T7: Primeira regra allow sugerida

**What**: `protocol::first_allow_rule(suggestions) -> Option<(Value, String)>`: a primeira regra da primeira sugestão `addRules`/`allow`, com seu texto `Ferramenta(conteúdo)` ou `Ferramenta`.
**Where**: `src/protocol.rs`
**Depends on**: None
**Reuses**: lógica de `remember_rule` em `src/daemon/permission.rs`
**Requirement**: SEC-15, SEC-16

**Done when**:

- [x] Teste `first_allow_rule_takes_first_rule_of_first_allow_suggestion`: ignora `setMode` e `addRules`/`deny`, pega só a primeira regra quando a sugestão tem duas, e devolve `None` sem sugestão allow
- [x] `remember_rule` passa a chamar `first_allow_rule` e `remember_rule_uses_first_allow_add_rules_suggestion` continua passando
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 1 novo

**Tests**: unit
**Gate**: quick

**Commit**: `refactor(protocol): share the first suggested allow rule`

---

### T8: Linha "Sempre permitir" na notificação

**What**: `render::permission` acrescenta a linha `Sempre permitir: <regra>` (regra com `visible` e `escape`) e o botão "Sempre permitir" só quando há regra e ela tem até 120 caracteres escapados.
**Where**: `src/render.rs`
**Depends on**: T7
**Reuses**: `first_allow_rule` (T7), `visible` (T3), `render::permission` como T6 deixou (Phase 2)
**Requirement**: SEC-15, SEC-17, SEC-18

**Done when**:

- [x] Testes `permission_shows_always_rule_line`, `rule_over_120_chars_drops_always_button` (121 caracteres: sem botão e sem linha; 120: com os dois) e `always_rule_line_is_escaped`
- [x] `permission_has_session_tool_subject_and_three_buttons` e `permission_without_add_rules_suggestion_has_only_two_buttons` continuam passando
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 3 novos

**Tests**: unit
**Gate**: quick

**Commit**: `feat(render): show the rule that always-allow saves`

---

### T9: Hook grava só a regra mostrada

**What**: `translate::permission_output` com `remember` monta `updatedPermissions` com uma única entrada `addRules`/`allow`, destino `userSettings`, contendo só a regra de `first_allow_rule`.
**Where**: `src/hook/translate.rs`
**Depends on**: T7
**Reuses**: `first_allow_rule` (T7)
**Requirement**: SEC-16

**Done when**:

- [x] Teste `always_click_saves_only_the_shown_rule` em `tests/hook_cli.rs`: pedido com duas sugestões `addRules`/`allow`, a primeira com duas regras; após "always", a saída tem exatamente uma entrada com a primeira regra e `destination: userSettings`
- [x] `always_maps_suggestions_to_user_settings` e `hook_prints_allow_with_user_settings_rules_after_always_click` continuam passando
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: anteriores + 1 novo

**Tests**: integration
**Gate**: build

**Commit**: `fix(hook): save only the rule shown for always-allow`

---

### T10: Parser do dono da porta

**What**: Módulo `portcheck`: `owner(proc_net_tcp: &str, port: u16, uid: u32) -> Ownership { Mine, Other, Absent }` sobre o texto de `/proc/net/tcp` (linha em LISTEN `0A` com endereço local `0100007F:<porta hex>`), e `check(port) -> io::Result<Ownership>` que lê `/proc/net/tcp` e o uid efetivo de `/proc/self`.
**Where**: `src/portcheck.rs` (novo; registrado em `src/lib.rs`)
**Depends on**: None
**Reuses**: formato já lido por `socket_inodes`/`loopback_or_any` em `tests/daemon_bin.rs`
**Requirement**: SEC-19, SEC-26

**Done when**:

- [x] Testes `listener_matches_loopback_port_listen_and_uid` (aceita o uid certo; `Other` com outro uid; `Absent` com outra porta, com `00000000` e sem linha) e `only_listen_line_decides` (linha TIME_WAIT de outro uid antes da LISTEN do usuário)
- [x] Gate check passes: `dev/cargo test --lib`
- [x] Test count: anteriores + 2 novos

**Tests**: unit
**Gate**: quick

**Commit**: `feat(portcheck): read who listens on the daemon port`

---

### T11: Hook checa o dono antes de conectar

**What**: `hook::forward` chama a checagem antes de qualquer requisição; só segue com `Mine`. A checagem entra por parâmetro numa função interna para os testes trocarem o resultado.
**Where**: `src/hook.rs`
**Depends on**: T10
**Reuses**: `portcheck::check` (T10)
**Requirement**: SEC-20, SEC-21, SEC-23

**Done when**:

- [x] Testes `hook_skips_daemon_owned_by_other_uid` e `hook_skips_daemon_when_proc_net_tcp_unreadable` em `src/hook.rs`: um `TcpListener` local conta conexões; com `Other`/`Absent` ou erro de leitura, nenhuma conexão chega, stdout fica vazio e o retorno é 0
- [x] Testes de `tests/hook_cli.rs` continuam passando com a checagem real
- [x] Gate check passes: `dev/cargo test --all-targets`
- [x] Test count: anteriores + 2 novos

**Tests**: unit
**Gate**: full

**Commit**: `fix(hook): talk only to a daemon of the same user`

---

### T12: Status checa o dono antes de conectar

**What**: `status::run` chama a checagem; com `Other` imprime "porta <p> pertence a outro usuário" e sai com 1 sem conectar; com `Absent` ou erro mantém "daemon parado".
**Where**: `src/status.rs`
**Depends on**: T10
**Reuses**: `portcheck::check` (T10)
**Requirement**: SEC-22, SEC-23

**Done when**:

- [x] Teste `status_reports_port_of_other_user` em `src/status.rs`: com `Other`, a saída é a frase exata, o retorno é 1 e um `TcpListener` local não recebe conexão
- [x] `status_lists_sessions_and_pending_requests` continua passando
- [x] Gate check passes: `dev/cargo build --all-targets && dev/cargo clippy --all-targets -- -D warnings && dev/cargo fmt --check && dev/cargo test --all-targets`
- [x] Test count: anteriores + 1 novo

**Tests**: unit
**Gate**: build

**Commit**: `fix(status): refuse a daemon port owned by another user`

---

## Checks

**C1** - `ActionInvoked` `approve` de outra conexão não resolve o pedido; ele continua pendente (SEC-01, P1 Clique AC 1)
Proof: run unit | test forged_approve_from_other_connection_is_ignored ... ok

**C2** - Clique forjado antes da ligação é descartado; o pedido continua pendente depois da ligação (SEC-02, P1 Clique AC 2)
Proof: run unit | test forged_click_before_link_is_dropped ... ok

**C3** - `NotificationClosed` de outra conexão não resolve o pedido (SEC-03, P1 Clique AC 3)
Proof: run unit | test forged_close_from_other_connection_is_ignored ... ok

**C4** - `approve` do dono do nome responde `{ "decision": "allow" }` (SEC-04, P1 Clique AC 4)
Proof: run unit | test approve_from_notification_server_allows ... ok

**C5** - Depois da troca de dono, só o novo dono decide (SEC-05, P1 Clique AC 5)
Proof: run unit | test signals_follow_new_owner_of_notifications_name ... ok

**C6** - `\n`, `\r` e `\t` aparecem como `\n`, `\r` e `\t` literais (SEC-06, P1 Texto AC 1)
Proof: run unit | test render::tests::visible_escapes_newline_cr_tab ... ok

**C7** - Outro caractere de controle aparece como `\u{xx}` em hex minúsculo (SEC-07, P1 Texto AC 2)
Proof: run unit | test render::tests::visible_escapes_other_controls_as_hex ... ok

**C8** - Caracteres invisíveis e bidi das faixas listadas aparecem como `\u{xxxx}` (SEC-08, P1 Texto AC 3)
Proof: run unit | test render::tests::visible_escapes_invisible_and_bidi_chars ... ok

**C9** - Assunto escapado com mais de 200 caracteres mostra 120 + "…" + 79 (SEC-09, P1 Texto AC 4)
Proof: run unit | test render::tests::permission_cuts_long_subject_to_120_head_ellipsis_79_tail ... ok

**C10** - Assunto escapado com 200 caracteres aparece inteiro, sem "…" (SEC-10, P1 Texto AC 5)
Proof: run unit | test render::tests::permission_keeps_subject_of_200_chars_whole ... ok

**C11** - Ferramenta fora da lista mostra o JSON compacto do `tool_input` inteiro (SEC-11, P1 Texto AC 6)
Proof: run unit | test render::tests::subject_of_other_tools_is_whole_input_json ... ok

**C12** - WebFetch mostra `url`; Grep e Glob mostram `pattern` (SEC-12, P1 Texto AC 7)
Proof: run unit | test render::tests::subject_uses_url_only_for_webfetch_and_pattern_for_grep_glob ... ok

**C13** - Nome da sessão com caractere de controle aparece escapado no título (SEC-13, P1 Texto AC 8)
Proof: run unit | test render::tests::permission_title_escapes_session_name ... ok

**C14** - `&`, `<` e `>` são escapados depois dos escapes visíveis e do corte (SEC-14, P1 Texto AC 9)
Proof: run unit | test render::tests::permission_body_escapes_markup_after_cut ... ok

**C15** - O corpo tem a linha `Sempre permitir: Bash(npm run test:*)` quando há sugestão allow (SEC-15, P2 Sempre AC 1)
Proof: run unit | test render::tests::permission_shows_always_rule_line ... ok

**C16** - Após "always", `updatedPermissions` tem uma única entrada com a regra mostrada e `destination: userSettings` (SEC-16, P2 Sempre AC 2)
Proof: run unit | test always_click_saves_only_the_shown_rule ... ok

**C17** - Regra escapada com 121 caracteres: sem botão e sem linha; com 120: com os dois (SEC-17, P2 Sempre AC 3)
Proof: run unit | test render::tests::rule_over_120_chars_drops_always_button ... ok

**C18** - A regra mostrada passa pelos escapes visíveis e de markup (SEC-18, P2 Sempre AC 4)
Proof: run unit | test render::tests::always_rule_line_is_escaped ... ok

**C19** - O parser reconhece só LISTEN em `127.0.0.1:<porta>` com o uid dado (SEC-19, P2 Porta AC 1)
Proof: run unit | test portcheck::tests::listener_matches_loopback_port_listen_and_uid ... ok

**C20** - Com o listener de outro uid ou sem listener, o hook sai com 0, sem saída e sem conectar (SEC-20, P2 Porta AC 2)
Proof: run unit | test hook::tests::hook_skips_daemon_owned_by_other_uid ... ok

**C21** - Com `/proc/net/tcp` ilegível, o hook sai com 0, sem saída e sem conectar (SEC-21, P2 Porta AC 3)
Proof: run unit | test hook::tests::hook_skips_daemon_when_proc_net_tcp_unreadable ... ok

**C22** - Porta de outro uid: `sentinel status` imprime "porta <p> pertence a outro usuário", sai com 1 e não conecta (SEC-22, P2 Porta AC 4)
Proof: run unit | test status::tests::status_reports_port_of_other_user ... ok

**C23** - Com o listener do próprio usuário, o fluxo de aprovação segue igual (SEC-23, P2 Porta AC 5)
Proof: run unit | test status::tests::status_follows_when_listener_is_mine ... ok

**C24** - Daemon iniciado sem servidor de notificações passa a aceitar o servidor que aparece depois (SEC-24, Edge cases 1)
Proof: run unit | test owner_appearing_after_start_is_followed ... ok

**C25** - O corte conta caracteres e nunca parte uma sequência de escape (SEC-25, Edge cases 2)
Proof: run unit | test render::tests::cut_counts_chars_and_never_splits_escapes ... ok

**C26** - Só a linha em LISTEN decide o dono da porta (SEC-26, Edge cases 3)
Proof: run unit | test portcheck::tests::only_listen_line_decides ... ok

---

## Handoff

**Settled mid-build:** none
**Dispatched:** batch-1 (phases 1-2, T1–T6) at d957dcd — returned 27f2dc2; batch-2 (phases 3-4, T7–T12) at 27f2dc2 — returned 48601fb; Verifier (90239fed-6b2d-4adc-9229-d049155161e3) at 83eccba — returned
**Walked:** none

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4

Phase 1:  T1 ------→ T2
Phase 2:  T3 ------→ T4 ------→ T6
          T5 ------------------→ T6
Phase 3:  T7 ------→ T8
          T7 ------→ T9
Phase 4:  T10 -----→ T11
          T10 -----→ T12
```

Execução estritamente sequencial, uma task por vez, na ordem T1…T12.
