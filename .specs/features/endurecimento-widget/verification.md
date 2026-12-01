# Endurecimento do widget verification

**Verdict**: FAIL
**Proofs**: `proofs.md` at dc4996e
**Verifier**: independent sub-agent (author != verifier)

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `widget/src/api.rs` `checks_owner_before_connecting` | yes |
| C2 | `widget/src/api.rs` `other_or_absent_owner_sends_nothing` | yes |
| C3 | `walk` `Negar against nc of another uid` | no - the walk was not run; nothing asserts the label `Daemon parado` |
| C4 | `widget/src/sse.rs` `checks_owner_on_every_reconnect` | yes |
| C5 | `widget/src/model.rs` `unseen_lists_each_new_request_once` | yes |
| C6 | `tests/widget_audit.rs` `unacknowledged_request_is_shown_after_3s` | yes |
| C7 | `tests/widget_audit.rs` `acknowledged_request_is_not_shown`; `src/daemon/state.rs` `mark_seen_before_subscribe_sticks` | yes |
| C8 | `tests/widget_audit.rs` `seen_unknown_or_resolved_is_409` | yes |
| C9 | `src/daemon/state.rs` `mark_seen_keeps_request_pending` | yes |
| C10 | `tests/widget_audit.rs` `ack_fallback_keeps_arrival_deadline` | yes |
| C11 | `tests/widget_audit.rs` `session_name_is_escaped_in_sessions_and_stream` | yes |
| C12 | `tests/widget_audit.rs` `ascii_session_name_keeps_notification_title` | yes |
| C13 | `tests/widget_audit.rs` `stop_fills_snippet_per_rf11` | yes |
| C14 | `tests/widget_audit.rs` `waiting_notification_stores_each_message` | yes |
| C15 | `tests/widget_audit.rs` `stored_snippet_uses_visible_escapes` | yes |
| C16 | `tests/widget_audit.rs` `user_prompt_submit_clears_snippet` | yes |
| C17 | `tests/widget_audit.rs` `unauthenticated_stream_leaks_nothing` | yes |
| C18 | `tests/widget_audit.rs` `always_on_unsandboxed_bash_is_409` | yes |
| C19 | `tests/widget_audit.rs` `concurrent_decisions_one_wins` | yes |
| C20 | `tests/widget_audit.rs` `killed_widget_never_approves` | yes |
| C21 | `widget/src/persist.rs` `corrupted_files_use_the_default` | yes |
| C22 | `readelf -d` `target/release/sentinel-widget` against the registered DT_NEEDED list | yes |
| C23 | `widget/src/ui.rs` `seen_conflict_is_not_announced` | yes |
| C24 | `widget/src/model.rs` `snapshot_resets_seen` | yes |
| C25 | `tests/widget_audit.rs` `no_client_shows_without_ack_wait` | yes |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| A `seen` that arrives before `quiet` subscribes returns success and does not stick, so the 3 s arm still shows the notification. C7 stays green. | `add_pending_rendered` drops the watch receiver (`src/daemon/state.rs:291`). `mark_seen` uses `send` (`src/daemon/state.rs:367`), which does not store the value when `receiver_count` is 0, then returns `true`. `quiet` shows when that flag is still false (`src/daemon/permission.rs:129-142`). Throwaway `probe_verifier_seen_before_subscribe_sticks` at `5ffab8f`: `mark_seen` succeeded and `seen_receiver().borrow()` was false. C7 posts `seen` only after 1 s (`tests/widget_audit.rs:120`), and C9 subscribes before `mark_seen` (`src/daemon/state.rs:1003`). | Keep the confirmation when no receiver is alive (`send_replace`, or retain a receiver). Assert `mark_seen` then `seen_receiver` reads `true`, and that an immediate `seen` (before the 3 s sleep) does not call `Notifier::show`. | dc4996e — `mark_seen_before_subscribe_sticks` |
| C1 does not pin "connect only after `Ownership::Mine`" | `checks_owner_before_connecting` (`widget/src/api.rs:261`) injects a closure that returns `Ownership::Mine` and asserts `Outcome::Ok` plus the bearer. Deleting the check, or connecting before it returns, still passes. | Record the check and the accept, and assert the accept happens only after the check returns `Mine`. | dc4996e — `checks_owner_before_connecting` |
| C3's walk was not run, so `Daemon parado` is unproven | `## Walks` below: the `nc` walk is "Not run". `proofs.md` marks C3 `pass (Walked)` from a Handoff line. No test asserts the label. The matrix puts `ui.rs` on a walk. | Run the walk (daemon stopped, `nc -l 127.0.0.1 7777` from another uid, click Negar) and record that the widget shows `Daemon parado` and `nc` receives nothing. | |
| C5's selected test never applies a snapshot | `unseen_lists_each_new_request_once` (`widget/src/model.rs:676`) brings `r1` back with a `Session` event after `resolved`. It never applies `Snapshot`. `seen.clear()` on snapshot (`widget/src/model.rs:59-61`) can stay broken and this test still passes. | After `mark_seen("r1")`, apply a `Snapshot` that still contains `r1` and assert `unseen()` is `["r1"]`. | dc4996e — `unseen_lists_each_new_request_once` |
| C11 asserts one code point of AD-006 | `session_name_is_escaped_in_sessions_and_stream` uses only U+202E (`tests/widget_audit.rs:224`). WSEC-11 names SEC-06–08 and VIS-01–04. A name path that escaped only that bidi character would still pass both the sessions body and the snapshot. | On `GET /v1/sessions` and the stream, assert a folder name that contains a newline, another control, U+2028, U+061C, U+00A0 and U+034F, each in its escaped form. | dc4996e — `session_name_is_escaped_in_sessions_and_stream` |
| C14 does not hold the four waiting types on the daemon | `snippet_of_waiting_notification_is_its_message` (`src/render.rs:1165`) checks `idle_prompt` only, and never posts a `Notification`. Dropping `elicitation_dialog`, `elicitation_url_dialog` or `agent_needs_input` from `WAITING_TYPES`, or skipping the store in `events.rs`, leaves this test green. The matrix puts `events.rs` on an integration test. | Post each of the four waiting types and assert `GET /v1/sessions` stores that event's `message` as `snippet`. | dc4996e — `waiting_notification_stores_each_message` |
| C15 does not hold AD-006 on the stored snippet | `snippet_escapes_invisible_characters` (`src/render.rs:1190`) checks U+2028 in `render::snippet` only. WSEC-15 says the daemon applies the escapes before storing. `stop_fills_snippet_per_rf11` stores ASCII, so a daemon that saved the raw message would still pass both. | Store a `Stop` message and a waiting `message` that contain U+2028 and U+2029, a newline, a non-newline control, U+061C, U+00A0 and U+034F, and assert the snippet from `GET /v1/sessions` is the escaped text. | dc4996e — `stored_snippet_uses_visible_escapes` |
| C22's proof does not look at `sentinel-widget` | The proof is `! ldd target/release/sentinel` piped to `grep -q libgtk-4`. An extra `DT_NEEDED` on `target/release/sentinel-widget` still exits 0. The list under `## sentinel-widget` is a reading of this build, not a comparison the command can fail. | Fail the proof unless `sentinel-widget`'s `DT_NEEDED` set is exactly the list registered below. | dc4996e — C22 proof |
| C23 does not hold "no visible error" | `seen_conflict_is_already_resolved` (`widget/src/api.rs:230`) maps a mock `409` to `AlreadyResolved`. It does not restart a daemon, and it does not assert the widget stays quiet. `AlreadyResolved` on the replies channel calls `mark_resolved` (`widget/src/ui.rs:233`), which shows `Já resolvido`. `confirm_shown` currently drops that outcome (`widget/src/ui.rs:473`); nothing fails if it stops dropping it. | Assert that a `409` from `api::seen` does not set the down banner and does not show the resolved notice. | dc4996e — `seen_conflict_is_not_announced` |

## Binaries and walks

Measured on 2026-11-30, after `dev/cargo build --release --workspace`, on this machine. Host `ldd` and `readelf -d` against `target/release/sentinel` and `target/release/sentinel-widget`.

Phase 6 (`.specs/features/widget-flutuante/verification.md`) recorded one fact: `ldd target/release/sentinel` does not list `libgtk` or `libadwaita`. It did not register a library list for `sentinel-widget`.

## sentinel

`readelf -d` NEEDED:

- `libgcc_s.so.1`
- `libm.so.6`
- `libc.so.6`
- `ld-linux-x86-64.so.2`

`ldd` lists those and `linux-vdso.so.1`. It does not list `libgtk-4` or `libadwaita`. Difference from the phase 6 note: none.

`! ldd target/release/sentinel | grep -q libgtk-4` exited 0.

## sentinel-widget

Registered list for WSEC-22. These are the DT_NEEDED entries of `target/release/sentinel-widget`. The binary links these and no others:

- `libadwaita-1.so.0`
- `libgtk-4.so.1`
- `libgio-2.0.so.0`
- `libgobject-2.0.so.0`
- `libglib-2.0.so.0`
- `libgcc_s.so.1`
- `libc.so.6`
- `ld-linux-x86-64.so.2`

`ldd` also prints the transitive dependencies of those libraries (GTK, Cairo, X11, and the rest). Those lines are not extra NEEDED entries of `sentinel-widget`.

## Walks

The stopped-widget walk was done on 2026-12-01 with the phase-4 daemon (pid 263551) and `sentinel-widget` (pid 271011). The `nc` walk was not run. It still needs another uid. C3 stays open. Verdict stays FAIL.

- Daemon stopped, `nc -l 127.0.0.1 7777` from another user, click Negar: the widget shows `Daemon parado` and `nc` receives nothing. Not run.
- Widget open, a real request (`curl -I https://example.com`) arrives: the owner saw Aprovar and Negar on the widget only. Sentinel showed no notification. A banner that appeared away from Claude was Claude Code's own. Then `kill -STOP` on pid 271011: the owner saw Sentinel's notification with those buttons while the window stayed frozen. `kill -CONT` resumed it. The events log records that request as `PermissionRequest` Bash `rtk curl -I https://example.com` at 2026-12-01T02:10:34Z, source `closed`, latency_ms 47868. The clock was not timed separately from that report.
