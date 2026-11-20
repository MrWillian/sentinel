# endurecimento-aprovacao proofs

**HEAD**: 360123b
**Tree**: clean
**Shell**: /bin/sh
**Result**: 29 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run unit / test forged_approve_from_other_connection_is_ignored ... ok` | pass |
| C2 | `run unit / test forged_click_before_link_is_dropped ... ok` | pass |
| C3 | `run unit / test forged_close_from_other_connection_is_ignored ... ok` | pass |
| C4 | `run unit / test approve_from_notification_server_allows ... ok` | pass |
| C5 | `run unit / test signals_follow_new_owner_of_notifications_name ... ok` | pass |
| C6 | `run unit / test render::tests::visible_escapes_newline_cr_tab ... ok` | pass |
| C7 | `run unit / test render::tests::visible_escapes_other_controls_as_hex ... ok` | pass |
| C8 | `run unit / test render::tests::visible_escapes_invisible_and_bidi_chars ... ok` | pass |
| C9 | `run unit / test render::tests::permission_cuts_long_subject_to_120_head_ellipsis_79_tail ... ok` | pass |
| C10 | `run unit / test render::tests::permission_keeps_subject_of_200_chars_whole ... ok` | pass |
| C11 | `run unit / test render::tests::subject_of_other_tools_is_whole_input_json ... ok` | pass |
| C12 | `run unit / test render::tests::subject_uses_url_only_for_webfetch_and_pattern_for_grep_glob ... ok` | pass |
| C13 | `run unit / test render::tests::permission_title_escapes_session_name ... ok` | pass |
| C14 | `run unit / test render::tests::permission_body_escapes_markup_after_cut ... ok` | pass |
| C15 | `run unit / test render::tests::permission_shows_always_rule_line ... ok` | pass |
| C16 | `run unit / test always_click_saves_only_the_shown_rule ... ok` | pass |
| C17 | `run unit / test render::tests::rule_over_120_chars_drops_always_button ... ok` | pass |
| C18 | `run unit / test render::tests::always_rule_line_is_escaped ... ok` | pass |
| C19 | `run unit / test portcheck::tests::listener_matches_loopback_port_listen_and_uid ... ok` | pass |
| C20 | `run unit / test hook::tests::hook_skips_daemon_owned_by_other_uid ... ok` | pass |
| C21 | `run unit / test hook::tests::hook_skips_daemon_when_proc_net_tcp_unreadable ... ok` | pass |
| C22 | `run unit / test status::tests::status_reports_port_of_other_user ... ok` | pass |
| C23 | `run unit / test status::tests::status_follows_when_listener_is_mine ... ok` | pass |
| C24 | `run unit / test owner_appearing_after_start_is_followed ... ok` | pass |
| C25 | `run unit / test render::tests::cut_counts_chars_and_never_splits_escapes ... ok` | pass |
| C26 | `run unit / test portcheck::tests::only_listen_line_decides ... ok` | pass |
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
