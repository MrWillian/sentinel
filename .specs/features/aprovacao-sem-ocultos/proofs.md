# aprovacao-sem-ocultos proofs

**HEAD**: 9d08ce5
**Tree**: clean
**Shell**: /bin/sh
**Result**: 26 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run unit / test render::tests::visible_escapes_line_and_paragraph_separators ... ok` | pass |
| C2 | `run unit / test render::tests::visible_escapes_format_chars ... ok` | pass |
| C3 | `run unit / test render::tests::visible_escapes_non_ascii_spaces ... ok` | pass |
| C4 | `run unit / test render::tests::visible_escapes_listed_invisible_chars ... ok` | pass |
| C5 | `run unit / test render::tests::permission_counts_new_escapes_in_cut ... ok` | pass |
| C6 | `run unit / test render::tests::rule_and_title_get_new_escapes ... ok` | pass |
| C7 | `run unit / test render::tests::visible_keeps_printable_ascii_and_space ... ok` | pass |
| C8 | `run unit / test render::tests::write_shows_content_excerpt_line ... ok` | pass |
| C9 | `run unit / test render::tests::edit_shows_new_string_excerpt_line ... ok` | pass |
| C10 | `run unit / test render::tests::empty_content_shows_vazio ... ok` | pass |
| C11 | `run unit / test render::tests::write_or_edit_without_text_shows_whole_input ... ok` | pass |
| C12 | `run unit / test render::tests::sandbox_off_shows_warning_line ... ok` | pass |
| C13 | `run unit / test render::tests::sandbox_off_drops_always_button ... ok` | pass |
| C14 | `run unit / test render::tests::sandbox_absent_null_or_false_keeps_buttons ... ok` | pass |
| C15 | `run unit / test render::tests::content_and_sandbox_lines_escape_markup ... ok` | pass |
| C16 | `run unit / test stale_click_does_not_approve_after_server_restart ... ok` | pass |
| C17 | `run unit / test owner_change_answers_shown_requests_null_and_logs_closed ... ok` | pass |
| C18 | `run unit / test owner_change_forgets_status_notification ... ok` | pass |
| C19 | `run unit / test daemon::state::tests::early_click_older_than_5s_is_dropped ... ok` | pass |
| C20 | `run unit / test daemon::state::tests::early_click_within_5s_still_resolves ... ok` | pass |
| C21 | `run unit / test render::tests::permission_cut_never_splits_new_escape ... ok` | pass |
| C22 | `run unit / test render::tests::edit_replace_all_not_shown ... ok` | pass |
| C23 | `run unit / test owner_change_skips_request_waiting_for_notify ... ok` | pass |
| Build | `dev/cargo build --all-targets` | pass |
| Build | `dev/cargo clippy --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --check` | pass |

## Output

`Run unit` - exit 0

```

running 3 tests
test bind_uses_loopback_and_configured_port ... ok
test health_returns_200_with_token ... ok
test requests_without_valid_token_get_401_and_no_side_effects ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s

     Running tests/status_cli.rs (target/debug/deps/status_cli-4c6ab0139b341d69)

running 2 tests
test status_prints_daemon_parado_and_exits_1 ... ok
test status_lists_sessions_and_pending_requests ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```
