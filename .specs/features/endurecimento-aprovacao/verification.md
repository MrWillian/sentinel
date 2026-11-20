# Endurecimento do fluxo de aprovação verification

**Verdict**: FAIL
**Proofs**: `proofs.md` at 48601fb
**Verifier**: independent sub-agent (author != verifier)

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `tests/daemon_bin.rs` `forged_approve_from_other_connection_is_ignored` | yes |
| C2 | `tests/daemon_bin.rs` `forged_click_before_link_is_dropped` | yes |
| C3 | `tests/daemon_bin.rs` `forged_close_from_other_connection_is_ignored` | yes |
| C4 | `tests/daemon_bin.rs` `approve_from_notification_server_allows` | yes |
| C5 | `tests/daemon_bin.rs` `signals_follow_new_owner_of_notifications_name` | yes |
| C6 | `src/render.rs` `render::tests::visible_escapes_newline_cr_tab` | yes |
| C7 | `src/render.rs` `render::tests::visible_escapes_other_controls_as_hex` | yes |
| C8 | `src/render.rs` `render::tests::visible_escapes_invisible_and_bidi_chars` | yes |
| C9 | `src/render.rs` `render::tests::permission_cuts_long_subject_to_120_head_ellipsis_79_tail` | no - 250-char fixture; a 201-char limit still passes |
| C10 | `src/render.rs` `render::tests::permission_keeps_subject_of_200_chars_whole` | yes |
| C11 | `src/render.rs` `render::tests::subject_of_other_tools_is_whole_input_json` | yes |
| C12 | `src/render.rs` `render::tests::subject_uses_url_only_for_webfetch_and_pattern_for_grep_glob` | yes |
| C13 | `src/render.rs` `render::tests::permission_title_escapes_session_name` | yes |
| C14 | `src/render.rs` `render::tests::permission_body_escapes_markup_after_cut` | no - `&` after the cut; `<` and `>` are not at the cut |
| C15 | `src/render.rs` `render::tests::permission_shows_always_rule_line` | no - `Ferramenta(conteúdo)` only; the no-content `Ferramenta` form is not asserted on the body |
| C16 | `tests/hook_cli.rs` `always_click_saves_only_the_shown_rule` | yes |
| C17 | `src/render.rs` `render::tests::rule_over_120_chars_drops_always_button` | yes |
| C18 | `src/render.rs` `render::tests::always_rule_line_is_escaped` | yes |
| C19 | `src/portcheck.rs` `portcheck::tests::listener_matches_loopback_port_listen_and_uid` | yes |
| C20 | `src/hook.rs` `hook::tests::hook_skips_daemon_owned_by_other_uid` | yes |
| C21 | `src/hook.rs` `hook::tests::hook_skips_daemon_when_proc_net_tcp_unreadable` | yes |
| C22 | `src/status.rs` `status::tests::status_reports_port_of_other_user` | yes |
| C23 | `tests/hook_cli.rs` `hook_prints_allow_after_approve_click` | no - hook binary on Mine; `sentinel status` is not asserted |
| C24 | `tests/daemon_bin.rs` `owner_appearing_after_start_is_followed` | no - late owner can approve; no signal is sent while owner is None |
| C25 | `src/render.rs` `render::tests::cut_counts_chars_and_never_splits_escapes` | yes |
| C26 | `src/portcheck.rs` `portcheck::tests::only_listen_line_decides` | yes |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| SEC-24's ignore-until-owner is untested; a daemon that accepted every sender while `GetNameOwner` failed would still pass C24 | `tests/daemon_bin.rs` `owner_appearing_after_start_is_followed` starts the server, then posts the request, then clicks; it never emits `ActionInvoked` or `NotificationClosed` in the no-owner window | emit forged `approve`/`closed` on id 1 before the name has an owner, then let the owner appear and show the notification; pending must stay 1 until the real owner clicks | a14f3ea - C24 |
| C9 does not pin the 200/201 bound: 250 chars still cut if the limit were 201, and C10 only keeps 200 | `permission_cuts_long_subject_to_120_head_ellipsis_79_tail` uses `"a".repeat(250)`; SEC-09 is "more than 200" | assert a 201-char subject becomes 120 + "…" + 79 | 1b16728 - C9 |
| C14 names `&`, `<` and `>` after the cut; the selected test only places `&` on the cut | `permission_body_escapes_markup_after_cut` (`src/render.rs`) — `119×c + '&' + 100×d`; `<`/`>` after cut live only in `subject_is_escaped_plain_text`, which this proof does not select | put `<` and `>` on the 120-char boundary and assert `&lt;` / `&gt;` survive the cut whole | 1b16728 - C14 |
| SEC-15's "só `Ferramenta` when there is no content" is not on the notification body | C15's `permission_shows_always_rule_line` uses `Bash(npm run test:*)`; `remember_rule_uses_first_allow_add_rules_suggestion` asserts `WebSearch` at the daemon layer, not the body | a suggestion whose first allow rule has `toolName` and no `ruleContent` must show `Sempre permitir: WebSearch` and not `WebSearch()` | 1b16728 - C15 |
| SEC-23 names hook and `sentinel status` on Mine; C23 only runs the hook | `hook_prints_allow_after_approve_click` is the real hook binary (portcheck on the test daemon); no selected test asserts `status` still lists sessions when the listener is Mine. Matrix "Decisão de conectar" also wanted a unit on the Mine branch in `hook.rs` / `status.rs` | stub `Ownership::Mine` in `status::run_with` and `hook::run_with` (or select `status_lists_sessions_and_pending_requests`) and assert the pre-change flow | 360123b - C23 |
