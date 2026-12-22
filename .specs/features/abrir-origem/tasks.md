# Abrir pela origem da sessão Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/abrir-origem/design.md`
**Status**: Aprovado pelo dono em 21/12
**Approved**: 2026-12-21 - user: "Aprovo tudo"
**Mudanças confirmadas pelo dono em 22/12** (AD-048, AD-067)
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: none - strong defaults applied; `.github/workflows/ci.yml` roda build, clippy, fmt e testes; estilo de `src/focus.rs` e `src/hook.rs` (`#[cfg(test)]`, `/proc` falso, CLI falso) e de `tests/event_flow.rs`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras do hook e do `Abrir` (`protocol`, `hook`, `focus`, `focus/orca`, `daemon/state`) | unit | 1:1 com os critérios e com cada motivo de aviso | `src/**/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Rotas do daemon (`events`, `permission`, `session_actions`) | integration | Caminho feliz, origem inválida e ausência de vazamento | `tests/*.rs` | `dev/cargo test --workspace --all-targets` |
| Docs e spike | none | Texto revisado; o spike registra o que a tela mostrou | `docs/`, `.specs/` | build gate only |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Tasks com testes de integração | `dev/cargo test --workspace --all-targets` |
| Build | Tasks sem teste e fim de fase | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

A feature entra na `main` depois da fase 2 da multiagente (T2 a T9) e antes da T26 dela, implementada pelo Dev Pleno (AD-067). A fase 2 já traz a suíte congelada, e esta feature a atualiza como exceção explícita e única: `dev/frozen-suite.sh` (e o `baseline-tests.txt`, se preciso) passa a aceitar só o campo `origin` nos literais de `EventBody`, `PermissionBody` e `Target` e o texto novo do aviso (ABR-45). Nenhum helper de teste existente muda: os CLIs falsos novos são helpers novos. Um PR por fase, empilhados: cada fase parte da anterior. A fase 3 para na T12 e espera o OK do dono para usar a tela dele.

### Phase 1: A origem viaja e fica guardada

```
T1 → T2 → T3 → T4 → T5 → T6
```

### Phase 2: O Abrir do Orca

> Risco conhecido da Fase 1 (decisão do dono pendente): se o `environ` do claude não puder ser lido, o hook manda `claude_pid` sem `origin` e o daemon apaga a origem guardada (coerente com ABR-03/04, mas perde a origem). A Fase 2 não muda esse comportamento; fica para o dono decidir se o hook diferencia "não consegui ler" de "li e não tem marcador".

```
T7 → T8 → T9 → T10 → T11
```

### Phase 3: O terminal exato (para e espera o dono)

```
T12 → T13
```

### Phase 4: Documentação

```
T14
```

---

## Task Breakdown

### T1: O tipo da origem

**What**: `SessionOrigin` e a validação, mais o campo `origin` opcional nos dois corpos.
**Where**: `src/protocol.rs`
**Depends on**: None
**Reuses**: o padrão dos campos `claude_pid` e `claude_starttime`
**Requirement**: ABR-05

**Done when**:

- [x] `dev/frozen-suite.sh` aceita a linha acrescentada `origin: <valor>,` (exceção da AD-067), com teste novo em `tests/frozen_suite_sh.rs`; `sh dev/frozen-suite.sh` sai 0
- [x] Testes: `origin_validation_accepts_a_bounded_orca_origin`; `origin_validation_rejects_unknown_kind_long_id_control_chars_and_bad_target`; `bodies_without_origin_still_parse` (corpo de hook antigo)
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(protocol): the session origin and its validation`

---

### T2: Os corpos levam a origem

**What**: `event_body` e `permission_body` recebem a origem e a copiam para o corpo.
**Where**: `src/hook/translate.rs`
**Depends on**: T1
**Requirement**: ABR-01

**Done when**:

- [x] Teste: `bodies_carry_the_origin` (os dois corpos, com e sem origem)
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(hook): carry the session origin in the bodies`

---

### T3: O hook lê a origem

**What**: `origin_from_chain` lê o `environ` do `claude` e dos até 15 ancestrais (16 processos no total) e `forward` passa o resultado aos corpos.
**Where**: `src/hook.rs`
**Depends on**: T2
**Reuses**: `ProcRoot::chain` e o `/proc` falso (`proc_tree`, `write_entry`)
**Requirement**: ABR-01, ABR-02, ABR-03

**Done when**:

- [x] Testes: `the_chain_environment_gives_an_orca_origin`; `the_origin_leaves_out_a_variable_that_is_not_set`; `a_chain_without_orca_markers_sends_no_origin`; `an_unreadable_environment_is_skipped`
- [x] `origin_from_chain` recebe o `ProcId` do processo do agente (hoje o `claude`), para o hook do Cursor reaproveitá-la (ABR-07, multiagente T26)
- [x] Os testes antigos de `claude_pid` do hook passam sem mudança
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(hook): read the session origin from the process chain`

---

### T4: A sessão guarda a origem

**What**: Campo `origin` na sessão, `set_origin` (valida e troca) e acessor; nada disso entra no snapshot.
**Where**: `src/daemon/state.rs`
**Depends on**: T3
**Reuses**: `set_snippet`
**Requirement**: ABR-04, ABR-05, ABR-06

**Done when**:

- [x] Testes: `set_origin_replaces_the_stored_origin` (troca; apaga com `claude_pid` e sem origem; mantém sem os dois); `set_origin_drops_an_invalid_origin`; `origin_never_reaches_the_snapshot`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(daemon): store the session origin`

---

### T5: O evento grava a origem

**What**: `events::handle` chama `set_origin` depois de `touch_session_with`.
**Where**: `src/daemon/events.rs`
**Depends on**: T4
**Requirement**: ABR-04, ABR-05, ABR-06

**Done when**:

- [x] Testes de integração em `tests/event_flow.rs`: `an_event_replaces_the_session_origin`; `an_event_with_an_invalid_origin_is_answered_as_without_one`; `origin_is_not_logged_or_listed` (nem `events.jsonl`, nem `GET /v1/sessions`)
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): record the origin on each event`

---

### T6: O pedido de permissão grava a origem

**What**: `permission::handle` chama `set_origin` depois de `touch_session`.
**Where**: `src/daemon/permission.rs`
**Depends on**: T5
**Requirement**: ABR-04

**Done when**:

- [x] Teste de integração em `tests/permission_flow.rs`: `a_permission_request_stores_the_origin`
- [x] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): record the origin on permission requests`

---

### T7: Motivos, id e sondas do Orca

**What**: Módulo novo com `Reason` e seus textos, `valid_worktree_id`, `probe_worktree` (`worktree show`) e o `activate` com resultado de três vias.
**Where**: `src/focus/orca.rs`
**Depends on**: None
**Reuses**: `run_with_timeout`; um CLI falso novo, com `worktree show`, sem alterar o `fake_orca` (AD-067)
**Requirement**: ABR-14, ABR-40, ABR-41, ABR-42, ABR-43, ABR-44

**Done when**:

- [x] Testes: `reason_texts_are_the_approved_ones`; `a_worktree_id_with_a_control_character_is_not_valid`; `show_tells_exists_gone_and_unavailable_apart` (existe, `selector_not_found`, arquivado, sem resposta, JSON inválido); `an_activation_that_answers_ok_false_is_refused`
- [x] `src/focus.rs` só ganha `mod orca;`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(focus): the reasons and probes of the Orca open rule`

---

### T8: O caminho do Abrir do Orca

**What**: `open_orca`: resolve o id (origem ou `worktree ps` pelo diretório), sonda, ativa e monta o aviso com o motivo.
**Where**: `src/focus/orca.rs`
**Depends on**: T7
**Reuses**: `worktree_by_path`, `activate_worktree`, `fake_terminal` (para provar que não abre terminal)
**Requirement**: ABR-11, ABR-12, ABR-13, ABR-14, ABR-15, ABR-41, ABR-42, ABR-43, ABR-44, ABR-46

**Done when**:

- [x] Testes: `an_existing_worktree_is_activated_by_id_without_a_notice`; `without_an_id_the_deepest_worktree_containing_the_directory_is_used`; `a_dead_claude_opens_only_the_worktree`; `the_worktree_id_is_one_argument_after_the_id_prefix` (id que começa com `-`); `a_gone_worktree_shows_its_notice_and_opens_nothing`; `a_missing_cli_shows_its_notice`; `a_cli_that_does_not_answer_shows_its_notice`; `a_refused_activation_shows_its_notice`; `no_worktree_for_the_directory_shows_its_notice`; `the_orca_notice_still_copies_the_directory`
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(focus): open an Orca session in Orca`

---

### T9: O Abrir escolhe pela origem

**What**: `Target.origin` e o ramo de `open_session` que, para `kind = orca`, chama `open_orca` antes do passo de X11; sem origem, a ordem da AD-028 fica como está.
**Where**: `src/focus.rs`
**Depends on**: T8
**Requirement**: ABR-10, ABR-30

**Done when**:

- [x] Testes: `an_orca_session_never_focuses_x11_or_opens_a_terminal` (Claude vivo e morto); `a_session_without_origin_follows_the_ad_028_order`
- [x] Os testes de `focus` de hoje passam sem mudança (o texto do aviso só muda na T10)
- [x] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(focus): choose how to open by the session origin`

---

### T10: O aviso de fora do Orca diz o motivo

**What**: Os quatro finais sem abrir da sessão sem origem passam a dizer o motivo de ABR-45; a cópia do diretório continua.
**Where**: `src/focus.rs`
**Depends on**: T9
**Requirement**: ABR-45, ABR-46

**Done when**:

- [ ] Testes: `a_session_without_origin_that_does_not_open_says_why` (os quatro motivos); `the_notice_still_copies_the_directory`
- [ ] Os testes de `focus` de hoje que comparam o texto exato do aviso ganham o texto novo de ABR-45; é a única edição permitida neles, e nenhuma outra linha de teste muda
- [ ] `dev/frozen-suite.sh` aceita só essa troca, nos testes `missing_terminal_and_missing_cwd_fall_back_to_the_notice`, `fallback_copies_dir_or_shows_session_path` e `a_session_without_a_known_claude_only_shows_the_notice` (AD-067), com teste novo em `tests/frozen_suite_sh.rs` que rejeita qualquer outra linha alterada; `sh dev/frozen-suite.sh` sai 0
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(focus): say why a session did not open`

---

### T11: A rota entrega a origem ao Abrir

**What**: `session_actions::open_session` preenche `Target.origin` com a origem guardada.
**Where**: `src/daemon/session_actions.rs`
**Depends on**: T10
**Requirement**: ABR-31

**Done when**:

- [ ] Teste de integração em `tests/server_api.rs`: `a_later_event_with_origin_makes_open_follow_the_orca_rule` (CLI falso por `ORCA_CLI_COMMAND`)
- [ ] Gate full passa

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): hand the origin to the open action`

---

### T12: Spike: o terminal exato com dois agentes

**What**: Provar no desktop do dono, **só com o OK dele**, que `terminal switch --terminal <handle>` mostra o terminal da sessão quando há dois agentes no mesmo worktree, e registrar em `spike.md`. Sem prova, as tasks 13 e os critérios ABR-20 a ABR-22 saem do plano, com decisão do dono.
**Where**: ``.specs/features/abrir-origem/spike.md``
**Depends on**: None
**Requirement**: ABR-20

**Done when**:

- [ ] Pedir o OK do dono antes de trocar a tela dele (a task para e espera). O dono aprovou o teste na tela dele em 21/12; quem rodar a T12 confirma o momento antes de trocar a tela
- [ ] `spike.md` registra o que `terminal list` devolveu, qual `terminal switch` rodou e o que a tela mostrou, com o veredito `funciona` ou `não funciona`
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(abrir-origem): spike of the exact terminal`

---

### T13: Mostrar o terminal da origem

**What**: `switch_terminal`: acha em `terminal list` o terminal com `tabId:leafId` igual ao `target` e roda `terminal switch`, só com o Claude vivo e depois de o worktree abrir.
**Where**: `src/focus/orca.rs`
**Depends on**: T12
**Requirement**: ABR-20, ABR-21, ABR-22

**Done when**:

- [ ] Testes: `the_terminal_of_the_origin_is_switched_to` (dois terminais no mesmo worktree); `a_missing_terminal_does_nothing_more`; `a_dead_claude_never_switches_a_terminal`
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(focus): show the exact terminal of an Orca session`

---

### T14: Documentar

**What**: A seção `Abrir sessão e Dispensar` de `docs/widget.md` descreve a regra nova, os motivos do aviso e as variáveis do Orca lidas (e que não são um contrato do Orca; registra a versão do Orca em que foram lidas, 1.4.311, e que, se o Orca as mudar, a sessão cai sozinha na AD-028).
**Where**: `docs/widget.md`
**Depends on**: None
**Requirement**: ABR-10, ABR-40

**Done when**:

- [ ] A seção cita a AD-048, a ordem das duas regras, a lista de motivos e a sessão antiga
- [ ] Nenhum outro trecho do arquivo muda
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(widget): open a session by its origin`

---

## Checks

**C1** - Um evento de um `claude` com `ORCA_WORKTREE_ID` e `ORCA_PANE_KEY` no ambiente leva `origin` com `kind` `orca`, `id` e `target` (ABR-01, AC 1)
Proof: run unit | test hook::tests::the_chain_environment_gives_an_orca_origin ... ok

**C2** - Uma variável não definida deixa `id` ou `target` de fora da origem (ABR-01, AC 1)
Proof: run unit | test hook::tests::the_origin_leaves_out_a_variable_that_is_not_set ... ok

**C3** - Os corpos de evento e de permissão levam a origem (ABR-01, AC 1)
Proof: run unit | test hook::translate::tests::bodies_carry_the_origin ... ok

**C4** - Sem as quatro variáveis na cadeia, o hook não manda origem (ABR-02, AC 2)
Proof: run unit | test hook::tests::a_chain_without_orca_markers_sends_no_origin ... ok

**C5** - Um `environ` ilegível é pulado e o evento segue como hoje (ABR-03, AC 3)
Proof: run unit | test hook::tests::an_unreadable_environment_is_skipped ... ok

**C6** - A origem recebida troca a guardada, e um evento com `claude_pid` e sem origem apaga a anterior, e um evento sem os dois a mantém (ABR-04, AC 4)
Proof: run unit | test daemon::state::tests::set_origin_replaces_the_stored_origin ... ok

**C7** - Um evento de `/v1/event` troca a origem da sessão (ABR-04, AC 4)
Proof: run unit | test an_event_replaces_the_session_origin ... ok

**C8** - Um pedido de permissão guarda a origem da sessão (ABR-04, AC 4)
Proof: run unit | test a_permission_request_stores_the_origin ... ok

**C9** - Origem com `kind` desconhecido, `id` longo ou com controle, ou `target` fora do formato não passa na validação (ABR-05, AC 5)
Proof: run unit | test protocol::tests::origin_validation_rejects_unknown_kind_long_id_control_chars_and_bad_target ... ok

**C10** - O daemon descarta a origem inválida e responde ao evento como sem origem (ABR-05, AC 5)
Proof: run unit | test an_event_with_an_invalid_origin_is_answered_as_without_one ... ok

**C11** - A origem não aparece em `GET /v1/sessions` nem em `events.jsonl` (ABR-06, AC 6)
Proof: run unit | test origin_is_not_logged_or_listed ... ok

**C12** - Uma sessão do Orca nunca foca X11 nem abre terminal, com o Claude vivo ou morto (ABR-10, AC 1)
Proof: run unit | test focus::tests::an_orca_session_never_focuses_x11_or_opens_a_terminal ... ok

**C13** - Worktree que existe é ativado por `id:<id>` e não gera aviso (ABR-11, AC 2)
Proof: run unit | test focus::orca::tests::an_existing_worktree_is_activated_by_id_without_a_notice ... ok

**C14** - Sem `id`, vale o worktree mais profundo de `worktree ps` que contém o diretório (ABR-12, AC 3)
Proof: run unit | test focus::orca::tests::without_an_id_the_deepest_worktree_containing_the_directory_is_used ... ok

**C15** - Com o Claude morto, só o worktree abre (ABR-13, AC 4)
Proof: run unit | test focus::orca::tests::a_dead_claude_opens_only_the_worktree ... ok

**C16** - O id vai ao CLI como um argumento depois de `id:`, mesmo começando com `-` (ABR-14, AC 5)
Proof: run unit | test focus::orca::tests::the_worktree_id_is_one_argument_after_the_id_prefix ... ok

**C17** - Worktree inexistente ou arquivado: aviso `O worktree desta sessão não existe mais no Orca.` e nada mais (ABR-15, AC 6; ABR-40)
Proof: run unit | test focus::orca::tests::a_gone_worktree_shows_its_notice_and_opens_nothing ... ok

**C18** - `worktree show` distingue existe, inexistente, arquivado e sem resposta (ABR-15, AC 6)
Proof: run unit | test focus::orca::tests::show_tells_exists_gone_and_unavailable_apart ... ok

**C19** - Sem CLI do Orca: `Não achei o CLI do Orca.` (ABR-41, AC 2)
Proof: run unit | test focus::orca::tests::a_missing_cli_shows_its_notice ... ok

**C20** - CLI sem resposta em 5 s ou com resposta que não é JSON: `O Orca não respondeu.` (ABR-42, AC 3)
Proof: run unit | test focus::orca::tests::a_cli_that_does_not_answer_shows_its_notice ... ok

**C21** - `worktree activate` com `ok: false`: `O Orca recusou abrir o worktree.` (ABR-43, AC 4)
Proof: run unit | test focus::orca::tests::a_refused_activation_shows_its_notice ... ok

**C22** - Nenhum worktree contém o diretório: `Não achei o worktree desta sessão no Orca.` (ABR-44, AC 5)
Proof: run unit | test focus::orca::tests::no_worktree_for_the_directory_shows_its_notice ... ok

**C23** - Id com caractere de controle não vale para o CLI e cai no mesmo aviso (ABR-44, AC 5)
Proof: run unit | test focus::orca::tests::a_worktree_id_with_a_control_character_is_not_valid ... ok

**C24** - Sessão sem origem que não abre diz um dos quatro motivos de ABR-45 (ABR-45, AC 6)
Proof: run unit | test focus::tests::a_session_without_origin_that_does_not_open_says_why ... ok

**C25** - O aviso continua copiando o diretório quando há ferramenta de área de transferência (ABR-46, AC 7)
Proof: run unit | test focus::tests::the_notice_still_copies_the_directory ... ok

**C26** - Sem origem, o `Abrir` segue a ordem da AD-028 (ABR-30, AC 1)
Proof: run unit | test focus::tests::a_session_without_origin_follows_the_ad_028_order ... ok

**C27** - Depois de um evento com origem, o `Abrir` da sessão segue a regra do Orca (ABR-31, AC 2)
Proof: run unit | test a_later_event_with_origin_makes_open_follow_the_orca_rule ... ok

**C28** - Com o Claude vivo e o `target`, o daemon roda `terminal switch` no terminal cujo `tabId:leafId` é o `target` (ABR-20, AC 1; só se a T12 provar)
Proof: run unit | test focus::orca::tests::the_terminal_of_the_origin_is_switched_to ... ok

**C29** - Sem terminal com esse par, nada mais acontece e não há aviso (ABR-21, AC 2; só se a T12 provar)
Proof: run unit | test focus::orca::tests::a_missing_terminal_does_nothing_more ... ok

**C30** - Com o Claude morto, o daemon não roda `terminal switch` (ABR-22, AC 3; só se a T12 provar)
Proof: run unit | test focus::orca::tests::a_dead_claude_never_switches_a_terminal ... ok

**C31** - O hook do Cursor manda a origem lida da cadeia do processo do Cursor (ABR-07, AC 7)
Proof: run unit | test cursor_hook_sends_the_orca_origin ... ok

**C32** - `Abrir` numa sessão real do Orca, com o Claude vivo, mostra o worktree dela no Orca sem abrir terminal avulso (ABR-10, AC 1; ABR-11, AC 2)
Proof: walk - clicar em `Abrir` no cartão de uma sessão aberta no Orca mostra o worktree no Orca e não abre `gnome-terminal`

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1:  T1 → T2 → T3 → T4 → T5 → T6
Phase 2:  T7 → T8 → T9 → T10 → T11
Phase 3:  T12 → T13
Phase 4:  T14
```
