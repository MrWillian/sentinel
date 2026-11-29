# Notificador de agentes (MVP) verification

**Verdict**: FAIL
**Proofs**: `proofs.md` at bb852c8
**Verifier**: independent sub-agent (author != verifier)

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `tests/hook_cli.rs` `hook_forwards_permission_request_fields` | yes |
| C2 | `src/render.rs` `render::tests::permission_has_session_tool_subject_and_three_buttons` | yes |
| C3 | `src/render.rs` `render::tests::permission_truncates_subject_to_199_chars_plus_ellipsis` | yes |
| C4 | `tests/hook_cli.rs` `hook_prints_allow_after_approve_click` | yes |
| C5 | `tests/hook_cli.rs` `hook_prints_deny_with_reason_after_deny_click` | no - asserts only the hook stdout; the daemon's `reason` is never checked and `translate::permission_output` falls back to the same message when `reason` is missing, so a daemon that drops it still passes |
| C6 | `tests/hook_cli.rs` `timeout_yields_no_decision_and_closes_notification` | yes |
| C7 | `tests/hook_cli.rs` `hook_exits_zero_silently_when_daemon_down_or_broken` | yes |
| C8 | `tests/permission_flow.rs` `notify_failure_returns_null_immediately` | yes |
| C9 | `tests/permission_flow.rs` `closing_notification_returns_null` | yes |
| C10 | `tests/permission_flow.rs` `no_allow_without_click_on_any_failure_path` | yes |
| C11 | `tests/permission_flow.rs` `notification_shown_within_500ms` | yes |
| C12 | `tests/hook_cli.rs` `hook_event_returns_within_100ms` | yes |
| C13 | `src/config.rs` `config::tests::defaults_are_port_7777_timeout_120_ttl_60` | yes |
| C14 | `tests/event_flow.rs` `event_responds_202_before_notifying` | yes |
| C15 | `src/render.rs` `render::tests::stop_uses_last_200_chars_and_two_buttons` | yes |
| C16 | `src/render.rs` `render::tests::stop_without_text_uses_turno_encerrado` | yes |
| C17 | `src/render.rs` `render::tests::waiting_notification_types_show_message_and_two_buttons` | yes |
| C18 | `src/render.rs` `render::tests::other_notification_types_produce_nothing` | yes |
| C19 | `tests/event_flow.rs` `second_status_event_replaces_session_notification` | yes |
| C20 | `tests/event_flow.rs` `dismiss_closes_status_notification` | yes |
| C21 | `tests/hook_cli.rs` `hook_event_exits_zero_silently_when_daemon_down` | yes |
| C22 | `tests/install.rs` `install_writes_timestamped_backup` | yes |
| C23 | `tests/install.rs` `install_adds_three_hooks_and_preserves_existing` | yes |
| C24 | `src/installer/settings.rs` `installer::settings::tests::permission_hook_timeout_is_timeout_plus_10` | yes |
| C25 | `tests/install.rs` `install_twice_keeps_one_entry_per_event` | yes |
| C26 | `tests/install.rs` `install_creates_32_byte_token_with_mode_600` | yes |
| C27 | `tests/install.rs` `install_rejects_invalid_json_without_writing` | yes |
| C28 | `tests/install.rs` `install_creates_settings_when_missing` | yes |
| C29 | `tests/install.rs` `uninstall_removes_only_sentinel_hooks` | yes |
| C30 | `tests/install.rs` `uninstall_restores_pre_install_json_except_allow_rules` | yes |
| C31 | `tests/install.rs` `install_warns_on_old_or_unknown_claude_version` | yes |
| C32 | `dev/cargo build --release && ! ldd target/release/sentinel \| grep -vE ...` | yes |
| C33 | `tests/server_api.rs` `bind_uses_loopback_and_configured_port` | yes |
| C34 | `tests/server_api.rs` `requests_without_valid_token_get_401_and_no_side_effects` | yes |
| C35 | `tests/daemon_bin.rs` `daemon_exits_nonzero_naming_busy_port` | yes |
| C36 | `src/daemon/state.rs` `daemon::state::tests::sessions_track_id_cwd_project_last_event_pending` | yes |
| C37 | `tests/permission_flow.rs` `concurrent_requests_get_separate_notifications_and_own_decisions` | yes |
| C38 | `tests/permission_flow.rs` `notification_closed_on_every_resolution_path` | yes |
| C39 | `tests/permission_flow.rs` `hook_disconnect_removes_pending_and_closes_notification` | yes |
| C40 | `src/daemon/state.rs` `daemon::state::tests::second_resolution_is_ignored` | yes |
| C41 | `tests/daemon_bin.rs` `daemon_opens_only_loopback_sockets` | yes |
| C42 | `tests/daemon_bin.rs` `idle_daemon_rss_at_most_30_mb` | yes |
| C43 | `tests/server_api.rs` `health_returns_200_with_token` | yes |
| C45 | `tests/hook_cli.rs` `hook_prints_allow_with_user_settings_rules_after_always_click` | yes |
| C46 | `tests/permission_flow.rs` `always_click_returns_allow_with_remember_rule` | yes |
| C47 | `src/render.rs` `render::tests::permission_without_suggestions_has_only_two_buttons` | yes |
| C48 | `tests/permission_flow.rs` `log_line_has_required_fields_per_resolution` | no - the check says "cada evento/resolução", but the test only covers permission resolutions; no `Stop`/`Notification` event line is asserted (that is in `event_appends_log_line`, which the proof does not select) |
| C49 | `src/eventlog.rs` `eventlog::tests::write_tool_logs_path_never_content` | yes |
| C50 | `tests/permission_flow.rs` `log_write_failure_does_not_affect_decisions` | yes |
| C52 | `tests/install.rs` `install_writes_and_enables_user_unit` | yes |
| C53 | `tests/daemon_bin.rs` `sigterm_answers_pending_with_null_and_exits` | yes |
| C54 | `tests/install.rs` `uninstall_disables_and_removes_unit` | yes |
| C55 | `tests/hook_cli.rs` `hook_invalid_stdin_exits_zero_silently` | yes |
| C56 | `tests/hook_cli.rs` `hook_missing_token_exits_zero_silently` | yes |
| C57 | `tests/hook_cli.rs` `daemon_restart_releases_waiting_hook_without_decision` | yes |
| C58 | `src/render.rs` `render::tests::subject_is_escaped_plain_text` | yes |
| C59 | `src/daemon/state.rs` `daemon::state::tests::duplicate_folder_names_get_session_id_suffix` | yes |
| C60 | `tests/status_cli.rs` `status_lists_sessions_and_pending_requests` | yes |
| C61 | `tests/status_cli.rs` `status_prints_daemon_parado_and_exits_1` | yes |
| C62 | walk | pending - walk not yet performed |
| C63 | `src/focus.rs` `focus::tests::fallback_copies_dir_or_shows_session_path` | yes |
| C64 | walk | fail. Banner do `rm -rf build/` mostrou só Aprovar e Negar. `permission_suggestions`: `addDirectories` de `.../build` (destination `session`) e `setMode` `acceptEdits`; sem `addRules`/`allow`, então Sempre permitir fica de fora (`render.rs` só o põe quando há regra de allow). Negar não chegou: activate da acessibilidade em 02:18:42Z foi `source: disconnect` (processo encerrado, 9,5 s). Ponteiro da acessibilidade em 23:30:46 e 23:32:09 devolveu true e não gerou decisão; o disconnect de 02:32:13Z (5,0 s) é o processo encerrado. Às 02:30:59Z o log tem `allow`/`notification` (15,2 s), que não é um Negar. |
| C65 | `src/render.rs` `render::tests::permission_without_add_rules_suggestion_has_only_two_buttons` | added in the fix pass (7181d3e); red on the pre-fix code; not judged by the Verifier (round 2 is script-only) |
| C66 | `tests/install.rs` `install_rejects_non_object_hooks_without_writing` | added in the fix pass (6759338); red on the pre-fix code; not judged by the Verifier |
| C67 | `tests/permission_flow.rs` `slow_notify_still_times_out_from_request_arrival` | added in the fix pass (2f3371a); 4.0 s on the pre-fix code; not judged by the Verifier |
| C68 | `tests/permission_flow.rs` `shutdown_does_not_wait_for_slow_notify` | added in the fix pass (2f3371a); 3.0 s on the pre-fix code; not judged by the Verifier |
| C69 | `src/daemon/state.rs` `daemon::state::tests::click_before_notif_id_is_linked_still_resolves` | added in the round-2 fix; not judged by the Verifier |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| A slow or hung D-Bus `Notify` holds a permission request past `timeout_secs` and blocks SIGTERM shutdown (RF-16, P2 Serviço AC 2). No `allow` is produced, so RNF-01 holds, but the null answer is late | `src/daemon/permission.rs` `handle` awaits `notifier.show(...)` before `wait()` and nothing races it; the timeout timer only starts inside `wait()`. Throwaway probe at HEAD: `FakeNotifier::set_delay(4 s)` with `timeout_secs = 1` returned `{"decision":null}` after 5.0 s, not ~1 s. The same delay with `timeout_secs = 30` made `Daemon::stop()` take 3.8 s, because graceful shutdown waits for the stuck handler. A `Notify` that never returns is only ended when the hook's own `timeout_read` (`timeout_secs + 5` = 125 s) disconnects. Until then the daemon keeps it pending and cannot exit | start the timeout at request arrival and `select!` the `show` future against timeout and shutdown, answering null. Add a check with a delayed `FakeNotifier` asserting null at `timeout_secs` and a prompt shutdown | 2f3371a - C67, C68 |
| install + uninstall loses a user's empty handler group in a Sentinel event (RNF-08, P1 Instalação AC 9) | throwaway probe at HEAD: original `{"hooks":{"Stop":[{"matcher":"","hooks":[]}]}}` became `{}` after install + uninstall. In `src/installer/settings.rs` `remove_hooks`, once a list is `touched`, `list.retain` drops every group with an empty `hooks`, including groups that were already empty before install | drop only the groups that became empty because a Sentinel handler was removed. Add this shape to C30's cases | c6f83c1 - C30 |
| `"hooks": null` (valid JSON) makes `sentinel install` panic instead of failing cleanly. The token, the install record and a backup are already written by then | throwaway probe at HEAD: `installer::install` on `{"model":"opus","hooks":null}` panicked at `src/installer/settings.rs:50` (`expect("hooks object")`). `read_settings` only checks that the root is an object | reject a non-object `hooks` (or a non-array event value) in `read_settings` with a message and no writes, or treat `null` as absent. Add a test | 6759338 - C66 |
| C48 does not prove its "evento" half | `log_line_has_required_fields_per_resolution` posts only to `/v1/permission`; event lines are asserted only in `tests/event_flow.rs` `event_appends_log_line`, which C48's proof does not select | add `Stop`/`Notification` events to C48's test, or point the check at both tests | a14a01b - C48 |
| C5 does not check the daemon's `reason` | `hook_prints_deny_with_reason_after_deny_click` checks only the hook stdout. `translate::permission_output` uses `DENY_MESSAGE` when `reason` is absent, so dropping `reason` in `daemon/permission.rs` `response` would pass | also assert the daemon response (or the `/v1/permission` body) is `{"decision":"deny","reason":"Negado pelo usuário na notificação"}` in C5's test | 873774d - C5 |
| "Sempre permitir" is shown, and a click returns a plain `allow`, when the suggestions hold no `addRules`/`allow` rule. The button saves nothing and no check covers this (P2 Sempre permitir AC 2/3) | throwaway probe at HEAD: `permission_suggestions` holding only `{"type":"setMode",...}` showed `["Aprovar","Negar","Sempre permitir"]`, and clicking `always` returned `{"decision":"allow"}` with no `remember`. `render::permission` only tests `!permission_suggestions.is_empty()`, while `remember_rule`/`user_settings_rules` filter on `addRules`+`allow` | show the third button only when an `addRules`/`allow` suggestion exists, and test the setMode-only case | 7181d3e - C65 |
| Round 2 (check_proofs on a clean tree): a click that arrives between `show` returning and `set_notif_id` is dropped, so the request times out with `null` (the gap the Verifier named but did not raise). Fix 1 widened the window | `always_click_returns_allow_with_remember_rule` failed once at 81b56e5: `{"decision": null}` after 30 s | `permission::on_event` keeps clicks on unknown notification ids (newest 32) and `State::set_notif_id` applies one that matches; test C69 | 1ca07b6 - C69 |

Own examples that held at HEAD: truncating multi-byte text (250 emoji gives 199 + "…"; 200 `é` shown whole; 201 chars mixing `ã`/`ç`; empty command; `Stop` tail of 201 CJK chars gives the last 200). The install/uninstall round trip held with existing `Stop` and `PermissionRequest` handlers and with a group that has no `hooks` key.
