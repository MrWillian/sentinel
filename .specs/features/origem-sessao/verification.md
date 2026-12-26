# origem-sessao verification

**Verdict**: PASS
**Proofs**: `proofs.md` at e770140
**Verifier**: independent sub-agent (author != verifier); rodada 2 devolveu FAIL (2 achados), fechados pelo autor em e770140

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `widget/src/model.rs` `model::tests::every_card_has_a_symbol_even_with_one_agent` | yes |
| C2 | `widget/src/model.rs` `model::tests::label_shows_with_two_agents` | yes |
| C3 | `widget/src/model.rs` `model::tests::label_hidden_with_one_agent` | yes |
| C4 | `widget/src/model.rs` `model::tests::symbol_depends_only_on_the_agent` | yes |
| C5 | `widget/src/agents.rs` `agents::tests::each_known_agent_has_its_shape` | yes |
| C6 | `widget/src/model.rs` `model::tests::unknown_agent_shows_the_hexagon_and_its_name`; `agents::tests::each_known_agent_has_its_shape` (hexagon path) | yes |
| C7 | `widget/src/model.rs` `model::tests::symbol_name_is_the_agent_name`; `widget/src/view.rs` `view::tests::the_symbol_name_is_the_agent_name_on_the_card`; walk `view::tests::the_symbol_has_the_agent_name_as_label_and_tooltip` (`--ignored`, Xvfb) | yes - after e770140 the widget test compares the actual Label value with `gtk_test_accessible_check_property`, not only presence; passed in Xvfb for all four symbols |
| C8 | walk `captures/origem-expandido-*.running.png` in grayscale (`screens.md`) | yes |
| C9 | `widget/src/agents.rs` `agents::tests::every_symbol_decodes_in_both_themes` | yes |
| C10 | walk theme switch (`widget/src/ui.rs` `connect_dark_notify` redraw + `widget/src/view.rs` `is_dark`) | yes |
| C11 | `widget/src/model.rs` `model::tests::second_line_has_place_and_time` | yes |
| C12 | `widget/src/model.rs` `model::tests::place_is_the_orca_workspace` | yes |
| C13 | `widget/src/model.rs` `model::tests::place_falls_back_to_the_cwd_basename` | yes |
| C14 | `widget/src/model.rs` `model::tests::second_line_without_cwd_is_only_the_time` | yes |
| C15 | `widget/src/model.rs` `model::tests::elapsed_uses_the_short_format` | yes |
| C16 | `widget/src/model.rs` `model::tests::elapsed_restarts_when_the_state_changes` | yes |
| C17 | `widget/src/model.rs` `model::tests::done_time_counts_until_the_card_expires` | yes |
| C18 | `widget/src/model.rs` `model::tests::second_line_is_only_place_and_time` | yes |
| C19 | walk `captures/origem-nome-longo.running.png` | yes |
| C20 | walk `captures/origem-nome-longo.running.png` + `widget/src/view.rs` `view::tests::cards_with_long_names_stay_within_340_px` (`--ignored`) | yes |
| C21 | `widget/src/model.rs` `model::tests::done_card_has_symbol_and_second_line` | yes |
| C22 | `widget/src/model.rs` `model::tests::request_card_has_symbol_and_place` | yes |
| C23 | `tests/workspace.rs` `workspace_is_listed_from_the_orca_origin` | yes |
| C24 | `tests/workspace.rs` `several_events_query_orca_once` | yes |
| C25 | `tests/workspace.rs` `session_without_origin_has_no_workspace_and_no_query` | yes - tests serialized; `all_calls().is_empty()` really catches a CLI call |
| C26 | `tests/workspace.rs` `failed_lookup_leaves_the_field_absent_and_is_not_retried`; `timed_out_lookup_leaves_the_field_absent_and_is_not_retried`; `src/focus.rs` `orca_worktree_query_timeout_is_five_seconds` | yes |
| C27 | `tests/workspace.rs` `events_do_not_wait_for_the_orca_cli` | yes |
| C28 | `tests/workspace.rs` `stream_publishes_the_workspace_when_it_arrives` | yes |
| C29 | `tests/workspace.rs` `changed_worktree_is_queried_again` | yes |
| C30 | `src/protocol.rs` `protocol::tests::sessions_json_without_workspace_still_parses` | yes |
| C31 | `src/protocol.rs` `protocol::tests::sessions_json_adds_only_the_workspace_field` | yes |
| C32 | `widget/src/model.rs` `model::tests::clock_ticks_once_a_minute_with_a_visible_card` | yes |
| C33 | `widget/src/model.rs` `model::tests::clock_stops_when_collapsed` | yes |
| C34 | `widget/src/model.rs` `model::tests::clock_stops_without_cards` | yes |
| C35 | `widget/src/model.rs` `model::tests::unchanged_integrations_ask_no_redraw`; `widget/src/ui.rs` `ui::tests::unchanged_integrations_do_not_redraw_in_the_widget_loop` | yes |
| C36 | `widget/src/model.rs` `model::tests::pill_is_amber_only_with_a_pending_request` | yes |
| C37 | `widget/src/model.rs` `model::tests::pill_does_not_change_with_the_agent` | yes |
| C38 | walk `measurements.md` (median of 5 rounds, Anonymous + Swap 15 996 KiB ≤ 25 MB, RSS 64 580 KiB ≤ 80 MB) | yes |
| C39 | `widget/src/model.rs` `model::tests::same_project_sessions_keep_the_suffix_and_show_each_workspace` | yes |
| C40 | `tests/workspace.rs` `workspace_name_is_escaped_like_the_session_name` | yes |
| C41 | `tests/workspace.rs` `workspace_name_is_capped_at_120_visible_chars` | yes |
| C42 | `tests/workspace.rs` `blank_workspace_name_is_absent` | yes |
| C43 | `tests/workspace.rs` `workspace_of_a_gone_session_is_discarded` | yes |
| C44 | `widget/src/agents.rs` `agents::tests::empty_agent_is_claude`; `widget/src/model.rs` `model::tests::empty_agent_card_label_is_claude_in_a_mixed_list` | yes |
| C45 | `widget/src/agents.rs` `agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes`; `agents::tests::the_dark_band_variant_keeps_the_drawing`; `agents::tests::every_surface_variant_decodes_in_both_themes`; walk `widget/src/view.rs` `view::tests::the_request_band_uses_the_amber_surface_texture_in_the_dark_theme` (`--ignored`, Xvfb) e `screens.md` round 2 | yes - after e770140 every `texture_on` surface variant decodes, the request card test fails if it draws the card texture instead of `Surface::Amber`, and the dark captures show the dark band tile |
| C46 | `tests/orca_query_shutdown.rs` `ctrl_c_during_a_hung_orca_query_exits_under_one_second_and_kills_the_group`; `src/focus.rs` `focus::tests::a_cancelled_workspace_query_kills_the_process_group` | yes - asserts exit < 1 s, CLI reaped, child gone; independent SIGTERM probe also passed in 0.031 s with all pids gone |
| C47 | `src/focus.rs` `focus::tests::a_workspace_query_past_its_limit_leaves_no_process_behind`; `focus::tests::a_cancelled_workspace_query_kills_the_process_group` | yes - timeout test fails if only the direct child is killed; independent probe with a deeper child tree passed at 5.02 s |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| C7 still does not prove the symbol's accessible name equals the agent name | `widget/src/view.rs:1264` only calls `gtk4::test_accessible_has_property(&child, AccessibleProperty::Label)`, which tests presence, not value; `model::tests::symbol_name_is_the_agent_name` and `view::tests::the_symbol_name_is_the_agent_name_on_the_card` exercise the separate helper. Setting `Property::Label` on the image to a wrong constant for Cursor/opencode/Outro would leave every C7 proof green while the tooltip happens to stay right | assert the actual accessible Label value for the image equals `name` for all four symbols (read the property through the GTK accessible API, or a walk that compares it), not only that the property is set | e770140, C7 |
| C45 does not prove the request card uses the contrast-safe band variants, and the dark capture predates the fix | `agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes` and `the_dark_band_variant_keeps_the_drawing` only read `svg_on` bytes and palette slots; `every_symbol_decodes_in_both_themes` calls `texture` (always `Surface::Card`, `agents.rs:89`), so no test calls `texture_on(..., Surface::Amber)` and no test inspects `view.rs:685` (`symbol_widget_on(..., Surface::Amber)`). Changing `request_card` back to `symbol_widget` leaves all selected tests green. Pixel check of `.specs/features/origem-sessao/captures/origem-expandido-escuro.running.png` finds 4 111 px of old dark-card tile `#e9a07a` and 0 px of new dark-band tile `#9a3f1c`, so `screens.md` round 1 matches a picture that no longer matches HEAD | add a view test or fresh capture/walk asserting `request_card` draws the `Surface::Amber` texture in dark theme, decode every `svg_on` variant (`texture_on` for all symbols/themes/surfaces), regenerate the dark captures, and re-judge `screens.md` (round 2) | e770140, C45 |
