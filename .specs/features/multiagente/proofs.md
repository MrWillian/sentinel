# multiagente proofs

**HEAD**: 5652524
**Tree**: clean
**Shell**: /bin/sh
**Result**: 94 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `walk - abrir spike.md: a seção do Cursor lista os campos e diz se session_id vem` | pass (Walked) |
| C2 | `walk - abrir spike.md: cabeçalho, origem da credencial e o caminho A ou B, sem valor` | pass (Walked) |
| C3 | `walk - abrir spike.md: tabela com os cinco comm e os cinco exe` | pass (Walked) |
| C4 | `walk - abrir spike.md: a observação sobre aprovação do Cursor` | pass (Walked) |
| C5 | `test "$(grep -cE '^Decisão: (seguir/voltar ao dono)$' .specs/features/multiagente/spike.md)" = 1` | pass |
| C6 | `walk - a T2 lista spike.md terminado em Decisão: seguir como primeiro item, e o commit da T2 vem depois do da ` | pass (Walked) |
| C7 | `walk - spike.md diz que usou só 127.0.0.1 e o contêiner, ou cita o OK do coordenador` | pass (Walked) |
| C8 | `! grep -rEiq '(password/api_?key/token/secret)"? *[:=] *"?[A-Za-z0-9+/_-]{12,}' .specs/features/multiagente/sp` | pass |
| C9 | `sh dev/frozen-suite.sh` | pass |
| C10 | `run unit / test frozen_suite_accepts_an_added_struct_field_and_new_tests ... ok` | pass |
| C11 | `run unit / test frozen_suite_rejects_a_loosened_assert ... ok` | pass |
| C12 | `run unit / test frozen_suite_rejects_a_removed_test ... ok` | pass |
| C13 | `run unit / test frozen_suite_rejects_an_edited_test_in_tests_dir ... ok` | pass |
| C14 | `run unit / test old_bodies_without_agent_list_the_session_as_claude ... ok` | pass |
| C15 | `run unit / test agent_field_is_listed_in_sessions ... ok` | pass |
| C16 | `run unit / test unknown_agent_is_a_400_and_creates_no_session ... ok` | pass |
| C17 | `run unit / test unknown_agent_name_is_recorded_as_desconhecido_never_the_body_text ... ok` | pass |
| C18 | `run unit / test agent_pid_is_preferred_over_claude_pid ... ok` | pass |
| C19 | `run unit / test procinfo::tests::session_of_a_dead_or_reused_pid_expires_for_every_agent ... ok` | pass |
| C20 | `run unit / test observe_only_session_lists_flag_and_reason ... ok` | pass |
| C21 | `run unit / test observe_only_permission_request_creates_no_pending ... ok` | pass |
| C22 | `run unit / test model::tests::label_shows_with_two_agents ... ok` | pass |
| C23 | `run unit / test model::tests::label_hidden_with_one_agent ... ok` | pass |
| C24 | `run unit / test render::tests::notification_names_the_agent_with_two_agents ... ok` | pass |
| C25 | `run unit / test model::tests::observe_only_card_has_the_line_and_no_buttons ... ok` | pass |
| C26 | `run unit / test model::tests::observe_reason_is_the_label_tooltip ... ok` | pass |
| C27 | `run unit / test model::tests::observe_only_counts_in_running_and_done_never_amber ... ok` | pass |
| C28 | `run unit / test model::tests::card_returns_to_buttons_when_the_agent_can_decide ... ok` | pass |
| C29 | `run unit / test focus::tests::resume_uses_the_command_of_the_agent ... ok` | pass |
| C30 | `run unit / test render::tests::snippet_is_clean_for_every_agent ... ok` | pass |
| C31 | `run unit / test unrecognized_event_is_listed_in_integrations ... ok` | pass |
| C32 | `run unit / test status::tests::status_prints_the_integration_line ... ok` | pass |
| C33 | `run unit / test model::tests::integration_notice_has_one_line_per_agent ... ok` | pass |
| C34 | `run unit / test unrecognized_event_keeps_the_last_known_state ... ok` | pass |
| C35 | `run unit / test hook_exits_zero_and_silent_without_daemon_for_every_agent ... ok` | pass |
| C36 | `run unit / test opencode_credential_is_never_read_nor_logged ... ok` | pass |
| C37 | `run unit / test agent_routes_require_the_token ... ok` | pass |
| C38 | `run unit / test procinfo::tests::another_program_is_not_taken_for_the_cursor_agent ... ok` | pass |
| C39 | `run unit / test warning_clears_after_a_recognized_event_of_the_same_agent ... ok` | pass |
| C40 | `run unit / test warning_stays_until_restart_without_a_recognized_event ... ok` | pass |
| C41 | `run unit / test install_without_flags_integrates_detected_agents_and_never_reads_stdin ... ok` | pass |
| C42 | `run unit / test agent_flag_integrates_an_undetected_agent_and_records_it ... ok` | pass |
| C43 | `run unit / test skip_agent_removes_ours_and_records_the_skip ... ok` | pass |
| C44 | `run unit / test skip_agent_claude_is_a_usage_error ... ok` | pass |
| C45 | `run unit / test update_reapplies_the_recorded_choice ... ok` | pass |
| C46 | `run unit / test summary_lists_each_integrated_agent_and_omits_the_others ... ok` | pass |
| C47 | `run unit / test uninstall_removes_only_what_the_sentinel_added ... ok` | pass |
| C48 | `run unit / test cursor_install_keeps_third_party_hooks_in_order ... ok` | pass |
| C49 | `run unit / test opencode_install_keeps_third_party_plugins ... ok` | pass |
| C50 | `run unit / test uninstall_keeps_third_party_entries_in_order ... ok` | pass |
| C51 | `run unit / test install_twice_is_idempotent_for_every_agent ... ok` | pass |
| C52 | `run unit / test invalid_agent_config_is_not_written_and_others_proceed ... ok` | pass |
| C53 | `run unit / test undetected_agent_is_not_touched ... ok` | pass |
| C54 | `sh dev/frozen-suite.sh` | pass |
| C55 | `run unit / test opencode_execution_started_lists_a_running_opencode_session ... ok` | pass |
| C56 | `run unit / test opencode_execution_succeeded_marks_terminou ... ok` | pass |
| C57 | `run unit / test opencode_form_created_marks_esperando ... ok` | pass |
| C58 | `run unit / test opencode_permission_asked_creates_a_decidable_pending ... ok` | pass |
| C59 | `run unit / test approve_once_sends_once_and_session_runs_again ... ok` | pass |
| C60 | `run unit / test always_sends_always ... ok` | pass |
| C61 | `run unit / test deny_sends_reject ... ok` | pass |
| C62 | `run unit / test permission_replied_elsewhere_closes_the_pending ... ok` | pass |
| C63 | `run unit / test plugin_relists_pending_permissions_on_reconnect_without_duplicates ... ok` | pass |
| C64 | `run unit / test plugin_drops_the_event_silently_without_daemon ... ok` | pass |
| C65 | `run unit / test agents::opencode::tests::opencode_and_opencode2_are_one_agent_labeled_opencode ... ok` | pass |
| C66 | `run unit / test focus::tests::opencode_opens_the_worktree_of_the_directory_never_by_env_or_pid ... ok` | pass |
| C67 | `run unit / test agents::opencode::tests::opencode_text_with_no_reply_and_raw_newlines_is_a_clean_snippet ... o` | pass |
| C68 | `run unit / test opencode_credential_is_never_read_nor_logged ... ok` | pass |
| C69 | `run unit / test opencode_install_writes_the_plugin_and_uninstall_removes_it ... ok` | pass |
| C70 | `run unit / test agents::opencode::tests::opencode_contract_v2_6_5_payloads_translate ... ok` | pass |
| C71 | `run unit / test unrecognized_opencode_event_is_flagged_and_other_sessions_keep_working ... ok` | pass |
| C72 | `run unit / test pending_without_decision_closes_at_the_timeout ... ok` | pass |
| C73 | `run unit / test plugin_connection_lost_closes_the_pending ... ok` | pass |
| C74 | `run unit / test cursor_before_submit_prompt_marks_rodando_with_the_cursor_label ... ok` | pass |
| C75 | `run unit / test cursor_stop_is_terminou_for_every_status ... ok` | pass |
| C76 | `run unit / test cursor_session_never_waits_or_asks ... ok` | pass |
| C77 | `run unit / test cursor_card_says_observe_only_with_the_reason ... ok` | pass |
| C78 | `run unit / test focus::tests::cursor_resume_is_agent_dash_dash_resume_in_the_session_cwd ... ok` | pass |
| C79 | `run unit / test cursor_hook_exits_zero_with_empty_stdout ... ok` | pass |
| C80 | `run unit / test unrecognized_cursor_payload_exits_zero_and_flags_the_agent ... ok` | pass |
| C81 | `run unit / test claude_hook_ignores_the_cursor_payload ... ok` | pass |
| C82 | `run unit / test cursor_install_subscribes_only_the_two_non_blocking_events ... ok` | pass |
| C83 | `run unit / test agents::cursor::tests::cursor_contract_payloads_translate_per_version ... ok` | pass |
| C84 | `walk - measurements.md traz a mediana e o mín–máx de 5 rodadas e a comparação com 25 MB e 80 MB` | pass (Walked) |
| C85 | `run unit / test focus::tests::opencode_outside_orca_shows_directory_and_command_without_a_terminal ... ok` | pass |
| C86 | `run unit / test opencode_interrupted_or_failed_execution_marks_terminou ... ok` | pass |
| C87 | `run unit / test duplicate_state_event_id_notifies_once ... ok` | pass |
| C88 | `run unit / test plugin_does_not_reply_when_the_decision_is_null ... ok` | pass |
| C89 | `run unit / test model::tests::refused_reply_has_no_buttons_after_the_stream_events ... ok` | pass |
| C90 | `run unit / test cursor_unknown_permission_and_notification_events_create_no_session ... ok` | pass |
| C91 | `run unit / test status_marks_pending_that_cannot_be_decided_as_terminal_only ... ok` | pass |
| Build | `dev/cargo build --workspace --all-targets` | pass |
| Build | `dev/cargo clippy --workspace --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --all --check` | pass |

## Output

`Run unit` - exit 0

```
test sse::tests::retries_every_two_seconds_when_down ... ok

test result: ok. 157 passed; 0 failed; 10 ignored; 0 measured; 0 filtered out; finished in 2.14s

     Running unittests src/main.rs (target/debug/deps/sentinel_widget-85677aa988487b66)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests examples/minimal.rs (target/debug/examples/minimal-ee6771d7080ad4bf)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`test "$(grep -cE '^Decisão: (seguir/voltar ao dono)$' .specs/features/multiagente/spike.md)" = 1` - exit 0

```
(no output)
```

`! grep -rEiq '(password/api_?key/token/secret)"? *[:=] *"?[A-Za-z0-9+/_-]{12,}' .specs/features/multiagente/sp` - exit 0

```
(no output)
```

`sh dev/frozen-suite.sh` - exit 0

```
frozen-suite: a suíte de f5a276e está intacta
```
