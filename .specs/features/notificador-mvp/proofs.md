# notificador-mvp proofs

**HEAD**: 81b56e5
**Tree**: clean
**Shell**: /bin/sh
**Result**: 63 pass, 7 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run unit / test hook_forwards_permission_request_fields ... ok` | pass |
| C2 | `run unit / test render::tests::permission_has_session_tool_subject_and_three_buttons ... ok` | pass |
| C3 | `run unit / test render::tests::permission_truncates_subject_to_199_chars_plus_ellipsis ... ok` | pass |
| C4 | `run unit / test hook_prints_allow_after_approve_click ... ok` | pass |
| C5 | `run unit / test hook_prints_deny_with_reason_after_deny_click ... ok` | pass |
| C6 | `run unit / test timeout_yields_no_decision_and_closes_notification ... ok` | pass |
| C7 | `run unit / test hook_exits_zero_silently_when_daemon_down_or_broken ... ok` | pass |
| C8 | `run unit / test notify_failure_returns_null_immediately ... ok` | pass |
| C9 | `run unit / test closing_notification_returns_null ... ok` | pass |
| C10 | `run unit / test no_allow_without_click_on_any_failure_path ... ok` | pass |
| C11 | `run unit / test notification_shown_within_500ms ... ok` | pass |
| C12 | `run unit / test hook_event_returns_within_100ms ... ok` | pass |
| C13 | `run unit / test config::tests::defaults_are_port_7777_timeout_120_ttl_60 ... ok` | pass |
| C14 | `run unit / test event_responds_202_before_notifying ... ok` | pass |
| C15 | `run unit / test render::tests::stop_uses_last_200_chars_and_two_buttons ... ok` | pass |
| C16 | `run unit / test render::tests::stop_without_text_uses_turno_encerrado ... ok` | pass |
| C17 | `run unit / test render::tests::waiting_notification_types_show_message_and_two_buttons ... ok` | pass |
| C18 | `run unit / test render::tests::other_notification_types_produce_nothing ... ok` | pass |
| C19 | `run unit / test second_status_event_replaces_session_notification ... ok` | pass |
| C20 | `run unit / test dismiss_closes_status_notification ... ok` | pass |
| C21 | `run unit / test hook_event_exits_zero_silently_when_daemon_down ... ok` | pass |
| C22 | `run unit / test install_writes_timestamped_backup ... ok` | pass |
| C23 | `run unit / test install_adds_three_hooks_and_preserves_existing ... ok` | pass |
| C24 | `run unit / test installer::settings::tests::permission_hook_timeout_is_timeout_plus_10 ... ok` | pass |
| C25 | `run unit / test install_twice_keeps_one_entry_per_event ... ok` | pass |
| C26 | `run unit / test install_creates_32_byte_token_with_mode_600 ... ok` | pass |
| C27 | `run unit / test install_rejects_invalid_json_without_writing ... ok` | pass |
| C28 | `run unit / test install_creates_settings_when_missing ... ok` | pass |
| C29 | `run unit / test uninstall_removes_only_sentinel_hooks ... ok` | pass |
| C30 | `run unit / test uninstall_restores_pre_install_json_except_allow_rules ... ok` | pass |
| C31 | `run unit / test install_warns_on_old_or_unknown_claude_version ... ok` | pass |
| C32 | `dev/cargo build --release && ! ldd target/release/sentinel / grep -vE 'linux-vdso/libc\.so/libm\.so/libgcc_s/l` | pass |
| C33 | `run unit / test bind_uses_loopback_and_configured_port ... ok` | **fail** |
| C34 | `run unit / test requests_without_valid_token_get_401_and_no_side_effects ... ok` | **fail** |
| C35 | `run unit / test daemon_exits_nonzero_naming_busy_port ... ok` | pass |
| C36 | `run unit / test daemon::state::tests::sessions_track_id_cwd_project_last_event_pending ... ok` | pass |
| C37 | `run unit / test concurrent_requests_get_separate_notifications_and_own_decisions ... ok` | pass |
| C38 | `run unit / test notification_closed_on_every_resolution_path ... ok` | pass |
| C39 | `run unit / test hook_disconnect_removes_pending_and_closes_notification ... ok` | pass |
| C40 | `run unit / test daemon::state::tests::second_resolution_is_ignored ... ok` | pass |
| C41 | `run unit / test daemon_opens_only_loopback_sockets ... ok` | pass |
| C42 | `run unit / test idle_daemon_rss_at_most_30_mb ... ok` | pass |
| C43 | `run unit / test health_returns_200_with_token ... ok` | **fail** |
| C45 | `run unit / test hook_prints_allow_with_user_settings_rules_after_always_click ... ok` | pass |
| C46 | `run unit / test always_click_returns_allow_with_remember_rule ... ok` | **fail** |
| C47 | `run unit / test render::tests::permission_without_suggestions_has_only_two_buttons ... ok` | pass |
| C48 | `run unit / test log_line_has_required_fields_per_resolution ... ok` | pass |
| C49 | `run unit / test eventlog::tests::write_tool_logs_path_never_content ... ok` | pass |
| C50 | `run unit / test log_write_failure_does_not_affect_decisions ... ok` | pass |
| C52 | `run unit / test install_writes_and_enables_user_unit ... ok` | pass |
| C53 | `run unit / test sigterm_answers_pending_with_null_and_exits ... ok` | pass |
| C54 | `run unit / test uninstall_disables_and_removes_unit ... ok` | pass |
| C55 | `run unit / test hook_invalid_stdin_exits_zero_silently ... ok` | pass |
| C56 | `run unit / test hook_missing_token_exits_zero_silently ... ok` | pass |
| C57 | `run unit / test daemon_restart_releases_waiting_hook_without_decision ... ok` | pass |
| C58 | `run unit / test render::tests::subject_is_escaped_plain_text ... ok` | pass |
| C59 | `run unit / test daemon::state::tests::duplicate_folder_names_get_session_id_suffix ... ok` | pass |
| C60 | `run unit / test status_lists_sessions_and_pending_requests ... ok` | **fail** |
| C61 | `run unit / test status_prints_daemon_parado_and_exits_1 ... ok` | **fail** |
| C62 | `walk - numa sessão GNOME Xorg, clicar "Abrir sessão" numa notificação de Stop traz o terminal da sessão para f` | pass (Walked) |
| C63 | `run unit / test focus::tests::fallback_copies_dir_or_shows_session_path ... ok` | pass |
| C64 | `walk - sentinel install, claude numa pasta descartável pede rm -rf build/, a notificação mostra Aprovar/Negar/` | pass (Walked) |
| C65 | `run unit / test render::tests::permission_without_add_rules_suggestion_has_only_two_buttons ... ok` | pass |
| C66 | `run unit / test install_rejects_non_object_hooks_without_writing ... ok` | pass |
| C67 | `run unit / test slow_notify_still_times_out_from_request_arrival ... ok` | pass |
| C68 | `run unit / test shutdown_does_not_wait_for_slow_notify ... ok` | pass |
| Run unit | `dev/cargo test --all-targets 2>&1` | **fail** - exit 101 |
| Build | `dev/cargo build --all-targets` | pass |
| Build | `dev/cargo clippy --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --check` | pass |

## Output

`Run unit` - exit 101

```
---- always_click_returns_allow_with_remember_rule stdout ----

thread 'always_click_returns_allow_with_remember_rule' (423) panicked at tests/permission_flow.rs:360:5:
assertion `left == right` failed
  left: Object {"decision": Null}
 right: Object {"decision": String("allow"), "remember": String("Bash(npm run test:*)")}
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    always_click_returns_allow_with_remember_rule

test result: FAILED. 11 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 30.01s

error: test failed, to rerun pass `--test permission_flow`
```

`dev/cargo build --release && ! ldd target/release/sentinel / grep -vE 'linux-vdso/libc\.so/libm\.so/libgcc_s/l` - exit 0

```
Finished `release` profile [optimized] target(s) in 0.08s
```
