# endurecimento-widget proofs

**HEAD**: dc4996e
**Tree**: clean
**Shell**: /bin/sh
**Result**: 29 pass, 1 open

C3 was marked open by hand. A new `check_proofs.py` run still prints `pass (Walked)` for any Handoff line that starts with `Walked`, and this walk was not run.

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run unit / test api::tests::checks_owner_before_connecting ... ok` | pass |
| C2 | `run unit / test api::tests::other_or_absent_owner_sends_nothing ... ok` | pass |
| C3 | `walk - com o daemon parado e nc -l 127.0.0.1 7777 de outro usuário, clicar Negar mostra Daemon parado e o nc n` | **open** — walk not run |
| C4 | `run unit / test sse::tests::checks_owner_on_every_reconnect ... ok` | pass |
| C5 | `run unit / test model::tests::unseen_lists_each_new_request_once ... ok` | pass |
| C6 | `run unit / test unacknowledged_request_is_shown_after_3s ... ok` | pass |
| C7 | `run unit / test acknowledged_request_is_not_shown ... ok` | pass |
| C7 | `run unit / test daemon::state::tests::mark_seen_before_subscribe_sticks ... ok` | pass |
| C8 | `run unit / test seen_unknown_or_resolved_is_409 ... ok` | pass |
| C9 | `run unit / test daemon::state::tests::mark_seen_keeps_request_pending ... ok` | pass |
| C10 | `run unit / test ack_fallback_keeps_arrival_deadline ... ok` | pass |
| C11 | `run unit / test session_name_is_escaped_in_sessions_and_stream ... ok` | pass |
| C12 | `run unit / test ascii_session_name_keeps_notification_title ... ok` | pass |
| C13 | `run unit / test stop_fills_snippet_per_rf11 ... ok` | pass |
| C14 | `run unit / test waiting_notification_stores_each_message ... ok` | pass |
| C15 | `run unit / test stored_snippet_uses_visible_escapes ... ok` | pass |
| C16 | `run unit / test user_prompt_submit_clears_snippet ... ok` | pass |
| C17 | `run unit / test unauthenticated_stream_leaks_nothing ... ok` | pass |
| C18 | `run unit / test always_on_unsandboxed_bash_is_409 ... ok` | pass |
| C19 | `run unit / test concurrent_decisions_one_wins ... ok` | pass |
| C20 | `run unit / test killed_widget_never_approves ... ok` | pass |
| C21 | `run unit / test persist::tests::corrupted_files_use_the_default ... ok` | pass |
| C22 | `dev/cargo build --release --workspace && ! ldd target/release/sentinel / grep -q libgtk-4 && test "$(readelf -` | pass |
| C23 | `run unit / test api::tests::seen_conflict_is_already_resolved ... ok` | pass |
| C23 | `run unit / test ui::tests::seen_conflict_is_not_announced ... ok` | pass |
| C24 | `run unit / test model::tests::snapshot_resets_seen ... ok` | pass |
| C25 | `run unit / test no_client_shows_without_ack_wait ... ok` | pass |
| Build | `dev/cargo build --workspace --all-targets` | pass |
| Build | `dev/cargo clippy --workspace --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --all --check` | pass |

## Output

`Run unit` - exit 0

```
test api::tests::open_and_dismiss_use_bearer ... ok
test persist::tests::corrupted_files_use_the_default ... ok
test sse::tests::checks_owner_on_every_reconnect ... ok
test sse::tests::other_uid_port_sends_no_token ... ok
test sse::tests::silent_stream_reconnects ... ok
test sse::tests::drop_returns_while_the_read_is_blocked ... ok
test sse::tests::retries_every_two_seconds_when_down ... ok

test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.01s

     Running unittests src/main.rs (target/debug/deps/sentinel_widget-c126f0a201edf956)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`dev/cargo build --release --workspace && ! ldd target/release/sentinel / grep -q libgtk-4 && test "$(readelf -` - exit 0

```
Compiling sentinel v0.1.0 (/work)
   Compiling sentinel-widget v0.1.0 (/work/widget)
    Finished `release` profile [optimized] target(s) in 6.28s
```
