# origem-sessao proofs

**HEAD**: e770140
**Tree**: clean
**Shell**: /bin/sh
**Result**: 61 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run unit / test model::tests::every_card_has_a_symbol_even_with_one_agent ... ok` | pass |
| C2 | `run unit / test model::tests::label_shows_with_two_agents ... ok` | pass |
| C3 | `run unit / test model::tests::label_hidden_with_one_agent ... ok` | pass |
| C4 | `run unit / test model::tests::symbol_depends_only_on_the_agent ... ok` | pass |
| C5 | `run unit / test agents::tests::each_known_agent_has_its_shape ... ok` | pass |
| C6 | `run unit / test model::tests::unknown_agent_shows_the_hexagon_and_its_name ... ok` | pass |
| C7 | `run unit / test model::tests::symbol_name_is_the_agent_name ... ok` | pass |
| C7 | `run unit / test view::tests::the_symbol_name_is_the_agent_name_on_the_card ... ok` | pass |
| C7 | `walk - view::tests::the_symbol_has_the_agent_name_as_label_and_tooltip em Xvfb (2026-12-25 e 2026-12-26): dica` | pass (Walked) |
| C8 | `walk - capturas origem-expandido-* em escala de cinza mostram três formas diferentes` | pass (Walked) |
| C9 | `run unit / test agents::tests::every_symbol_decodes_in_both_themes ... ok` | pass |
| C10 | `walk - trocar o tema com o widget aberto troca o SVG` | pass (Walked) |
| C11 | `run unit / test model::tests::second_line_has_place_and_time ... ok` | pass |
| C12 | `run unit / test model::tests::place_is_the_orca_workspace ... ok` | pass |
| C13 | `run unit / test model::tests::place_falls_back_to_the_cwd_basename ... ok` | pass |
| C14 | `run unit / test model::tests::second_line_without_cwd_is_only_the_time ... ok` | pass |
| C15 | `run unit / test model::tests::elapsed_uses_the_short_format ... ok` | pass |
| C16 | `run unit / test model::tests::elapsed_restarts_when_the_state_changes ... ok` | pass |
| C17 | `run unit / test model::tests::done_time_counts_until_the_card_expires ... ok` | pass |
| C18 | `run unit / test model::tests::second_line_is_only_place_and_time ... ok` | pass |
| C19 | `walk - captura origem-nome-longo` | pass (Walked) |
| C20 | `walk - captura origem-nome-longo em 340 px e o teste --ignored de largura no host` | pass (Walked) |
| C21 | `run unit / test model::tests::done_card_has_symbol_and_second_line ... ok` | pass |
| C22 | `run unit / test model::tests::request_card_has_symbol_and_place ... ok` | pass |
| C23 | `run unit / test workspace_is_listed_from_the_orca_origin ... ok` | pass |
| C24 | `run unit / test several_events_query_orca_once ... ok` | pass |
| C25 | `run unit / test session_without_origin_has_no_workspace_and_no_query ... ok` | pass |
| C26 | `run unit / test failed_lookup_leaves_the_field_absent_and_is_not_retried ... ok` | pass |
| C26 | `run unit / test timed_out_lookup_leaves_the_field_absent_and_is_not_retried ... ok` | pass |
| C26 | `run unit / test orca_worktree_query_timeout_is_five_seconds ... ok` | pass |
| C27 | `run unit / test events_do_not_wait_for_the_orca_cli ... ok` | pass |
| C28 | `run unit / test stream_publishes_the_workspace_when_it_arrives ... ok` | pass |
| C29 | `run unit / test changed_worktree_is_queried_again ... ok` | pass |
| C30 | `run unit / test protocol::tests::sessions_json_without_workspace_still_parses ... ok` | pass |
| C31 | `run unit / test protocol::tests::sessions_json_adds_only_the_workspace_field ... ok` | pass |
| C32 | `run unit / test model::tests::clock_ticks_once_a_minute_with_a_visible_card ... ok` | pass |
| C33 | `run unit / test model::tests::clock_stops_when_collapsed ... ok` | pass |
| C34 | `run unit / test model::tests::clock_stops_without_cards ... ok` | pass |
| C35 | `run unit / test model::tests::unchanged_integrations_ask_no_redraw ... ok` | pass |
| C35 | `run unit / test ui::tests::unchanged_integrations_do_not_redraw_in_the_widget_loop ... ok` | pass |
| C36 | `run unit / test model::tests::pill_is_amber_only_with_a_pending_request ... ok` | pass |
| C37 | `run unit / test model::tests::pill_does_not_change_with_the_agent ... ok` | pass |
| C38 | `walk - measurements.md traz a mediana de 5 rodadas e a comparação` | pass (Walked) |
| C39 | `run unit / test model::tests::same_project_sessions_keep_the_suffix_and_show_each_workspace ... ok` | pass |
| C40 | `run unit / test workspace_name_is_escaped_like_the_session_name ... ok` | pass |
| C41 | `run unit / test workspace_name_is_capped_at_120_visible_chars ... ok` | pass |
| C42 | `run unit / test blank_workspace_name_is_absent ... ok` | pass |
| C43 | `run unit / test workspace_of_a_gone_session_is_discarded ... ok` | pass |
| C44 | `run unit / test agents::tests::empty_agent_is_claude ... ok` | pass |
| C44 | `run unit / test model::tests::empty_agent_card_label_is_claude_in_a_mixed_list ... ok` | pass |
| C45 | `run unit / test agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes ... ok` | pass |
| C45 | `run unit / test agents::tests::the_dark_band_variant_keeps_the_drawing ... ok` | pass |
| C45 | `run unit / test agents::tests::every_surface_variant_decodes_in_both_themes ... ok` | pass |
| C45 | `walk - view::tests::the_request_band_uses_the_amber_surface_texture_in_the_dark_theme em Xvfb (2026-12-26) e c` | pass (Walked) |
| C46 | `run unit / test ctrl_c_during_a_hung_orca_query_exits_under_one_second_and_kills_the_group ... ok` | pass |
| C46 | `run unit / test focus::tests::a_cancelled_workspace_query_kills_the_process_group ... ok` | pass |
| C47 | `run unit / test focus::tests::a_workspace_query_past_its_limit_leaves_no_process_behind ... ok` | pass |
| C47 | `run unit / test focus::tests::a_cancelled_workspace_query_kills_the_process_group ... ok` | pass |
| Build | `dev/cargo build --workspace --all-targets` | pass |
| Build | `dev/cargo clippy --workspace --all-targets -- -D warnings` | pass |
| Build | `dev/cargo fmt --all --check` | pass |

## Output

`Run unit` - exit 0

```
test sse::tests::retries_every_two_seconds_when_down ... ok

test result: ok. 189 passed; 0 failed; 15 ignored; 0 measured; 0 filtered out; finished in 2.04s

     Running unittests src/main.rs (target/debug/deps/sentinel_widget-85677aa988487b66)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests examples/minimal.rs (target/debug/examples/minimal-ee6771d7080ad4bf)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
