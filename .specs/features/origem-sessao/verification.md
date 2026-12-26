# origem-sessao verification

**Verdict**: PASS
**Proofs**: `proofs.md` at 0652362
**Verifier**: independent sub-agent (author != verifier); findings closed by the author in 0652362

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `widget/src/model.rs` `model::tests::every_card_has_a_symbol_even_with_one_agent` | yes |
| C2 | `widget/src/model.rs` `model::tests::label_shows_with_two_agents` | yes |
| C3 | `widget/src/model.rs` `model::tests::label_hidden_with_one_agent` | yes |
| C4 | `widget/src/model.rs` `model::tests::symbol_depends_only_on_the_agent` | yes |
| C5 | `widget/src/agents.rs` `agents::tests::each_known_agent_has_its_shape` | yes |
| C6 | `widget/src/model.rs` `model::tests::unknown_agent_shows_the_hexagon_and_its_name` | yes |
| C7 | `widget/src/model.rs` `model::tests::symbol_name_is_the_agent_name`; `widget/src/view.rs` `view::tests::the_symbol_name_is_the_agent_name_on_the_card`; walk `view::tests::the_symbol_has_the_agent_name_as_label_and_tooltip` (`--ignored`, Xvfb) | yes - o helper e a view cobrem o Label acessível e a dica |
| C8 | walk `captures/origem-expandido-*.running.png` in grayscale (`screens.md`) | yes |
| C9 | `widget/src/agents.rs` `agents::tests::every_symbol_decodes_in_both_themes` | yes |
| C10 | walk theme switch (`ui.rs` `connect_dark_notify` redraw + `view.rs` `is_dark`) | yes |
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
| C25 | `tests/workspace.rs` `session_without_origin_has_no_workspace_and_no_query` | yes - testes serializados; `all_calls()` vazio de fato | 
| C26 | `tests/workspace.rs` `failed_lookup_leaves_the_field_absent_and_is_not_retried`; `tests/workspace.rs` `timed_out_lookup_leaves_the_field_absent_and_is_not_retried`; `src/focus.rs` `orca_worktree_query_timeout_is_five_seconds` | yes - cobre recusa, sem nome, lixo, silêncio e o timeout de 5 s com uma consulta só |
| C27 | `tests/workspace.rs` `events_do_not_wait_for_the_orca_cli` | yes |
| C28 | `tests/workspace.rs` `stream_publishes_the_workspace_when_it_arrives` | yes |
| C29 | `tests/workspace.rs` `changed_worktree_is_queried_again` | yes |
| C30 | `src/protocol.rs` `protocol::tests::sessions_json_without_workspace_still_parses` | yes |
| C31 | `src/protocol.rs` `protocol::tests::sessions_json_adds_only_the_workspace_field` | yes |
| C32 | `widget/src/model.rs` `model::tests::clock_ticks_once_a_minute_with_a_visible_card` | yes |
| C33 | `widget/src/model.rs` `model::tests::clock_stops_when_collapsed` | yes |
| C34 | `widget/src/model.rs` `model::tests::clock_stops_without_cards` | yes |
| C35 | `widget/src/model.rs` `model::tests::unchanged_integrations_ask_no_redraw`; `widget/src/ui.rs` `ui::tests::unchanged_integrations_do_not_redraw_in_the_widget_loop` | yes - o retorno da mesma lista não pede redraw no laço da UI |
| C36 | `widget/src/model.rs` `model::tests::pill_is_amber_only_with_a_pending_request` | yes |
| C37 | `widget/src/model.rs` `model::tests::pill_does_not_change_with_the_agent` | yes |
| C38 | walk `measurements.md` (median of 5 rounds, Anonymous + Swap and RSS limits) | yes |
| C39 | `widget/src/model.rs` `model::tests::same_project_sessions_keep_the_suffix_and_show_each_workspace` | yes |
| C40 | `tests/workspace.rs` `workspace_name_is_escaped_like_the_session_name` | yes |
| C41 | `tests/workspace.rs` `workspace_name_is_capped_at_120_visible_chars` | yes |
| C42 | `tests/workspace.rs` `blank_workspace_name_is_absent` | yes |
| C43 | `tests/workspace.rs` `workspace_of_a_gone_session_is_discarded` | yes |
| C44 | `widget/src/agents.rs` `agents::tests::empty_agent_is_claude`; `widget/src/model.rs` `model::tests::empty_agent_card_label_is_claude_in_a_mixed_list` | yes - `agent_display` usa `agents::look` e o cartão em lista mista mostra `Claude` |

## Findings

| Finding | Evidence | Fix | Closed |
| --- | --- | --- | --- |
| Empty agent is shown as an empty text label when another agent is listed | C44's test checks only `agents::look("")`; `model::agent_display("")` falls back to the raw `""`; a throwaway model test at HEAD with `""` + `cursor` got `Some("")` instead of `Some("Claude")` | map an empty agent to Claude in the card label path (use the name from `agents::look`) and assert the mixed-list card label | 0652362, C44 |
| C25's no-query assertion can never fail on a real CLI call | `tests/workspace.rs:189` checks `calls("")`, whose filter looks for the exact argument `id:`; real calls carry `id:<worktree>` | assert `calls.log` is absent or empty, or that no line contains `id:` | 0652362, C25 |
| C26 does not exercise the 5 s timeout branch | the test covers refused, unnamed, garbage and missing reply; the focus timeout test calls `display_name_within(..., 500ms)` and never asserts `ORCA_TIMEOUT` is 5 s or the daemon's absent/no-retry outcome after timeout | assert the 5 s limit and cover a timed-out lookup leaving `workspace` absent with a single call | 0652362, C26 |
| C7 does not prove the accessible name and tooltip | the proof test only asserts `model::symbol_name`; no test or walk asserts that `symbol_widget` applies `Property::Label` and the tooltip, though the view code currently sets both | add a view test or walk asserting the symbol's accessible name and tooltip equal the agent name | 0652362, C7 |
| C35 does not prove the widget skips the redraw | the proof test only asserts `set_integrations` returns `false` for an equal list; the `ui.rs` 30 s timeout change that removes the unconditional `redraw()` has no test or walk | add a UI/loop test or log walk showing an unchanged 30 s integration list causes no redraw | 0652362, C35 |
