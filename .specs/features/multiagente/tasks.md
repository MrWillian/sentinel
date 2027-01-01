# Sessões de outros agentes Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/multiagente/design.md`
**Status**: Approved - Aprovado (dono, 2026-12-20)
**Approved**: 2026-12-20 - user: "Aprovo; você mergeia" (item 157, passado pelo coordenador)
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: none - strong defaults applied; `.github/workflows/ci.yml` roda build, clippy, fmt e testes; estilo de `tests/install.rs`, `tests/update_cli.rs`, `tests/daemon_bin.rs` e dos `#[cfg(test)]` de `src/protocol.rs`, `src/procinfo.rs` e `widget/src/model.rs`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras puras (`agent`, `protocol`, `procinfo`, `focus`, `render`, `status`, `agents/*`, `installer/agents` resolve, `widget/src/model.rs`) | unit | 1:1 com os critérios e os casos de borda; todo critério da spec tem um teste com o nome do check | `src/**/*.rs` e `widget/src/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Daemon, hook, instalador, plugin | integration | Caminho feliz, cada caso de borda e cada falha da spec, com daemon real em processo, servidor falso e sistema de arquivos temporário; payloads reais e sanitizados por versão de agente (AD-062) | `tests/agent_*.rs`, `tests/fixtures/agents/` | `dev/cargo test --workspace --all-targets` |
| Ligação GTK (`widget/src/view.rs`) | none | O container não tem tela: captura `--capture` e walk, sem tocar a tela do dono | `widget/src/view.rs` | build gate only |
| Spike, medidas, `Dockerfile`, scripts de `dev/`, docs | none | Saída registrada em `.specs/features/multiagente/`; `dev/frozen-suite.sh` é a prova dele mesmo | `.specs/`, `dev/`, `README.md` | build gate only |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Tasks com testes de integração e fim de fase | `dev/cargo test --workspace --all-targets` |
| Build | Tasks sem teste e fim de fase | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Um PR por fase, quando o dono pedir. A T1 decide se as fases 2 a 6 existem: termina em `Decisão: seguir` ou `Decisão: voltar ao dono`, e só com `seguir` a T2 começa. A implementação pode começar a partir de 2026-12-20 (AD-064, que substitui a janela de 24/12 do AD-057). As fases 2 e 3 são o núcleo agnóstico: a suíte de `f5a276e` tem de passar sem teste alterado ao fim de cada task (`sh dev/frozen-suite.sh`), com a exceção estreita da T2 para os cinco testes de `tests/install.rs` que igualam a referência `ebe9101`. A fase 4 é o opencode e a 5 é o Cursor, nessa ordem. A fase 6 mede a memória e documenta; a versão sobe para `0.5.0` no PR da release, não nesta fase.


### Phase 1: Spike da etapa 0 (para e espera a decisão)

```
T1
```

### Phase 2: Núcleo agnóstico: protocolo, daemon, foco e notificação

```
T1 → T2 → T3 → T4 → T5 → T6 → T7 → T8 → T9
```

### Phase 3: Núcleo agnóstico: integrações, widget, hook e instalador

```
T9 → T10 → T11 → T12 → T13 → T14 → T15 → T16 → T17
```

### Phase 4: opencode, observando e aprovando

```
T17 → T18 → T19 → T20 → T21 → T22 → T23 → T24
```

### Phase 5: Cursor CLI, só observando

```
T24 → T25 → T26 → T27 → T28 → T29
```

### Phase 6: Medição e documentação

```
T29 → T30 → T31
```

---

## Task Breakdown

### T1: Spike da etapa 0: Cursor, opencode e `comm`

**What**: Medir o que a etapa 0 do PRD pede e decidir `seguir` ou `voltar ao dono`.
**Where**: `.specs/features/multiagente/spike.md`
**Depends on**: None
**Reuses**: `.specs/features/widget-redesign-v3/spike.md` (formato)
**Requirement**: AGE-15, AGE-16, AGENF-01
**Status**: ✅ Complete (`Decisão: seguir`, AD-065)

**Done when**:

- [x] Payload do hook atual dentro do Cursor CLI: campos, se `session_id` vem, qual evento, e o que `sentinel hook` faz com ele (AC 1); payload salvo sanitizado em `.specs/features/multiagente/spike/cursor-hook-claude-import.json`
- [x] Esquema de autenticação do servidor do opencode v2: tipo e nome do cabeçalho, onde a credencial vive, **sem o valor**, e se o plugin tem um cliente que responde a permissões (decide o caminho A ou B da AD-060) (AC 2); payloads reais de `permission.asked`, `permission.replied`, `form.created`, `session.execution.started` e `session.execution.succeeded` da v2.6.5, sanitizados, em `.specs/features/multiagente/spike/opencode-2.6.5/`
- [x] `comm` lido em `/proc/<pid>/comm` e caminho do executável lido em `/proc/<pid>/exe` de `claude`, `opencode`, `opencode2`, `cursor-agent` e `agent`; diz se o `agent` do Cursor se distingue de outro programa de mesmo `comm` só pelo `exe` (AC 3)
- [x] Se o Cursor CLI evita pedir aprovação do que ele já libera, registrado como fato, sem decidir (AC 4)
- [x] Nada tocou a tela do dono nem a rede além de `127.0.0.1`; se o spike precisar do display real, do ponteiro, de rede ou de abrir sessão no Orca do dono, o worker para e pede o OK ao coordenador antes (AC 7)
- [x] `spike.md` termina com exatamente uma linha `Decisão: seguir` ou `Decisão: voltar ao dono`; com `voltar ao dono` lista o que faltou e as opções, e a feature para aqui (AC 5, 6)
- [x] Nenhum valor de senha, chave ou token em `spike.md` nem em `spike/` (AC 8)
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(spec): spike of step 0 for the multi-agent sessions feature`

---

### T2: Congelar a suíte de `f5a276e`

**What**: Criar `dev/frozen-suite.sh`, que compara por nome o corpo de cada teste e helper de teste de `f5a276e` com o de `HEAD` em `tests/`, `src/**` e `widget/src/**`, e aceita só duas edições: acrescentar um campo novo a um literal de struct e a exceção estreita caminho:fn da lista fechada dos cinco testes de `tests/install.rs` (o PR 91 da main os alterou), aceita somente quando o corpo no HEAD for igual ao corpo de referência em `ebe9101` (main no início da fase 2). O mesmo mecanismo será reaproveitado pelo abrir-origem (AD-067); o ajuste do abrir-origem fica na implementação do abrir-origem.
**Where**: `dev/frozen-suite.sh`
**Depends on**: T1
**Reuses**: `tests/package_sh.rs` (teste de script em repositório temporário); `dev/accept.sh` (estilo de script)
**Requirement**: AGE-17
**Status**: ✅ Complete

**Done when**:

- [x] Depende de `spike.md` terminar em `Decisão: seguir`; senão esta task não começa
- [x] `.specs/features/multiagente/baseline-tests.txt` gerado de `git worktree` em `f5a276e` com `dev/cargo test --workspace --all-targets -- --list`, ordenado, uma linha por teste
- [x] Região de teste de cada arquivo: `tests/**` inteiro, arquivos `*_tests.rs` inteiros e, nos outros de `src/**` e `widget/src/**`, do primeiro `#[cfg(test)]` até o fim; dentro dela o script compara o corpo de cada `fn` por nome com o de `f5a276e`
- [x] Aceita linhas acrescentadas só quando cada uma é `<campo>: <valor>,` com `<campo>` na lista fechada `agent`, `agent_pid`, `agent_starttime`, `can_decide`, `observe_only`, `observe_reason` (e `Target.agent`); aceita testes e helpers novos; rejeita linha apagada ou alterada, `assert` afrouxado e nome que sumiu
- [x] Exceção explícita e estreita: lista fechada `caminho:fn` em `tests/install.rs` (`new`, `install_writes_icon_and_desktop_icon_line`, `install_without_widget_removes_the_icons`, `unloadable_widget_is_skipped_and_install_succeeds`, `uninstall_removes_both_binaries_and_restores_settings`) aceita somente quando o corpo no HEAD for igual ao corpo de referência em `ebe9101`; nenhum outro corpo nem outro `fn` é aceito
- [x] Testes `frozen_suite_accepts_an_added_struct_field_and_new_tests`, `frozen_suite_rejects_a_loosened_assert`, `frozen_suite_rejects_a_removed_test`, `frozen_suite_rejects_an_edited_test_in_tests_dir`, `frozen_suite_exception_accepts_a_listed_body_equal_to_reference` e `frozen_suite_exception_rejects_a_listed_body_different_from_reference` em `tests/frozen_suite_sh.rs`, cada um num repositório git temporário
- [x] `sh dev/frozen-suite.sh` sem argumento (baseline `f5a276e`, exceção em `ebe9101`) sai 0 no `HEAD` depois do merge da main
- [x] Gate full passa; 6 testes novos, nenhum removido

**Tests**: integration
**Gate**: full
**Commit**: `test(core): freeze the test suite of f5a276e`

---

### T3: Enum `Agent`

**What**: Criar `src/agent.rs` com `Agent`, o nome no fio, o rótulo, os `comm`, o comando de retomada, `can_decide` e o motivo de só observar.
**Where**: `src/agent.rs`
**Depends on**: T2
**Reuses**: `Phase::as_str` em `src/daemon/state.rs:18-30`
**Requirement**: AGE-01, AGE-03, AGE-05
**Status**: ✅ Complete

**Done when**:

- [x] `Agent::from_wire` reconhece `claude`, `opencode`, `cursor` e devolve `None` para o resto; `opencode2` não é um nome do fio, é um `comm` do `opencode`
- [x] `label` dá `Claude`, `opencode`, `Cursor`; `can_decide` é `true` para Claude e opencode e `false` para Cursor; `observe_reason` do Cursor é `o Cursor não avisa o Sentinel quando pede permissão`
- [x] `comms`, `cmdline_marker` e `resume_command` usam os valores do T1 (Cursor sem `comm`, com o marcador `/cursor-agent/versions/…/index.js`)
- [x] Testes `agent::tests::wire_names_round_trip`, `agent::tests::only_cursor_cannot_decide` e `agent::tests::comm_names_follow_the_spike`
- [x] Gate quick passa; 3 testes novos, nenhum removido

**Tests**: unit
**Gate**: quick
**Commit**: `feat(core): the Agent enum with label, comm and resume command`

---

### T4: Campos do protocolo

**What**: Acrescentar `agent`, `agent_pid`, `agent_starttime` aos corpos, `agent`, `observe_only`, `observe_reason` a `SessionInfo`, `can_decide` a `PendingInfo` e `IntegrationInfo`, todos com `#[serde(default)]`.
**Where**: `src/protocol.rs`
**Depends on**: T3
**Reuses**: `sessions_json_accepts_the_old_body_and_the_new_one` em `src/protocol.rs`
**Requirement**: AGE-01, AGE-02, AGE-17
**Status**: ✅ Complete

**Done when**:

- [x] Corpo antigo (sem `agent`, só `claude_pid`) desserializa e o `agent` efetivo é `claude`
- [x] `agent_pid` tem preferência sobre `claude_pid` quando os dois vêm
- [x] `SessionInfo` serializa `agent`, `observe_only` e `observe_reason`; um JSON antigo sem eles desserializa
- [x] Os literais de teste que listam todos os campos (`PermissionBody` em `src/render.rs:383` e `src/eventlog.rs:121`, `EventBody` em `src/render.rs:1191`, `SessionInfo` em `src/daemon/stream.rs:218` e `widget/src/model.rs:938`, `PendingInfo` em `src/daemon/stream.rs:231` e `widget/src/model.rs:951`) ganham só a linha do campo novo, a única edição de teste permitida (AGE-17); `sh dev/frozen-suite.sh` confirma
- [x] Testes `protocol::tests::body_without_agent_is_claude`, `protocol::tests::agent_pid_wins_over_claude_pid` e `protocol::tests::old_sessions_json_still_parses`
- [x] Gate quick passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(core): agent fields on the protocol, additive and defaulted`

---

### T5: `comm` por agente no `procinfo`

**What**: Acrescentar as variantes do `procinfo` que recebem o `Agent` (lista de `comm` ou argumento da `cmdline`), e fazer as de hoje chamá-las com o Claude.
**Where**: `src/procinfo.rs`
**Depends on**: T4
**Reuses**: `procinfo::fake` e `comm_is_claude` em `src/procinfo.rs:73-125`
**Requirement**: AGE-18, AGE-02
**Status**: ✅ Complete

**Done when**:

- [x] `find_agent(start, agent)`, `is_live_agent(id, agent)` e `verified_agent(pid, starttime, agent)` acrescentados; `comm_is_claude`, `find_claude`, `is_live_claude` e `verified` intactos e chamando as novas com `Agent::Claude`
- [x] Para o Cursor o processo casa só pela `cmdline` (argumento `…/cursor-agent/versions/<v>/index.js`) com o `starttime`; não lê `environ` nem `exe`; um processo de outro programa, com o mesmo `comm`, não casa (AD-065)
- [x] Testes `procinfo::tests::session_of_a_dead_or_reused_pid_expires_for_every_agent`, `procinfo::tests::finds_the_opencode_process_by_any_of_its_comm_names` e `procinfo::tests::finds_the_cursor_agent_process` e `procinfo::tests::another_program_is_not_taken_for_the_cursor_agent`
- [x] Gate quick passa; 4 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(core): per-agent process lookup in procinfo`

---

### T6: Agente na sessão

**What**: Guardar o `Agent` na `Session`, usar a chave `<agente>:<id>` para os agentes que não são o Claude, ler `agent_pid.or(claude_pid)` e listar o agente, `observe_only` e `observe_reason` em `GET /v1/sessions`.
**Where**: `src/daemon/state.rs`
**Depends on**: T5
**Reuses**: `Sessions::touch_session` em `src/daemon/state.rs:236-279`
**Requirement**: AGE-01, AGE-02, AGE-03, AGE-17
**Status**: ✅ Complete

**Done when**:

- [x] Corpo sem `agent` cria sessão `claude` com a chave de hoje; com `agent: opencode` a chave é `opencode:<id>`, e o mesmo id em dois agentes dá duas sessões
- [x] Qualquer literal de teste de `Session` que liste todos os campos ganha só a linha do campo novo (AGE-17)
- [x] `Session.claude` ganha o comentário de que guarda o processo de qualquer agente (AD-058)
- [x] Testes de integração em `tests/agent_core.rs`: `old_bodies_without_agent_list_the_session_as_claude`, `agent_field_is_listed_in_sessions`, `agent_pid_is_preferred_over_claude_pid`, `same_session_id_in_two_agents_is_two_sessions` e `observe_only_session_lists_flag_and_reason`
- [x] Gate full passa; 5 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(core): the agent on the session, listed in the snapshot`

---

### T7: Guarda de agente que só observa, `agent` inválido e token

**What**: Fazer `permission::handle` responder sem decisão e sem pendência para agente `observe_only`, e as rotas de agente recusarem `agent` desconhecido com `400` e a falta de token com `401`.
**Where**: `src/daemon/permission.rs`
**Depends on**: T6
**Reuses**: `permission::handle`, o teste de token de `tests/server_api.rs`
**Requirement**: AGE-04, AGE-13, AGENF-02
**Status**: ✅ Complete

**Done when**:

- [x] Pedido de permissão de agente que não pode decidir: resposta `{decision: null}`, nenhum `PendingRequest`, a fase da sessão não vira `pede_permissao`
- [x] `agent` desconhecido: `400`, nenhuma sessão criada, e o registro de integração usa o nome `desconhecido` (T10 prova o texto)
- [x] Rotas de agente sem token: `401`
- [x] Testes `observe_only_permission_request_creates_no_pending`, `unknown_agent_is_a_400_and_creates_no_session` e `agent_routes_require_the_token` em `tests/agent_core.rs`
- [x] Gate full passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(core): observe-only agents never create a pending request`

---

### T8: Retomada por agente

**What**: Trocar o `claude --resume` do fallback do `Abrir` pelo comando do agente da sessão; o opencode abre pelo worktree do diretório ou mostra o diretório e o comando.
**Where**: `src/focus.rs`
**Depends on**: T7
**Reuses**: `Target.claude`, o fallback de `src/focus.rs:129-134`, `:452`
**Requirement**: AGE-09
**Status**: ✅ Complete

**Done when**:

- [x] `Target` ganha o agente; o comando vem de `Agent::resume_command` (`claude --resume`, `opencode -s`, `agent --resume`) com o id cru da sessão
- [x] A regra de origem do Claude e do Cursor (`src/focus.rs:162-176`, `:230-262`) não muda; o opencode não usa pid nem `ORCA_WORKTREE_ID`, e sem worktree mostra o diretório e `opencode -s <id>` sem abrir terminal (AD-065); os literais de `Target` dos testes (`src/focus.rs:648`, `:673`, `:690`) ganham só a linha `agent`, a única edição de teste permitida (AGE-17)
- [x] Testes `focus::tests::resume_uses_the_command_of_the_agent`, `focus::tests::opencode_opens_the_worktree_of_the_directory_never_by_env_or_pid`, `focus::tests::opencode_outside_orca_shows_directory_and_command_without_a_terminal` e `focus::tests::cursor_resume_is_agent_dash_dash_resume_in_the_session_cwd`
- [x] Gate quick passa; 4 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(core): resume with the command of the session's agent`

---

### T9: Rótulo da notificação e resumo por agente

**What**: Pôr o nome do agente no título e no corpo da notificação quando há dois agentes na lista, e garantir a regra do resumo limpo para qualquer agente.
**Where**: `src/render.rs`
**Depends on**: T8
**Reuses**: `render.rs:112-240` e `:288-352` (`snippet`)
**Requirement**: AGE-01, AGE-12
**Status**: ✅ Complete

**Done when**:

- [x] `Sessions::agents_in_use()` calculado no daemon; o rótulo entra no título e no corpo só com dois ou mais agentes
- [x] O resumo sem `NO_REPLY` e sem quebras cruas, e vazio quando o agente não manda texto
- [x] Testes `render::tests::notification_names_the_agent_with_two_agents`, `render::tests::notification_has_no_label_with_one_agent` e `render::tests::snippet_is_clean_for_every_agent`
- [x] Gate quick passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(core): agent label in notifications and clean snippets for any agent`

---

### T10: Integrações com eventos não reconhecidos

**What**: Registrar o primeiro evento não reconhecido por agente e expô-lo em `GET /v1/integrations`, mantendo o último estado das sessões identificáveis.
**Where**: `src/daemon/integrations.rs`
**Depends on**: T9
**Reuses**: `eventlog`, o roteador de `src/daemon/server.rs:89-97`
**Requirement**: AGE-13
**Status**: ✅ Complete

**Done when**:

- [x] `note_unrecognized(agent, now)` guarda só o primeiro instante; `GET /v1/integrations` lista `agent` e `since`; o nome é um `Agent` conhecido ou o literal `desconhecido`, nunca o texto do corpo
- [x] `note_recognized(agent)` apaga o aviso do agente quando um evento reconhecido dele chega depois; sem esse evento o aviso fica até o daemon reiniciar
- [x] Um evento não reconhecido com sessão identificável não muda o estado dela
- [x] Testes `unrecognized_event_is_listed_in_integrations`, `unrecognized_event_keeps_the_last_known_state`, `unknown_agent_name_is_recorded_as_desconhecido_never_the_body_text`, `warning_clears_after_a_recognized_event_of_the_same_agent` e `warning_stays_until_restart_without_a_recognized_event` em `tests/agent_core.rs`
- [x] Gate full passa; 5 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(core): record agents whose events are not recognized`

---

### T11: Linha de integração no `sentinel status`

**What**: Imprimir `integração <agente>: eventos não reconhecidos desde <data/hora>` quando o daemon lista a integração.
**Where**: `src/status.rs`
**Depends on**: T10
**Reuses**: `src/status.rs` (formato das linhas de hoje)
**Requirement**: AGE-13
**Status**: ✅ Complete

**Done when**:

- [x] A linha sai por agente afetado e não sai quando não há aviso
- [x] Testes `status::tests::status_prints_the_integration_line` e `status::tests::status_is_unchanged_without_integration_notes`
- [x] Gate quick passa; 2 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(core): sentinel status names agents with unrecognized events`

---

### T12: Regras do widget: rótulo, linha de observação, contadores e aviso

**What**: Pôr no `model` as regras puras: mostrar o rótulo, a linha `Só observação neste agente` no lugar dos botões, a dica do rótulo, os contadores e o aviso de integração.
**Where**: `widget/src/model.rs`
**Depends on**: T11
**Reuses**: Regras e testes de contadores do v3 em `widget/src/model.rs`
**Requirement**: AGE-01, AGE-03, AGE-04, AGE-13
**Status**: ✅ Complete

**Done when**:

- [x] `show_agent_label`, `card_actions`, `agent_tooltip` e `integration_notice` como funções puras; `observe_only` entra em rodando e terminou e nunca no âmbar
- [x] Testes `model::tests::label_shows_with_two_agents`, `model::tests::label_hidden_with_one_agent`, `model::tests::observe_only_card_has_the_line_and_no_buttons`, `model::tests::observe_reason_is_the_label_tooltip`, `model::tests::observe_only_counts_in_running_and_done_never_amber`, `model::tests::card_returns_to_buttons_when_the_agent_can_decide` e `model::tests::integration_notice_has_one_line_per_agent`
- [x] Gate quick passa; 7 testes novos, nenhum removido

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): agent label and observe-only rules in the model`

---

### T13: Ligação GTK do rótulo, da linha e do aviso

**What**: Desenhar o rótulo do agente, a linha de observação com a dica e o aviso do cabeçalho, usando as regras do `model`.
**Where**: `widget/src/view.rs`
**Depends on**: T12
**Reuses**: `view.rs:368-462`, `widget/src/style.css` (classes do v3)
**Requirement**: AGE-01, AGE-03, AGE-13
**Status**: ✅ Complete

**Done when**:

- [x] O rótulo aparece junto ao nome do cartão e na linha de `Terminou`, só com dois agentes; o `style.css` continua sem hex e sem família de fonte (os testes de `style_tests` do v3 passam)
- [x] A linha `Só observação neste agente` ocupa o lugar dos botões; a dica do rótulo mostra o motivo
- [x] O aviso de integração é uma linha no cabeçalho do expandido; a pílula não muda
- [x] Estado `multiagente` acrescentado às capturas (`--capture`) com Claude, opencode e Cursor, e julgado no walk, sem tocar a tela do dono
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): draw the agent label, the observe-only line and the integration notice`

---

### T14: Hook que não trava nenhum agente

**What**: Aceitar `sentinel hook --agent <nome>` e garantir que, sem daemon, o hook de qualquer agente sai com 0 e sem saída.
**Where**: `src/main.rs`
**Depends on**: T13
**Reuses**: `src/hook.rs` (`run`)
**Requirement**: AGE-14, AGE-17
**Status**: ✅ Complete

**Done when**:

- [x] `--agent` aceita `claude` (padrão) e `cursor`; sem a flag o comportamento é o de hoje
- [x] Teste `hook_exits_zero_and_silent_without_daemon_for_every_agent` em `tests/agent_hook.rs`
- [x] Gate full passa; 1 teste novo, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(hook): the --agent flag and fail-open for every agent`

---

### T15: Escolha de agentes e registro de instalação

**What**: Criar a regra pura da escolha (detectados mais `include`, menos `skip`) e o formato dela no registro de instalação.
**Where**: `src/installer/agents/mod.rs`
**Depends on**: T14
**Reuses**: `install_record` em `src/installer/mod.rs:153`
**Requirement**: AGE-10, AGENF-04
**Status**: ✅ Complete

**Done when**:

- [x] `Choice { include, skip }`, `resolve(detected, choice)` e a leitura e a escrita de `agents` no registro, sem mudar o que o registro do Claude guarda hoje
- [x] `detect(paths, path_var)` conforme o design; um agente não detectado não aparece em `resolve` sem `include`
- [x] Testes `installer::agents::tests::resolve_is_detected_plus_include_minus_skip`, `installer::agents::tests::undetected_agent_is_left_out` e `installer::agents::tests::old_install_record_without_agents_still_reads`
- [x] Gate quick passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(installer): the agent choice and its record`

---

### T16: `--agent`, `--skip-agent` e o resumo do `install`

**What**: Ligar as flags ao `install`, rejeitar `--skip-agent claude`, imprimir o resumo por agente e remover o que o Sentinel tinha acrescentado num agente pulado.
**Where**: `src/installer/mod.rs`
**Depends on**: T15
**Reuses**: `install`, `Report`, `write_backup`, `write_atomic` em `src/installer/mod.rs`
**Requirement**: AGE-10, AGENF-04, AGE-17
**Status**: ✅ Complete

**Done when**:

- [x] Sem flags e sem terminal o `install` integra o Claude e os detectados, sem ler o stdin (agentes de teste fazem a integração; o Claude fica como hoje)
- [x] `--agent` integra mesmo sem detectar e grava; `--skip-agent` remove o que era nosso, grava e não toca nos outros; `--skip-agent claude` sai com erro de uso e não muda nada
- [x] O resumo lista por agente o que entrou e onde e o que o `uninstall` remove, e não cita agente não detectado nem pulado; um agente não detectado e não pedido não tem arquivo criado nem alterado
- [x] Testes `install_without_flags_integrates_detected_agents_and_never_reads_stdin`, `agent_flag_integrates_an_undetected_agent_and_records_it`, `skip_agent_removes_ours_and_records_the_skip`, `skip_agent_claude_is_a_usage_error`, `summary_lists_each_integrated_agent_and_omits_the_others` e `undetected_agent_is_not_touched` em `tests/agent_install.rs`
- [x] Gate full passa; 6 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): --agent, --skip-agent and the per-agent summary`

---

### T17: `update` reaplica a escolha, `uninstall` e idempotência

**What**: Provar que o `update` reaplica a escolha gravada, que o `uninstall` remove só o que é nosso e que o `install` repetido não duplica nada, e que um arquivo de agente inválido não é escrito.
**Where**: `tests/agent_install.rs`
**Depends on**: T16
**Reuses**: Fixtures e `System` falso de `tests/update_cli.rs` e `tests/install.rs`
**Requirement**: AGE-10, AGE-11, AGENF-04
**Status**: ✅ Complete

**Done when**:

- [x] Testes `update_reapplies_the_recorded_choice`, `uninstall_removes_only_what_the_sentinel_added`, `install_twice_is_idempotent_for_every_agent` e `invalid_agent_config_is_not_written_and_others_proceed`
- [x] Os testes de `tests/install.rs` e `tests/update_cli.rs` passam sem alteração (`sh dev/frozen-suite.sh`)
- [x] Gate full passa; 4 testes novos, nenhum removido

**Tests**: integration
**Gate**: full
**Commit**: `test(installer): update reapply, uninstall and idempotence per agent`

---

### T18: Tradutor do opencode e contrato da v2.6.5

**What**: Traduzir os eventos do opencode para os corpos do daemon e cobrir com os payloads reais da v2.6.5 do T1.
**Where**: `src/agents/opencode.rs`
**Depends on**: T17
**Reuses**: `translate::event_body` em `src/hook/translate.rs`; `WAITING_TYPES` em `src/daemon/state.rs`
**Requirement**: AGE-05, AGE-07, AGE-12, AGENF-05
**Status**: ✅ Complete

**Done when**:

- [x] `tests/fixtures/agents/opencode/2.6.5/*.json` copiados de `.specs/features/multiagente/spike/opencode-2.6.5/`, sanitizados (`REDACTED`)
- [x] `session.execution.started` vira `UserPromptSubmit`; `succeeded`, `interrupted` e `failed` viram `Stop`; `form.created` (sessão em `data.form.sessionID`) vira `Notification` `elicitation_dialog`; `permission.asked` vira pedido com ferramenta e assunto de `action` e `resources`; `permission.replied` vira `Replied`; formato novo vira `Unrecognized`; o diretório, o pid e o texto vêm do envelope do plugin
- [x] O binário `opencode` e o `opencode2` dão o mesmo agente `opencode`
- [x] O texto do evento passa pela regra do resumo limpo
- [x] Testes `agents::opencode::tests::opencode_contract_v2_6_5_payloads_translate`, `agents::opencode::tests::opencode_and_opencode2_are_one_agent_labeled_opencode`, `agents::opencode::tests::opencode_text_with_no_reply_and_raw_newlines_is_a_clean_snippet` e `agents::opencode::tests::unknown_event_shape_is_unrecognized`
- [x] Gate quick passa; 4 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(opencode): translate v2 events with contract fixtures of 2.6.5`

---

### T19: Rota de eventos do opencode e o ciclo do pedido

**What**: Receber o corpo cru em `POST /v1/agents/{agent}/event`, criar e fechar pedidos, deduplicar por id e reconciliar.
**Where**: `src/daemon/agents.rs`
**Depends on**: T18
**Reuses**: `events::handle`, `permission::handle`, `PendingRequest`
**Requirement**: AGE-05, AGE-06, AGE-07, AGE-13
**Status**: ✅ Complete

**Done when**:

- [x] `session.execution.started`, `session.execution.succeeded` e `form.created` levam a sessão a `rodando`, `terminou` e `esperando`
- [x] `permission.asked` cria o pedido com `can_always` e `can_decide` `true`; repetido com o mesmo id mantém um pedido e o segundo responde na hora sem decisão; evento de estado repetido com o mesmo id não notifica duas vezes; `permission.replied` fecha o pedido; resposta de pedido desconhecido é ignorada
- [x] Formato não reconhecido chama `integrations::note_unrecognized` e não derruba as outras sessões
- [x] Testes `opencode_execution_started_lists_a_running_opencode_session`, `opencode_execution_succeeded_marks_terminou`, `opencode_interrupted_or_failed_execution_marks_terminou`, `duplicate_state_event_id_notifies_once`, `opencode_form_created_marks_esperando`, `opencode_permission_asked_creates_a_decidable_pending`, `permission_replied_elsewhere_closes_the_pending`, `duplicate_permission_asked_keeps_one_pending` e `unrecognized_opencode_event_is_flagged_and_other_sessions_keep_working` em `tests/agent_opencode.rs`
- [x] Gate full passa; 9 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(opencode): the daemon route for opencode events and permissions`

---

### T20: Resposta ao servidor do opencode

**What**: Devolver `once`, `always` ou `reject` ao plugin na resposta da requisição longa dele (caminho A, AD-065), sem ler a credencial do opencode.
**Where**: `src/daemon/opencode_client.rs`
**Depends on**: T19
**Reuses**: `permission::handle`; daemon real de `tests/daemon_bin.rs`
**Requirement**: AGE-06, AGENF-01
**Status**: ✅ Complete

**Done when**:

- [x] A decisão do widget sai na resposta da requisição longa do plugin como `once`, `always` ou `reject`, e `opencode_client.rs` tem só os tipos de resposta
- [x] Pedido já respondido fora do Sentinel: o `permission.replied` o fecha e a sessão continua
- [x] Pedido sem decisão fecha no `timeout_secs`; no caminho A, a conexão do plugin que cai com o pedido aberto fecha o pedido na hora; nos dois casos a sessão vai a `Esperando você`
- [x] Testes `approve_once_sends_once_and_session_runs_again`, `always_sends_always`, `deny_sends_reject`, `opencode_credential_is_never_read_nor_logged`, `pending_without_decision_closes_at_the_timeout` e `plugin_connection_lost_closes_the_pending` em `tests/agent_opencode.rs`; o último usa uma senha de teste e procura por ela no log, no `events.jsonl`, na saída do `status` e nos cartões
- [x] Gate full passa; 6 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(opencode): reply once, always or reject to the opencode server`

---

### T21: `node` na imagem de desenvolvimento

**What**: Acrescentar o `node` à imagem de `dev/Dockerfile` para o teste do plugin rodar em `dev/cargo` e na CI.
**Where**: `dev/Dockerfile`
**Depends on**: T20
**Reuses**: `dev/Dockerfile`
**Requirement**: AGENF-05
**Status**: ✅ Complete

**Done when**:

- [x] `dev/cargo` constrói a imagem nova e `node --version` roda dentro dela
- [x] Nenhum teste existente muda; o tamanho da imagem e o tempo de build ficam registrados no commit
- [x] O `node` é dependência só de desenvolvimento e de CI (a CI usa a mesma imagem): a spec a registra em Assumptions e a T31 a anota no README
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `build(dev): node in the development image for the opencode plugin test`

---

### T22: Plugin do opencode

**What**: Escrever `sentinel.js`: envia os eventos ao daemon com diretório, pid e texto, responde às permissões e relista as pendentes ao reconectar.
**Where**: `src/installer/agents/opencode_plugin.js`
**Depends on**: T21
**Reuses**: Desenho do plugin do Orca em `~/.config/opencode/plugins/orca-opencode-status-tui/tui.js` (só leitura)
**Requirement**: AGE-06, AGE-14, AGENF-01
**Status**: ✅ Complete

**Done when**:

- [x] O plugin lê a porta e o token do arquivo do Sentinel a cada evento e nunca os guarda nem os loga
- [x] Busca o diretório com `ctx.session.get`, guarda o texto do último `session.text.ended`, manda o pid e o `starttime` do próprio processo, responde com `ctx.permission.reply` e ignora `Permission request not found`
- [x] Sem daemon, o evento é descartado sem erro
- [x] Ao reconectar, relista as permissões pendentes e envia só as que o daemon não tem
- [x] Testes `plugin_drops_the_event_silently_without_daemon`, `plugin_relists_pending_permissions_on_reconnect_without_duplicates` e `plugin_does_not_reply_when_the_decision_is_null` em `tests/agent_opencode_plugin.rs`, que rodam o plugin com `node` contra um contexto falso e um daemon falso em `127.0.0.1`
- [x] Gate full passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0
- [x] Teste `plugin_sends_the_turn_text_with_its_stop_and_not_with_the_next` em `tests/agent_opencode_plugin.rs`, com o `session.text.ended` real em `tests/fixtures/agents/opencode/2.6.7/` (review do PR 102)

**Formato do resumo**: `data.sessionID` e `data.text` de `session.text.ended`, capturados no opencode 2.6.7 em contêiner sem rede, com modelo falso. O T1 não capturou esse evento na 2.6.5, então o formato não está confirmado nessa versão. Se o campo faltar, o `Stop` sai sem resumo.

**Tests**: integration
**Gate**: full
**Commit**: `feat(opencode): the plugin that forwards events and answers permissions`

---

### T23: Instalador do opencode

**What**: Gravar `sentinel.js` no diretório de plugins, removê-lo no `uninstall` e manter os plugins de terceiros.
**Where**: `src/installer/agents/opencode.rs`
**Depends on**: T22
**Reuses**: `write_atomic`, `is_ours` como modelo
**Requirement**: AGE-10, AGE-11
**Status**: ✅ Complete

**Done when**:

- [x] O `install` grava `~/.config/opencode/plugins/sentinel.js` só se o conteúdo mudou; o `uninstall` só remove o arquivo que tem o conteúdo gravado no registro
- [x] Fixture do diretório de plugins com o plugin do Orca (`orca-opencode-status-tui/`) e outro plugin de terceiro: ficam como estão, na mesma ordem relativa, depois de `install` e de `uninstall`
- [x] Testes `opencode_install_writes_the_plugin_and_uninstall_removes_it`, `opencode_install_keeps_third_party_plugins` e `uninstall_keeps_third_party_entries_in_order` (criado aqui com a parte do opencode) em `tests/agent_install.rs`; `install_twice_is_idempotent_for_every_agent` e `invalid_agent_config_is_not_written_and_others_proceed` ganham o caso do opencode
- [x] Gate full passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): integrate opencode with a plugin and keep third-party plugins`

---

### T24: Fim da fase do opencode: fluxo completo e suíte

**What**: Rodar o fluxo ponta a ponta do opencode no daemon real com o servidor e o plugin falsos, e a suíte inteira.
**Where**: `tests/agent_opencode.rs`
**Depends on**: T23
**Reuses**: `tests/daemon_bin.rs` (daemon real em processo)
**Requirement**: AGE-05, AGE-06, AGE-17
**Status**: ✅ Complete

**Done when**:

- [x] Teste `opencode_flow_from_event_to_reply_through_the_real_daemon` percorre `permission.asked`, decisão pelo `POST /v1/requests/{id}/decision` e a resposta no servidor falso
- [x] `dev/cargo test --workspace --all-targets` verde e `sh dev/frozen-suite.sh` sai 0
- [x] Gate build passa

**Tests**: integration
**Gate**: build
**Commit**: `test(opencode): end-to-end flow through the real daemon`

**Correções do QA no PR 102 (head 4554c8b)**: (1) só a instância do plugin dona da sessão reporta o pedido, e resposta recusada vira `sentinel.reply_failed`; (2) fim de turno cancela o pedido aberto; (3) queda da conexão do plugin leva a `Esperando você`, só no opencode (o hook do Claude não mudou); (4) sufixo do nome pelos 4 últimos caracteres do id, 6 se ainda coincidir; (5) marca no plugin, backup do `sentinel.js` de terceiro e `uninstall` só do que tem a marca. Depois, decisão do Tech Lead (AGE-11): `sentinel.js` que é link simbólico não é tocado pelo `install` nem pelo `uninstall`.

---

### T25: Tradutor do Cursor e contrato por versão

**What**: Traduzir `beforeSubmitPrompt` e `stop` do Cursor, e cobrir com os payloads reais da versão do `cursor-agent` testada.
**Where**: `src/agents/cursor.rs`
**Depends on**: T24
**Reuses**: `src/agents/opencode.rs` (mesma forma)
**Requirement**: AGE-04, AGE-08, AGENF-05

**Done when**:

- [x] `tests/fixtures/agents/cursor/<versão do T1>/*.json` copiados de `.specs/features/multiagente/spike/`, sanitizados
- [x] `beforeSubmitPrompt` vira `UserPromptSubmit`; `stop`, com `completed`, `aborted` ou `error`, vira `Stop`; os outros eventos viram `Ignore`; payload sem `conversation_id` ou sem `hook_event_name` vira `Unrecognized`; o diretório é `workspace_roots[0]`
- [x] Nenhum evento do Cursor vira `Notification` nem pedido de permissão
- [x] Testes `agents::cursor::tests::cursor_contract_payloads_translate_per_version`, `agents::cursor::tests::cursor_stop_is_stop_for_every_status` e `agents::cursor::tests::cursor_never_yields_a_wait_or_a_permission`
- [x] Gate quick passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: unit
**Gate**: quick
**Commit**: `feat(cursor): translate hook payloads with contract fixtures`

---

### T26: Hook `--agent cursor`

**What**: Rodar o caminho do Cursor no hook: lê o stdin, traduz, envia o evento com o pid do processo do Cursor e nunca escreve no stdout.
**Where**: `src/hook/cursor.rs`
**Depends on**: T25, e a feature `abrir-origem` na `main` (`origin_from_chain`, AD-067)
**Reuses**: `src/hook.rs` (`run`, `EVENT_TIMEOUT`); `procinfo::find_agent` da T5 (reconhece o Cursor pela `cmdline`)
**Requirement**: AGE-04, AGE-13, AGE-14

**Done when**:

- [x] O hook lê a origem da cadeia do processo do Cursor com `origin_from_chain` e a envia no corpo (ABR-07, `abrir-origem`); teste `cursor_hook_sends_the_orca_origin` em `tests/agent_cursor.rs`
- [x] Saída 0 e stdout vazio para evento reconhecido, ignorado, não reconhecido e daemon fora do ar
- [x] Evento não reconhecido avisa o daemon (`unrecognized`) sem sessão criada
- [x] Testes `cursor_hook_exits_zero_with_empty_stdout` e `unrecognized_cursor_payload_exits_zero_and_flags_the_agent` em `tests/agent_cursor.rs`; `hook_exits_zero_and_silent_without_daemon_for_every_agent` ganha o caso `--agent cursor`
- [x] Gate full passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(cursor): the observe-only hook, silent and always exit 0`

---

### T27: O hook do Claude ignora o payload do Cursor

**What**: Fazer o hook do Claude reconhecer o payload do Cursor importado (formato do T1) e sair sem criar sessão `claude`.
**Where**: `src/hook.rs`
**Depends on**: T26
**Reuses**: `HookInput` em `src/protocol.rs:6-28`
**Requirement**: AGE-19

**Done when**:

- [x] `claude::is_foreign_payload` verdadeiro para o payload com `cursor_version` registrado no spike; o hook do Claude sai com 0 sem saída e sem `POST`
- [x] Payloads do Claude de `tests/fixtures/` seguem como hoje
- [x] Teste `claude_hook_ignores_the_cursor_payload` em `tests/agent_cursor.rs`
- [x] Gate full passa; 1 teste novo, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `fix(hook): the Claude hook ignores the Cursor import payload`

---

### T28: Instalador do Cursor

**What**: Acrescentar as entradas do Sentinel em `~/.cursor/hooks.json` depois das de terceiros, reconhecê-las pelo comando e desfazer só elas.
**Where**: `src/installer/agents/cursor.rs`
**Depends on**: T27
**Reuses**: `write_hooks`, `is_ours` em `src/installer/settings.rs:26-44`; `tests/fixtures/settings_existing.json` como modelo
**Requirement**: AGE-10, AGE-11, AGE-04

**Done when**:

- [x] Assina só `beforeSubmitPrompt` e `stop`; nenhum de `beforeShellExecution`, `beforeMCPExecution`, `preToolUse`, `beforeReadFile`, `subagentStart`
- [x] Fixture `tests/fixtures/cursor_hooks_third_party.json` com entradas do Orca e do rtk (`preToolUse`, `beforeSubmitPrompt`, `stop`, `postToolUse`, `beforeShellExecution`) sanitizada: depois do `install` cada entrada de terceiro tem o mesmo conteúdo e a mesma ordem relativa, e as nossas vêm depois; depois do `uninstall` o arquivo tem só as entradas de terceiros na mesma ordem
- [x] Entrada nossa antiga é substituída no mesmo lugar; `hooks.json` ausente é criado só com as nossas; JSON inválido não é escrito
- [x] Testes `cursor_install_subscribes_only_the_two_non_blocking_events` e `cursor_install_keeps_third_party_hooks_in_order` em `tests/agent_install.rs`; `uninstall_keeps_third_party_entries_in_order`, `install_twice_is_idempotent_for_every_agent` e `invalid_agent_config_is_not_written_and_others_proceed` ganham o caso do Cursor
- [x] Gate full passa; 3 testes novos, nenhum removido; `sh dev/frozen-suite.sh` sai 0

**Tests**: integration
**Gate**: full
**Commit**: `feat(installer): integrate Cursor in hooks.json and keep third-party hooks`

---

### T29: Fim da fase do Cursor: sessão observada de ponta a ponta

**What**: Provar no daemon real que a sessão do Cursor vai de `Rodando` a `Terminou`, não espera nem pede e traz a linha e a dica; rodar a suíte inteira.
**Where**: `tests/agent_cursor.rs`
**Depends on**: T28
**Reuses**: `tests/daemon_bin.rs`
**Requirement**: AGE-03, AGE-04, AGE-08

**Done when**:

- [x] Testes `cursor_before_submit_prompt_marks_rodando_with_the_cursor_label`, `cursor_stop_is_terminou_for_every_status`, `cursor_session_never_waits_or_asks` e `cursor_card_says_observe_only_with_the_reason`
- [x] `dev/cargo test --workspace --all-targets` verde e `sh dev/frozen-suite.sh` sai 0
- [x] Gate build passa

**Tests**: integration
**Gate**: build
**Commit**: `test(cursor): observe-only session end to end`

**Depois da T29, decisão do Tech Lead (PR 105)**: um `Terminou` sem texto notifica `Turno encerrado.` para os três agentes (o Cursor nunca traz texto; o opencode antes ficava em silêncio); o Claude não muda.

**FAIL do QA no PR 105**: um turno abortado ou com erro no Cursor manda dois `stop` e notificava duas vezes. Decisão final do Tech Lead: dedup por `generation_id`, só no Cursor, com os 8 últimos por sessão (a regra por fase perdia o fim de prompts enfileirados).

**Contrato da 2026.12.23-045d656**: os três payloads foram gravados num contêiner sem rede, `HOME` vazio e API falsa em `127.0.0.1` (o `Run` responde erro, então o `stop` vem com `status: "error"`). Na versão nova o `stop` traz `transcript_path` preenchido; o Sentinel não o lê.

---

### T30: Medição de memória com três agentes e dez sessões

**What**: Medir o widget no modo leve com dez sessões de três agentes pelo harness do AD-032 e registrar em `measurements.md`.
**Where**: `.specs/features/multiagente/measurements.md`
**Depends on**: T29
**Reuses**: `dev/perf/container.sh`, `dev/perf/measure.sh`; `.specs/features/widget-redesign-v3/measurements.md`
**Requirement**: AGENF-03

**Done when**:

- [x] O harness sintético gera sessões com `agent` `claude`, `opencode` e `cursor` (ajuste em `dev/perf/`, no mesmo commit)
- [x] `PERF_IMAGE=noble dev/perf/container.sh <widget> --runs 5 --renderer cairo --sessions 10` (display virtual, nada na tela do dono); mediana e mín–máx de Anonymous + Swap e de RSS contra 25 MB e 80 MB
- [x] Se passar de 25 MB ou de 80 MB, o commit diz e o worker para e volta ao coordenador
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(spec): memory with three agents and ten sessions`

---

### T31: Documentação

**What**: Documentar no README os agentes suportados, `--agent` e `--skip-agent`, o que o `uninstall` remove e o que é só observação; a versão sobe para `0.5.0` no PR da release, não nesta task.
**Where**: `README.md`
**Depends on**: T30
**Reuses**: `README.md` (seção de instalação)
**Requirement**: AGE-10

**Done when**:

- [x] O README descreve os três agentes, o que cada um faz e o que não faz (Cursor só observa), as flags e a escolha gravada
- [x] O README anota que o `node` entra na imagem de `dev/` só para testar o plugin do opencode, e que quem instala o Sentinel não precisa dele
- [x] Esta task não mudou a versão; o `Cargo.toml` passou a `0.5.0` no PR da release
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs: supported agents, install flags and observe-only`

---

## Checks

**C1** - `spike.md` traz o payload do hook atual dentro do Cursor, com os campos e a presença de `session_id` (AGE-15, Spike AC 1)
Proof: walk - abrir `spike.md`: a seção do Cursor lista os campos e diz se `session_id` vem

**C2** - `spike.md` traz o esquema de autenticação do servidor do opencode v2 e qual cliente responde à permissão, sem o valor (AGE-15, Spike AC 2)
Proof: walk - abrir `spike.md`: cabeçalho, origem da credencial e o caminho A ou B, sem valor

**C3** - `spike.md` traz o `comm` de `claude`, `opencode`, `opencode2`, `cursor-agent` e `agent` (AGE-15, Spike AC 3)
Proof: walk - abrir `spike.md`: tabela com os cinco `comm` e os cinco `exe`

**C4** - `spike.md` registra se o Cursor evita pedir o que ele já libera (AGE-15, Spike AC 4)
Proof: walk - abrir `spike.md`: a observação sobre aprovação do Cursor

**C5** - `spike.md` tem exatamente uma linha `Decisão: ` e ela é `seguir` ou `voltar ao dono` (AGE-15, Spike AC 5)
Proof: `test "$(grep -cE '^Decisão: (seguir|voltar ao dono)$' .specs/features/multiagente/spike.md)" = 1`

**C6** - Nenhuma task depois da T1 começa sem `Decisão: seguir` (AGE-15, Spike AC 6)
Proof: walk - a T2 lista `spike.md` terminado em `Decisão: seguir` como primeiro item, e o commit da T2 vem depois do da T1

**C7** - O spike não tocou a tela do dono, a rede externa nem o Orca do dono sem o OK registrado (AGE-16, Spike AC 7)
Proof: walk - `spike.md` diz que usou só `127.0.0.1` e o contêiner, ou cita o OK do coordenador

**C8** - `spike.md` e `spike/` não trazem o valor de senha, chave ou token (AGE-16, AGENF-01, Spike AC 8)
Proof: `! grep -rEiq '(password|api_?key|token|secret)"? *[:=] *"?[A-Za-z0-9+/_-]{12,}' .specs/features/multiagente/spike.md .specs/features/multiagente/spike`

**C9** - A suíte de `f5a276e` passa, e o corpo de cada teste e helper de teste só difere por campo novo acrescentado a um literal ou pela exceção estreita caminho:fn que iguala `ebe9101` (AGE-17, Núcleo AC 1)
Proof: sh dev/frozen-suite.sh

**C10** - O `frozen-suite` aceita o campo acrescentado e os testes novos (AGE-17, Núcleo AC 1)
Proof: run unit | test frozen_suite_accepts_an_added_struct_field_and_new_tests ... ok

**C11** - O `frozen-suite` rejeita um `assert` afrouxado (AGE-17, Núcleo AC 1)
Proof: run unit | test frozen_suite_rejects_a_loosened_assert ... ok

**C12** - O `frozen-suite` rejeita um teste removido (AGE-17, Núcleo AC 1)
Proof: run unit | test frozen_suite_rejects_a_removed_test ... ok

**C13** - O `frozen-suite` rejeita uma edição de teste em `tests/` (AGE-17, Núcleo AC 1)
Proof: run unit | test frozen_suite_rejects_an_edited_test_in_tests_dir ... ok

**C14** - Corpo sem `agent` lista a sessão como `claude` (AGE-02, Núcleo AC 2)
Proof: run unit | test old_bodies_without_agent_list_the_session_as_claude ... ok

**C15** - `GET /v1/sessions` lista o `agent` enviado no corpo (AGE-01, Núcleo AC 3)
Proof: run unit | test agent_field_is_listed_in_sessions ... ok

**C16** - `agent` desconhecido responde `400` e não cria sessão (AGE-13, Núcleo AC 4)
Proof: run unit | test unknown_agent_is_a_400_and_creates_no_session ... ok

**C17** - O nome de agente desconhecido aparece como `desconhecido`, nunca o texto do corpo (AGE-13, Núcleo AC 4)
Proof: run unit | test unknown_agent_name_is_recorded_as_desconhecido_never_the_body_text ... ok

**C18** - `agent_pid` vale mais que `claude_pid` quando os dois vêm (AGE-02, Núcleo AC 5)
Proof: run unit | test agent_pid_is_preferred_over_claude_pid ... ok

**C19** - Pid morto ou reaproveitado expira a sessão de qualquer agente (AGE-18, Núcleo AC 6)
Proof: run unit | test procinfo::tests::session_of_a_dead_or_reused_pid_expires_for_every_agent ... ok

**C20** - Sessão de agente que só observa lista `observe_only: true` e o motivo (AGE-03, Núcleo AC 7)
Proof: run unit | test observe_only_session_lists_flag_and_reason ... ok

**C21** - Pedido de permissão de agente que só observa não cria pendência nem estado `pede_permissao` (AGE-04, Núcleo AC 8)
Proof: run unit | test observe_only_permission_request_creates_no_pending ... ok

**C22** - Com dois agentes na lista o rótulo aparece em cada cartão e em cada `Terminou` (AGE-01, Núcleo AC 9)
Proof: run unit | test model::tests::label_shows_with_two_agents ... ok

**C23** - Com um agente só o rótulo fica escondido (AGE-01, Núcleo AC 10)
Proof: run unit | test model::tests::label_hidden_with_one_agent ... ok

**C24** - Com dois agentes a notificação traz o nome do agente, e com um não traz (AGE-01, Núcleo AC 11)
Proof: run unit | test render::tests::notification_names_the_agent_with_two_agents ... ok

**C25** - O cartão `observe_only` mostra `Só observação neste agente` e nenhum botão `Aprovar` ou `Negar` (AGE-03, Núcleo AC 12)
Proof: run unit | test model::tests::observe_only_card_has_the_line_and_no_buttons ... ok

**C26** - A dica do rótulo de uma sessão `observe_only` é o `observe_reason` (AGE-03, Núcleo AC 13)
Proof: run unit | test model::tests::observe_reason_is_the_label_tooltip ... ok

**C27** - `observe_only` conta em Rodando e Terminou e nunca no âmbar (AGE-04, Núcleo AC 14)
Proof: run unit | test model::tests::observe_only_counts_in_running_and_done_never_amber ... ok

**C28** - Quando o agente passa a decidir o cartão volta aos botões sem ação do usuário (AGE-03, Núcleo AC 15)
Proof: run unit | test model::tests::card_returns_to_buttons_when_the_agent_can_decide ... ok

**C29** - `Abrir` retoma com o comando do agente da sessão e a regra de origem do Orca segue igual (AGE-09, Núcleo AC 16)
Proof: run unit | test focus::tests::resume_uses_the_command_of_the_agent ... ok

**C30** - O resumo de qualquer agente sai sem `NO_REPLY` e sem quebras cruas, e vazio sem texto (AGE-12, Núcleo AC 17)
Proof: run unit | test render::tests::snippet_is_clean_for_every_agent ... ok

**C31** - Evento não reconhecido entra em `GET /v1/integrations` sem criar cartão (AGE-13, Núcleo AC 18)
Proof: run unit | test unrecognized_event_is_listed_in_integrations ... ok

**C32** - `sentinel status` imprime `integração <agente>: eventos não reconhecidos desde <data/hora>` (AGE-13, Núcleo AC 19)
Proof: run unit | test status::tests::status_prints_the_integration_line ... ok

**C33** - O cabeçalho do widget traz uma linha de aviso por agente afetado (AGE-13, Núcleo AC 19)
Proof: run unit | test model::tests::integration_notice_has_one_line_per_agent ... ok

**C34** - O cartão da sessão com evento não reconhecido mantém o último estado (AGE-13, Núcleo AC 20)
Proof: run unit | test unrecognized_event_keeps_the_last_known_state ... ok

**C35** - Sem daemon o hook de qualquer agente sai 0 e sem saída (AGE-14, Núcleo AC 21)
Proof: run unit | test hook_exits_zero_and_silent_without_daemon_for_every_agent ... ok

**C36** - Nenhuma credencial de agente aparece no log, no `events.jsonl`, no `status` nem nos cartões (AGENF-01, Núcleo AC 22)
Proof: run unit | test opencode_credential_is_never_read_nor_logged ... ok

**C37** - Rota de agente sem token responde `401` (AGENF-02, Núcleo AC 23)
Proof: run unit | test agent_routes_require_the_token ... ok

**C38** - O Cursor é reconhecido pela `cmdline`, e um processo de outro programa não é tomado por ele (AGE-18, Núcleo AC 24)
Proof: run unit | test procinfo::tests::another_program_is_not_taken_for_the_cursor_agent ... ok

**C39** - O aviso some quando chega um evento reconhecido do mesmo agente (AGE-13, Núcleo AC 25)
Proof: run unit | test warning_clears_after_a_recognized_event_of_the_same_agent ... ok

**C40** - Sem evento reconhecido o aviso fica até o daemon reiniciar (AGE-13, Núcleo AC 25)
Proof: run unit | test warning_stays_until_restart_without_a_recognized_event ... ok

**C41** - `install` sem flags e sem terminal integra os detectados sem ler o stdin (AGE-10, Instalação AC 1)
Proof: run unit | test install_without_flags_integrates_detected_agents_and_never_reads_stdin ... ok

**C42** - `--agent` integra um agente não detectado e grava a escolha (AGE-10, Instalação AC 2)
Proof: run unit | test agent_flag_integrates_an_undetected_agent_and_records_it ... ok

**C43** - `--skip-agent` remove o que era nosso, grava o `skip` e não toca nos outros (AGE-10, AGENF-04, Instalação AC 3)
Proof: run unit | test skip_agent_removes_ours_and_records_the_skip ... ok

**C44** - `--skip-agent claude` sai com erro de uso e não muda nada (AGE-10, Instalação AC 4)
Proof: run unit | test skip_agent_claude_is_a_usage_error ... ok

**C45** - `sentinel update` reaplica a escolha gravada sem flags (AGE-10, Instalação AC 5)
Proof: run unit | test update_reapplies_the_recorded_choice ... ok

**C46** - O resumo lista por agente o que entrou, onde e o que o `uninstall` remove, e omite os outros (AGE-10, Instalação AC 6)
Proof: run unit | test summary_lists_each_integrated_agent_and_omits_the_others ... ok

**C47** - `uninstall` remove só o que o Sentinel acrescentou (AGE-10, Instalação AC 7)
Proof: run unit | test uninstall_removes_only_what_the_sentinel_added ... ok

**C48** - `install` mantém as entradas de terceiros do `hooks.json` com o mesmo conteúdo e a mesma ordem (AGE-11, Instalação AC 8)
Proof: run unit | test cursor_install_keeps_third_party_hooks_in_order ... ok

**C49** - `install` mantém os plugins de terceiros do opencode como estão (AGE-11, Instalação AC 9)
Proof: run unit | test opencode_install_keeps_third_party_plugins ... ok

**C50** - `uninstall` deixa as entradas de terceiros com o mesmo conteúdo e a mesma ordem (AGE-11, Instalação AC 10)
Proof: run unit | test uninstall_keeps_third_party_entries_in_order ... ok

**C51** - `install` repetido não duplica entrada nem plugin (AGE-10, Instalação AC 11)
Proof: run unit | test install_twice_is_idempotent_for_every_agent ... ok

**C52** - Arquivo de agente inválido não é escrito e os outros agentes são integrados (AGENF-04, Instalação AC 12)
Proof: run unit | test invalid_agent_config_is_not_written_and_others_proceed ... ok

**C53** - Agente não detectado e não pedido não tem arquivo criado nem alterado (AGE-10, Instalação AC 13)
Proof: run unit | test undetected_agent_is_not_touched ... ok

**C54** - Os testes de `tests/install.rs` e `tests/update_cli.rs` de `f5a276e` passam sem alteração, salvo os cinco casos da lista fechada da T2 que igualam `ebe9101` (AGE-17, Instalação AC 14)
Proof: sh dev/frozen-suite.sh

**C55** - `session.execution.started` lista uma sessão `Rodando` do agente `opencode` (AGE-01, AGE-05, opencode AC 1)
Proof: run unit | test opencode_execution_started_lists_a_running_opencode_session ... ok

**C56** - `session.execution.succeeded` leva a sessão a `Terminou` (AGE-05, opencode AC 2)
Proof: run unit | test opencode_execution_succeeded_marks_terminou ... ok

**C57** - `form.created` leva a sessão a `Esperando você` (AGE-07, opencode AC 3)
Proof: run unit | test opencode_form_created_marks_esperando ... ok

**C58** - `permission.asked` cria um pedido decidível, com `can_always` verdadeiro (AGE-06, opencode AC 4)
Proof: run unit | test opencode_permission_asked_creates_a_decidable_pending ... ok

**C59** - Aprovar uma vez envia `once` ao servidor e a sessão volta a `Rodando` (AGE-06, opencode AC 5)
Proof: run unit | test approve_once_sends_once_and_session_runs_again ... ok

**C60** - Sempre permitir envia `always` (AGE-06, opencode AC 6)
Proof: run unit | test always_sends_always ... ok

**C61** - Negar envia `reject` (AGE-06, opencode AC 7)
Proof: run unit | test deny_sends_reject ... ok

**C62** - A resposta dada no terminal fecha o pedido pendente (AGE-06, opencode AC 8)
Proof: run unit | test permission_replied_elsewhere_closes_the_pending ... ok

**C63** - Ao reconectar o plugin relista as pendentes e envia só as que faltam (AGE-06, opencode AC 9)
Proof: run unit | test plugin_relists_pending_permissions_on_reconnect_without_duplicates ... ok

**C64** - Sem daemon o plugin descarta o evento sem erro (AGE-14, opencode AC 10)
Proof: run unit | test plugin_drops_the_event_silently_without_daemon ... ok

**C65** - `opencode` e `opencode2` dão o agente e o rótulo `opencode` (AGE-05, opencode AC 11)
Proof: run unit | test agents::opencode::tests::opencode_and_opencode2_are_one_agent_labeled_opencode ... ok

**C66** - `Abrir` no opencode abre o worktree do diretório da sessão, sem ambiente nem pid (AGE-09, opencode AC 12)
Proof: run unit | test focus::tests::opencode_opens_the_worktree_of_the_directory_never_by_env_or_pid ... ok

**C67** - O texto do opencode com `NO_REPLY` e quebras cruas vira um resumo limpo (AGE-12, opencode AC 13)
Proof: run unit | test agents::opencode::tests::opencode_text_with_no_reply_and_raw_newlines_is_a_clean_snippet ... ok

**C68** - O Sentinel não lê a credencial do opencode, e ela não chega a log, evento, `status` nem cartão (AGENF-01, opencode AC 14)
Proof: run unit | test opencode_credential_is_never_read_nor_logged ... ok

**C69** - `install` grava o plugin do opencode e `uninstall` o remove (AGE-10, opencode AC 15)
Proof: run unit | test opencode_install_writes_the_plugin_and_uninstall_removes_it ... ok

**C70** - Os payloads reais da v2.6.5 do opencode traduzem para os eventos esperados (AGENF-05, opencode AC 16)
Proof: run unit | test agents::opencode::tests::opencode_contract_v2_6_5_payloads_translate ... ok

**C71** - Evento do opencode de formato novo avisa o agente e as outras sessões seguem (AGE-13, opencode AC 17)
Proof: run unit | test unrecognized_opencode_event_is_flagged_and_other_sessions_keep_working ... ok

**C72** - Pedido do opencode sem decisão fecha no `timeout_secs` e a sessão vai a `Esperando você` (AGE-06, AGE-14, opencode AC 18)
Proof: run unit | test pending_without_decision_closes_at_the_timeout ... ok

**C73** - A conexão do plugin que cai com o pedido aberto fecha o pedido (AGE-06, AGE-14, opencode AC 18)
Proof: run unit | test plugin_connection_lost_closes_the_pending ... ok

**C74** - `beforeSubmitPrompt` do Cursor lista uma sessão `Rodando` com o rótulo `Cursor` (AGE-08, Cursor AC 1)
Proof: run unit | test cursor_before_submit_prompt_marks_rodando_with_the_cursor_label ... ok

**C75** - `stop` do Cursor leva a `Terminou` com `completed`, `aborted` e `error` (AGE-08, Cursor AC 2)
Proof: run unit | test cursor_stop_is_terminou_for_every_status ... ok

**C76** - A sessão do Cursor nunca fica em `Esperando você` nem em `Pede permissão` (AGE-04, Cursor AC 3)
Proof: run unit | test cursor_session_never_waits_or_asks ... ok

**C77** - O cartão do Cursor traz `Só observação neste agente` e o motivo na dica (AGE-03, Cursor AC 4)
Proof: run unit | test cursor_card_says_observe_only_with_the_reason ... ok

**C78** - `Abrir` no Cursor roda `agent --resume <id>` no diretório da sessão (AGE-08, AGE-09, Cursor AC 5)
Proof: run unit | test focus::tests::cursor_resume_is_agent_dash_dash_resume_in_the_session_cwd ... ok

**C79** - O hook do Cursor sai 0 com stdout vazio (AGE-14, AGE-04, Cursor AC 6)
Proof: run unit | test cursor_hook_exits_zero_with_empty_stdout ... ok

**C80** - Payload do Cursor de formato novo: o hook sai 0 sem saída e o agente é sinalizado (AGE-13, Cursor AC 7)
Proof: run unit | test unrecognized_cursor_payload_exits_zero_and_flags_the_agent ... ok

**C81** - O hook do Claude não cria sessão `claude` com o payload do Cursor (AGE-19, Cursor AC 8)
Proof: run unit | test claude_hook_ignores_the_cursor_payload ... ok

**C82** - O `install` assina só `beforeSubmitPrompt` e `stop` no Cursor (AGE-10, AGE-04, Cursor AC 9)
Proof: run unit | test cursor_install_subscribes_only_the_two_non_blocking_events ... ok

**C83** - Os payloads reais do Cursor de cada versão testada traduzem para os eventos esperados (AGENF-05, Cursor AC 10)
Proof: run unit | test agents::cursor::tests::cursor_contract_payloads_translate_per_version ... ok

**C84** - `measurements.md` mostra Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB com dez sessões de três agentes (AGENF-03, Memória AC 1)
Proof: walk - `measurements.md` traz a mediana e o mín–máx de 5 rodadas e a comparação com 25 MB e 80 MB

**C85** - `Abrir` numa sessão do opencode sem worktree mostra o diretório e `opencode -s <id>` e não abre terminal (AGE-09, opencode AC 12)
Proof: run unit | test focus::tests::opencode_outside_orca_shows_directory_and_command_without_a_terminal ... ok

**C86** - Execução do opencode interrompida ou com falha leva a sessão a `Terminou` (AGE-05, opencode AC 2)
Proof: run unit | test opencode_interrupted_or_failed_execution_marks_terminou ... ok

**C87** - O mesmo evento de estado do opencode, repetido com o mesmo id, notifica uma vez só (AGE-06, opencode, casos de borda)
Proof: run unit | test duplicate_state_event_id_notifies_once ... ok

**C88** - Com `{decision: null}` o plugin não chama `ctx.permission.reply` (AGE-06, AGE-14, casos de borda)
Proof: run unit | test plugin_does_not_reply_when_the_decision_is_null ... ok

**C89** - Depois de uma resposta recusada pelo opencode, o widget não mostra botões no pedido (AGE-06, opencode AC 19)
Proof: run unit | test model::tests::refused_reply_has_no_buttons_after_the_stream_events ... ok

**C90** - `POST /v1/event` do Cursor com `PermissionRequest` ou `Notification` não cria sessão em `Esperando você` nem move uma sessão conhecida para lá; esses eventos de agente observe-only são ignorados (AGE-04, Cursor AC 3, ressalva 1 do QA)
Proof: run unit | test cursor_unknown_permission_and_notification_events_create_no_session ... ok

**C91** - `sentinel status` diz que um pedido sem decisão só se responde no terminal, mostrando o `observe_reason` quando houver (ressalva 2 do QA)
Proof: run unit | test status_marks_pending_that_cannot_be_decided_as_terminal_only ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** 2026-12-24, Verifier round 1, `HEAD` 01b74a1, returned
**Dispatched (round 2):** 2026-12-25, Verifier round 2 (independent), `HEAD` 5652524, returned PASS
**Open item:** flaky por carga, não bloqueante; abrir um item para isolar antes que apareça como falha aleatória na CI. Seis testes de `src/hook.rs` (`hook::tests`, os que passam por `forward_with_proc`: `the_body_carries_the_claude_pid_and_starttime_from_the_chain`, `a_chain_without_claude_sends_no_pid`, `the_chain_environment_gives_an_orca_origin`, `the_origin_leaves_out_a_variable_that_is_not_set`, `a_chain_without_orca_markers_sends_no_origin`, `an_unreadable_environment_is_skipped`) falham em `expect("forward")` quando falta CPU. Medido em 2026-12-25: sem limite, 0 de 20 rodadas; `--cpus 1` com 8 laços ocupados, 0 de 20; `--cpus 0.2` ou `0.05` com os laços, 20 de 20. A causa provável é o `post_event` estourar os 80 ms de `EVENT_TIMEOUT` (ou os 200 ms de `HEALTH_TIMEOUT`); o teste pode esperar mais sem mudar o prazo do hook em produção.
**Walked:** 2026-12-24, contêiner `sentinel-perf:noble`, HOME vazio, Xvfb (nada na tela do dono). Núcleo: `POST /v1/event` com `agent: "opencode"` e sem `agent` lista os dois, cada cartão com o rótulo; o cartão do Cursor mostra `Só observação neste agente`. Cursor: os payloads reais pelo `sentinel hook --agent cursor` levam o cartão de `Rodando` a `Terminou`, sem botão de aprovar ou negar; a dica do rótulo não foi aberta na tela. Instalação: `install` duas vezes e `uninstall` com `hooks.json` do Orca e do rtk devolvem o conteúdo e a ordem de antes; `--skip-agent claude` sai 2. opencode: o ciclo com o servidor falso fica nos testes (C58, C59). Spike e memória: `spike.md` e `measurements.md` abertos e conferidos.

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6

Phase 1:  T1
Phase 2:  T1 → T2 → T3 → T4 → T5 → T6 → T7 → T8 → T9
Phase 3:  T9 → T10 → T11 → T12 → T13 → T14 → T15 → T16 → T17
Phase 4:  T17 → T18 → T19 → T20 → T21 → T22 → T23 → T24
Phase 5:  T24 → T25 → T26 → T27 → T28 → T29
Phase 6:  T29 → T30 → T31
```

Execução estritamente sequencial. Com 31 tasks o Execute oferece workers por lote de ~7 tasks (fases inteiras): P1+P2 = 9, P3 = 8, P4 = 7, P5+P6 = 7; nunca divide uma fase.
