# multiagente verification

**Verdict**: PASS
**Proofs**: `proofs.md` at 5652524
**Verifier**: independent sub-agent (author != verifier)

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | walk; `spike.md` seção 1: campos do payload, `session_id` presente | sim |
| C2 | walk; `spike.md` seção 2: Basic, origem da credencial, caminho A, sem valor | sim |
| C3 | walk; `spike.md` seção 3: cinco `comm` e `exe` | sim |
| C4 | walk; `spike.md` seção 4 | sim |
| C5 | comando `grep -cE` sobre `spike.md` (só a linha 124) | sim |
| C6 | walk; `git log`: spike `d4ddc2f` (20/12) antes da T2 `7936e3d` (21/12) | sim |
| C7 | walk; `spike.md` "Como foi medido": `--network none`, host só leitura | sim |
| C8 | comando `grep -rEiq` sobre `spike.md` e `spike/` | sim |
| C9 | `dev/frozen-suite.sh` | sim |
| C10 | `tests/frozen_suite_sh.rs` `frozen_suite_accepts_an_added_struct_field_and_new_tests` | sim |
| C11 | `tests/frozen_suite_sh.rs` `frozen_suite_rejects_a_loosened_assert` | sim |
| C12 | `tests/frozen_suite_sh.rs` `frozen_suite_rejects_a_removed_test` | sim |
| C13 | `tests/frozen_suite_sh.rs` `frozen_suite_rejects_an_edited_test_in_tests_dir` | sim |
| C14 | `tests/agent_core.rs` `old_bodies_without_agent_list_the_session_as_claude` | sim |
| C15 | `tests/agent_core.rs` `agent_field_is_listed_in_sessions` | sim |
| C16 | `tests/agent_core.rs` `unknown_agent_is_a_400_and_creates_no_session` | sim |
| C17 | `tests/agent_core.rs` `unknown_agent_name_is_recorded_as_desconhecido_never_the_body_text` | sim |
| C18 | `tests/agent_core.rs` `agent_pid_is_preferred_over_claude_pid` | sim |
| C19 | `src/procinfo.rs` `session_of_a_dead_or_reused_pid_expires_for_every_agent` | sim - confere pid morto/reaproveitado e `State::expire` no `ttl` para cada agente |
| C20 | `tests/agent_core.rs` `observe_only_session_lists_flag_and_reason` | sim |
| C21 | `tests/agent_core.rs` `observe_only_permission_request_creates_no_pending` | sim |
| C22 | `widget/src/model.rs` `label_shows_with_two_agents` | sim |
| C23 | `widget/src/model.rs` `label_hidden_with_one_agent` | sim |
| C24 | `src/render.rs` `notification_names_the_agent_with_two_agents`; `tests/agent_core.rs` `the_daemon_names_the_agent_only_with_two_agents_in_use` | sim |
| C25 | `widget/src/model.rs` `observe_only_card_has_the_line_and_no_buttons` | sim |
| C26 | `widget/src/model.rs` `observe_reason_is_the_label_tooltip` | sim |
| C27 | `widget/src/model.rs` `observe_only_counts_in_running_and_done_never_amber` | sim |
| C28 | `widget/src/model.rs` `card_returns_to_buttons_when_the_agent_can_decide` | sim |
| C29 | `src/focus.rs` `resume_uses_the_command_of_the_agent` | sim |
| C30 | `src/render.rs` `snippet_is_clean_for_every_agent` | sim |
| C31 | `tests/agent_core.rs` `unrecognized_event_is_listed_in_integrations` | sim |
| C32 | `src/status.rs` `status_prints_the_integration_line`; `tests/agent_core.rs` `status_command_prints_the_integration_line_of_the_daemon` | sim |
| C33 | `widget/src/model.rs` `integration_notice_has_one_line_per_agent` | sim |
| C34 | `tests/agent_core.rs` `unrecognized_event_keeps_the_last_known_state` | sim |
| C35 | `tests/agent_hook.rs` `hook_exits_zero_and_silent_without_daemon_for_every_agent` | sim (Claude e Cursor; opencode não tem hook) |
| C36 | `tests/agent_opencode.rs` `opencode_credential_is_never_read_nor_logged` | sim - agora lê tambem `opencode_plugin.js` e a saída de `status` |
| C37 | `tests/agent_core.rs` `agent_routes_require_the_token` | sim - inclui `/v1/agents/opencode/event` sem token e com token errado |
| C38 | `src/procinfo.rs` `another_program_is_not_taken_for_the_cursor_agent` | sim (lado negativo; positivo em `session_of_a_dead_or_reused_pid_expires_for_every_agent` e `cursor_hook_sends_the_orca_origin`) |
| C39 | `tests/agent_core.rs` `warning_clears_after_a_recognized_event_of_the_same_agent` | sim |
| C40 | `tests/agent_core.rs` `warning_stays_until_restart_without_a_recognized_event` | sim |
| C41 | `tests/agent_install.rs` `install_without_flags_integrates_detected_agents_and_never_reads_stdin` | sim |
| C42 | `tests/agent_install.rs` `agent_flag_integrates_an_undetected_agent_and_records_it` | sim |
| C43 | `tests/agent_install.rs` `skip_agent_removes_ours_and_records_the_skip` | sim |
| C44 | `tests/agent_install.rs` `skip_agent_claude_is_a_usage_error` | sim |
| C45 | `tests/agent_install.rs` `update_reapplies_the_recorded_choice` | sim |
| C46 | `tests/agent_install.rs` `summary_lists_each_integrated_agent_and_omits_the_others` | sim - confere a linha inteira de cada agente, com caminho |
| C47 | `tests/agent_install.rs` `uninstall_removes_only_what_the_sentinel_added` | sim |
| C48 | `tests/agent_install.rs` `cursor_install_keeps_third_party_hooks_in_order` | sim |
| C49 | `tests/agent_install.rs` `opencode_install_keeps_third_party_plugins` | sim |
| C50 | `tests/agent_install.rs` `uninstall_keeps_third_party_entries_in_order` | sim |
| C51 | `tests/agent_install.rs` `install_twice_is_idempotent_for_every_agent` | sim |
| C52 | `tests/agent_install.rs` `invalid_agent_config_is_not_written_and_others_proceed` | sim |
| C53 | `tests/agent_install.rs` `undetected_agent_is_not_touched` | sim |
| C54 | `dev/frozen-suite.sh` | sim (exceções extras cobertas pela AD-067) |
| C55 | `tests/agent_opencode.rs` `opencode_execution_started_lists_a_running_opencode_session` | sim |
| C56 | `tests/agent_opencode.rs` `opencode_execution_succeeded_marks_terminou` | sim |
| C57 | `tests/agent_opencode.rs` `opencode_form_created_marks_esperando` | sim |
| C58 | `tests/agent_opencode.rs` `opencode_permission_asked_creates_a_decidable_pending` | sim |
| C59 | `tests/agent_opencode.rs` `approve_once_sends_once_and_session_runs_again` | sim |
| C60 | `tests/agent_opencode.rs` `always_sends_always` | sim |
| C61 | `tests/agent_opencode.rs` `deny_sends_reject` | sim |
| C62 | `tests/agent_opencode.rs` `permission_replied_elsewhere_closes_the_pending` | sim |
| C63 | `tests/agent_opencode_plugin.rs` `plugin_relists_pending_permissions_on_reconnect_without_duplicates` | sim |
| C64 | `tests/agent_opencode_plugin.rs` `plugin_drops_the_event_silently_without_daemon` | sim |
| C65 | `src/agents/opencode.rs` `opencode_and_opencode2_are_one_agent_labeled_opencode` | sim |
| C66 | `src/focus.rs` `opencode_opens_the_worktree_of_the_directory_never_by_env_or_pid` | sim |
| C67 | `src/agents/opencode.rs` `opencode_text_with_no_reply_and_raw_newlines_is_a_clean_snippet` | sim |
| C68 | `tests/agent_opencode.rs` `opencode_credential_is_never_read_nor_logged` | sim - mesma prova de C36 |
| C69 | `tests/agent_install.rs` `opencode_install_writes_the_plugin_and_uninstall_removes_it` | sim |
| C70 | `src/agents/opencode.rs` `opencode_contract_v2_6_5_payloads_translate` | sim |
| C71 | `tests/agent_opencode.rs` `unrecognized_opencode_event_is_flagged_and_other_sessions_keep_working` | sim |
| C72 | `tests/agent_opencode.rs` `pending_without_decision_closes_at_the_timeout` | sim |
| C73 | `tests/agent_opencode.rs` `plugin_connection_lost_closes_the_pending` | sim |
| C74 | `tests/agent_cursor.rs` `cursor_before_submit_prompt_marks_rodando_with_the_cursor_label` | sim |
| C75 | `tests/agent_cursor.rs` `cursor_stop_is_terminou_for_every_status` | sim |
| C76 | `tests/agent_cursor.rs` `cursor_session_never_waits_or_asks` | sim - cobre também `/v1/permission` de sessão desconhecida |
| C77 | `tests/agent_cursor.rs` `cursor_card_says_observe_only_with_the_reason` | sim (campos do daemon; linha do cartão em C25/C26) |
| C78 | `src/focus.rs` `cursor_resume_is_agent_dash_dash_resume_in_the_session_cwd` | sim |
| C79 | `tests/agent_cursor.rs` `cursor_hook_exits_zero_with_empty_stdout` | sim |
| C80 | `tests/agent_cursor.rs` `unrecognized_cursor_payload_exits_zero_and_flags_the_agent` | sim |
| C81 | `tests/agent_cursor.rs` `claude_hook_ignores_the_cursor_payload` | sim |
| C82 | `tests/agent_install.rs` `cursor_install_subscribes_only_the_two_non_blocking_events` | sim |
| C83 | `src/agents/cursor.rs` `cursor_contract_payloads_translate_per_version` | sim |
| C84 | walk; `measurements.md`: 5 rodadas, 14 788 KiB e 63 032 KiB | sim |
| C85 | `src/focus.rs` `opencode_outside_orca_shows_directory_and_command_without_a_terminal` | sim |
| C86 | `tests/agent_opencode.rs` `opencode_interrupted_or_failed_execution_marks_terminou` | sim |
| C87 | `tests/agent_opencode.rs` `duplicate_state_event_id_notifies_once` | sim |
| C88 | `tests/agent_opencode_plugin.rs` `plugin_does_not_reply_when_the_decision_is_null` | sim |
| C89 | `widget/src/model.rs` `refused_reply_has_no_buttons_after_the_stream_events`; `tests/agent_opencode.rs` `a_refused_reply_is_logged_and_the_card_keeps_asking` | sim |
| C90 | `tests/agent_cursor.rs` `cursor_unknown_permission_and_notification_events_create_no_session` | sim |
| C91 | `src/status.rs` `status_marks_pending_that_cannot_be_decided_as_terminal_only` | sim |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| Grave: depois de uma resposta recusada pelo opencode, o widget volta a mostrar `Aprovar` e `Negar` num pedido que só se responde no terminal (o clique dá `409`). Nenhum check cobre a regra | `widget/src/model.rs:176` monta o pedido do evento `request` com `can_decide: !session.observe_only`, e `RequestEvent` não leva `can_decide`. Exemplo próprio: os eventos de `stream::diff` aplicados no `Model` dão `buttons=[]` após o evento `session` e `["Aprovar ⏎", "Negar Esc"]` após o `request`. Contraria `design.md:141` e `:236`. Remover `!pending.can_decide` de `model.rs:824` também não derruba teste | Levar `can_decide` até o evento (ou preservar o valor já recebido no `session`) e testar a sequência `session` + `request` no `Model` |4519f45, C89 |
| C37: a única rota de agente, `/v1/agents/{agent}/event`, não é testada sem token | Mutação: rota movida para depois do `.layer(auth)` em `server.rs`; a suíte não acusa | Incluir `/v1/agents/opencode/event` (sem token e token errado, `401`) no teste |4519f45, C37 |
| C24: nada prova que o daemon põe o nome do agente a partir de dois agentes | Mutação `agents_in_use() >= 2` para `>= 3` em `events.rs` e `permission.rs`: a suíte não acusa. O teste não afirma o caso de um agente só | Teste com daemon: um agente sem rótulo; dois agentes, título e corpo com o nome, num pedido e num `Terminou` |4519f45, C24 (`the_daemon_names_the_agent_only_with_two_agents_in_use`) |
| C32: `sentinel status` pode deixar de imprimir a linha de integração sem teste falhar | Mutação: `status.rs` devolve lista vazia de integrações; a suíte não acusa | Teste com daemon no ar, um evento não reconhecido e a saída de `sentinel status` |4519f45, C32 (`status_command_prints_the_integration_line_of_the_daemon`) |
| C46: o "onde" e o "o que o uninstall remove" de Cursor e opencode não são conferidos | Mutação: as duas linhas do resumo viram só `Cursor` e `opencode`; a suíte não acusa (`contains("uninstall")` é satisfeito pela linha do Claude) | Afirmar a linha inteira de cada agente, com o caminho |4519f45, C46 |
| C36 e C68: "o Sentinel não lê a credencial" não é sustentado | O teste não roda o plugin e o `include_str!` não inclui `opencode_plugin.js`, apesar do comentário "Nothing in the daemon or in the plugin". Mutação: plugin lendo `service.json`; a suíte não acusa. A saída de `sentinel status` também não é lida | Incluir `opencode_plugin.js` nas fontes conferidas, ou rodar o plugin com o segredo no `HOME` e conferir os corpos enviados |4519f45, C36, C68 |
| C19: o teste diz "expira a sessão" e só afirma que o processo não está vivo | `session_of_a_dead_or_reused_pid_expires_for_every_agent` não chama o daemon nem `expire`; `State::expire` decide só pelo prazo de inatividade (igual a `f5a276e`) | Teste no daemon: sessão de cada agente com pid morto sai da lista no `session_ttl` |4519f45, C19 |
| C76 (Cursor AC 3): um `PermissionRequest` do Cursor para sessão ainda desconhecida cria a sessão em `esperando` | Exemplo próprio em `HEAD`: `POST /v1/permission` com `agent: "cursor"` e id novo dá `{"decision":null}` e a sessão fica `"state":"esperando"`. O hook entregue não envia esse pedido, então só um envio direto chega lá (menor) | Não criar nem mudar o estado da sessão num pedido de agente que só observa sem sessão prévia (ou criá-la `rodando`), e testar com id novo |4519f45, C76 |
| Menor (Cursor AC 2): um `generation_id` já visto deixa de ser ignorado depois de 8 fins | Exemplo próprio: fins `g1` a `g9`, novo prompt, `stop` de `g1` de novo: 10ª notificação e o turno em curso vira `terminou`. `ENDED_TURNS = 8` em `state.rs`; a spec diz "já visto na sessão". O `stop` duplicado real vem logo em seguida, então o risco é baixo | Guardar todos os ids da sessão (ou um limite bem maior) ou registrar o limite na spec |4519f45, limite de 8 registrado na spec (Cursor AC 2), decisão do Tech Lead |

Nenhum achado novo: os nove achados da rodada anterior foram conferidos em `4519f45` (testes e código presentes em `5652524`) e estão fechados.

Esta é a rodada 2, veredito independente em `HEAD` `5652524`. Além de ler os testes selecionados de C1..C91, conferi `a30107a..5652524` e o merge `28c5fa3..5652524`, e rodei exemplos próprios descartáveis (arquivo temporário removido, nada commitado): `POST /v1/permission` de Cursor para sessão nova e para sessão conhecida em `terminou` não cria pendência nem sessão e não muda o estado; `POST /v1/event` de Cursor com `PermissionRequest`/`Notification` (`idle_prompt`) para sessão conhecida em `terminou` não a move nem a registra no `events.jsonl`; `sentinel status` contra um daemon falso mostrou `(só se responde no terminal: <observe_reason>)` e `(só se responde no terminal)` para `can_decide: false` sem reason, mantendo o pedido decidível inalterado; e os 11 testes de `tests/workspace.rs` passaram, confirmando que `workspace::ensure` continua disparando em evento normal e em pedido de permissão após o merge, além do `can_decide: false` do pedido recusado do opencode em `tests/agent_opencode.rs` e da saída de `status` no teste de C91.
