# Origem da sessão no widget Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/origem-sessao/design.md`
**Status**: Draft
**Approved**: 2026-12-24 - user: "Aprovo; ja mergeei"
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

**Quem e quando**: Dev Pleno, release 0.6.0. Todas as tasks começam depois da fase 5 da multiagente.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: none - strong defaults applied; `.github/workflows/ci.yml` roda build, clippy, fmt, testes e a suíte congelada.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras puras (`protocol`, `widget/src/model.rs`, `agents.rs`, `style.css`) | unit | 1:1 com os critérios e os casos de borda | `#[cfg(test)]` e `*_tests.rs` | `dev/cargo test --workspace --all-targets` |
| Daemon (rota, stream, consulta ao CLI) | integration | Caminho feliz, falha, ausência e repetição | `tests/*.rs` | `dev/cargo test --workspace --all-targets` |
| Ligação GTK (`view.rs`, `ui.rs`, `capture.rs`) | unit | A regra fica no modelo; a ligação é provada por captura e walk | `widget/src/*.rs` | `dev/cargo test --workspace --all-targets` |
| Medição e documentos | none | build gate | - | - |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Só testes de unidade novos | `dev/cargo test --workspace --all-targets` |
| Full | Tasks que tocam daemon, modelo ou testes existentes | `dev/cargo test --workspace --all-targets && sh dev/frozen-suite.sh` |
| Build | Fim de fase, medição e documentos | Full + os três comandos de **Build** + `dev/icons.sh --check` |

---

## Execution Plan

### Phase 1: Contrato e daemon

```
T1 → T2
```

### Phase 2: Widget

```
T1 → T4
T3 → T4 → T5 → T7
      T4 → T6 → T7
```

### Phase 3: Medição e documentação

```
T7 → T8 → T9
```

---

## Task Breakdown

### T1: Campo `workspace` no protocolo

**What**: Acrescentar `SessionInfo.workspace` opcional e liberar a linha `workspace:` na suíte congelada.
**Where**: `src/protocol.rs`
**Also touches**: `dev/frozen-suite.sh` e `tests/frozen_suite_sh.rs` (a suíte congelada é protegida: conferir no review)
**Depends on**: None
**Reuses**: o `#[serde(default)]` dos campos da multiagente
**Requirement**: ORI-07, ORINF-04

**Done when**:

- [x] Ausente não é serializado; resposta antiga desserializa
- [x] Testes `protocol::tests::sessions_json_without_workspace_still_parses` e `protocol::tests::sessions_json_adds_only_the_workspace_field`
- [x] `dev/frozen-suite.sh` aceita `workspace:`, `symbol:` e `place:` como linha acrescentada em literal, com teste em `tests/frozen_suite_sh.rs`

**Tests**: unit
**Gate**: full
**Commit**: `feat(protocol): the optional workspace name of a session`

---

### T2: Consulta do workspace no daemon

**What**: Resolver o `displayName` uma vez por sessão e worktree e publicá-lo no stream (`state.rs`, `events.rs`, `permission.rs`, `stream.rs`).
**Where**: `src/daemon/workspace.rs`
**Also touches**: `src/daemon/state.rs`, `events.rs`, `permission.rs`, `stream.rs`, `mod.rs` e `tests/workspace.rs`
**Depends on**: T1
**Reuses**: `set_origin`, `resolve_orca_cli`, `run_with_timeout_any`, `render::visible`
**Requirement**: ORI-07

**Done when**:

- [x] `claim_workspace_lookup` grava antes de consultar; a consulta roda em `spawn_blocking`
- [x] `session_changed` compara `workspace`
- [x] Testes em `tests/workspace.rs`, com um CLI falso em `ORCA_CLI_BIN_DIR` que registra cada chamada: `workspace_is_listed_from_the_orca_origin`, `several_events_query_orca_once`, `session_without_origin_has_no_workspace_and_no_query`, `failed_lookup_leaves_the_field_absent_and_is_not_retried`, `events_do_not_wait_for_the_orca_cli`, `stream_publishes_the_workspace_when_it_arrives`, `changed_worktree_is_queried_again`, `workspace_name_is_escaped_like_the_session_name`, `workspace_name_is_capped_at_120_visible_chars`, `blank_workspace_name_is_absent` e `workspace_of_a_gone_session_is_discarded`

**Tests**: integration
**Gate**: full
**Commit**: `feat(daemon): resolve the Orca workspace name once per session`

---

### T3: Tabela de agentes e símbolos

**What**: Criar a tabela wire → nome e símbolo e a carga dos oito SVGs.
**Where**: `widget/src/agents.rs`
**Depends on**: None
**Reuses**: os `include_bytes!` de `widget/src/view.rs:23-36`
**Requirement**: ORI-04, ORI-05, ORINF-03

**Done when**:

- [x] `look` cobre `claude`, vazio, `cursor`, `opencode` e desconhecido; os nomes conhecidos são iguais a `Agent::label`
- [x] Os oito SVGs de `widget/assets/` decodificam no `dev/cargo test`; se faltar o loader, `librsvg2-common` entra em `dev/Dockerfile`
- [x] Testes `agents::tests::each_known_agent_has_its_shape`, `agents::tests::every_symbol_decodes_in_both_themes` e `agents::tests::empty_agent_is_claude`

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): the agent table and its neutral symbols`

---

### T4: Regras do cartão no modelo

**What**: Símbolo, nome, segunda linha, intervalo do relógio e mudança de integrações, como funções puras.
**Where**: `widget/src/model.rs`
**Depends on**: T1, T3
**Reuses**: `format_elapsed`, `show_agent_label`, `Expiry`
**Requirement**: ORI-01, ORI-02, ORI-03, ORI-06, ORI-07, ORI-08, ORI-09, ORI-11, ORI-12, ORINF-02

**Done when**:

- [x] `SessionView` ganha `symbol` e `place`; `subtitle` continua no modelo
- [x] Testes `model::tests::` `every_card_has_a_symbol_even_with_one_agent`, `symbol_depends_only_on_the_agent`, `unknown_agent_shows_the_hexagon_and_its_name`, `symbol_name_is_the_agent_name`, `second_line_has_place_and_time`, `place_is_the_orca_workspace`, `place_falls_back_to_the_cwd_basename`, `second_line_without_cwd_is_only_the_time`, `elapsed_uses_the_short_format`, `elapsed_restarts_when_the_state_changes`, `done_time_counts_until_the_card_expires`, `second_line_is_only_place_and_time`, `done_card_has_symbol_and_second_line`, `request_card_has_symbol_and_place`, `pill_does_not_change_with_the_agent`, `clock_ticks_once_a_minute_with_a_visible_card`, `clock_stops_when_collapsed`, `clock_stops_without_cards`, `unchanged_integrations_ask_no_redraw` e `same_project_sessions_keep_the_suffix_and_show_each_workspace`
- [x] `label_shows_with_two_agents` e `label_hidden_with_one_agent` passam sem mudança

**Tests**: unit
**Gate**: full
**Commit**: `feat(widget): symbol and second line rules of a session card`

---

### T5: Desenho dos cartões

**What**: Desenhar o símbolo com o ponto e a segunda linha nos três cartões (sessão, `Terminou` e pedido); ajustar `style.css`.
**Where**: `widget/src/view.rs`
**Depends on**: T4
**Reuses**: `session_card`, `done_card`, `request_card`, `agent_label_widget`
**Requirement**: ORI-01, ORI-05, ORI-06, ORI-10, ORI-11

**Done when**:

- [x] Layout do design.md; a linha `<Estado> · <tempo>` não é mais desenhada
- [x] Símbolo com nome acessível e dica; ponto com o estado
- [x] `style.css` sem hex e em múltiplos de 4 px (testes de `style_tests` passam)
- [x] Teste `view::tests::cards_with_long_names_stay_within_340_px` (`--ignored`, no host)
- [x] Gate build passa

**Tests**: unit
**Gate**: full
**Commit**: `feat(widget): draw the agent symbol and the second line`

---

### T6: Relógio do tempo no estado

**What**: Armar o relógio de 60 s só com cartão visível e tirar o redesenho incondicional de 30 s.
**Where**: `widget/src/ui.rs`
**Depends on**: T4
**Reuses**: o `timeout` de expiração e o de integrações
**Requirement**: ORINF-02

**Done when**:

- [x] Recolhido ou sem cartão não há relógio; eventos não o rearmam
- [x] O `timeout` de 30 s só consulta as integrações
- [x] Uma linha de log por tick, para o walk contar

**Tests**: unit
**Gate**: full
**Commit**: `feat(widget): refresh the time in state once a minute`

---

### T7: Cenas de captura da origem

**What**: Acrescentar `origem-expandido-escuro`, `origem-expandido-claro` (três agentes, pedido e `Terminou`), `origem-um-agente` e `origem-nome-longo`, e redesenhar o símbolo na troca de tema.
**Where**: `widget/src/capture.rs`
**Depends on**: T5, T6
**Reuses**: `multiagente_fixture`
**Requirement**: ORI-10, ORI-11, ORINF-03

**Done when**:

- [x] Teste `capture::tests::origem_fixtures_have_three_agents_and_long_names`
- [x] PNGs `.running.png` em `captures/`, gerados sem tocar a tela do dono, e conferidos no walk (formas em cinza, dois temas, 340 px)
- [x] Troca de tema com o widget aberto troca o SVG (`connect_dark_notify` redesenha)

**Tests**: unit
**Gate**: build
**Commit**: `test(widget): capture scenes of the session origin`

---

### T8: Medição de memória

**What**: Medir no modo leve, tamanho inicial, com dez sessões de três agentes, cinco rodadas, e registrar.
**Where**: `.specs/features/origem-sessao/measurements.md`
**Depends on**: T7
**Reuses**: `dev/perf/container.sh`, `dev/perf/measure.sh`, o campo `agent` que a T30 da multiagente põe no harness
**Requirement**: ORINF-01

**Done when**:

- [x] Tabela das cinco rodadas, mediana e mín-máx de Anonymous + Swap e de RSS, contra 25 MB e 80 MB
- [x] As sessões sintéticas incluem origem, para a segunda linha com workspace entrar na medição
- [x] Acima da meta: parar e levar ao Tech Lead

**Tests**: none
**Gate**: build
**Commit**: `docs(origem-sessao): record the memory measurement`

---

### T9: README

**What**: Descrever o símbolo e a segunda linha.
**Where**: `README.md`
**Depends on**: T8
**Reuses**: a seção do widget
**Requirement**: ORI-01, ORI-06

**Done when**:

- [x] README descreve o que aparece no cartão
- [x] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs: describe the session origin on the widget`

---

## Checks

**C1** - Todo cartão tem o símbolo, também com um agente só (ORI-01, Símbolo AC 1)
Proof: run unit | test model::tests::every_card_has_a_symbol_even_with_one_agent ... ok

**C2** - Com dois agentes o nome em texto aparece (ORI-02, Símbolo AC 2)
Proof: run unit | test model::tests::label_shows_with_two_agents ... ok

**C3** - Com um agente conhecido o nome não aparece (ORI-02, Símbolo AC 3)
Proof: run unit | test model::tests::label_hidden_with_one_agent ... ok

**C4** - O símbolo não muda com o ambiente (ORI-03, Símbolo AC 4)
Proof: run unit | test model::tests::symbol_depends_only_on_the_agent ... ok

**C5** - Anel, triângulo e colchetes por agente (ORI-04, Símbolo AC 5)
Proof: run unit | test agents::tests::each_known_agent_has_its_shape ... ok

**C6** - Agente desconhecido: hexágono e nome (ORI-04, Símbolo AC 6)
Proof: run unit | test model::tests::unknown_agent_shows_the_hexagon_and_its_name ... ok

**C7** - Nome acessível e dica são o nome do agente (ORI-05, Símbolo AC 7)
Proof: run unit | test model::tests::symbol_name_is_the_agent_name ... ok
Proof: run unit | test view::tests::the_symbol_name_is_the_agent_name_on_the_card ... ok
Proof: walk - `view::tests::the_symbol_has_the_agent_name_as_label_and_tooltip` em Xvfb (2026-12-25 e 2026-12-26): dica e valor do Label acessível iguais ao nome do agente nos quatro símbolos, conferido por `gtk_test_accessible_check_property`

**C8** - Os agentes se distinguem pela forma, vista em cinza (ORI-05, Símbolo AC 8)
Proof: walk - capturas `origem-expandido-*` em escala de cinza mostram três formas diferentes

**C9** - Os quatro símbolos decodificam nos dois temas (ORINF-03, Símbolo AC 9)
Proof: run unit | test agents::tests::every_symbol_decodes_in_both_themes ... ok

**C10** - A troca de tema troca o símbolo (ORINF-03, Símbolo AC 10)
Proof: walk - trocar o tema com o widget aberto troca o SVG

**C11** - A segunda linha é `<lugar> · <tempo>` (ORI-06, Linha AC 1)
Proof: run unit | test model::tests::second_line_has_place_and_time ... ok

**C12** - Com `workspace`, `workspace <nome>` (ORI-07, Linha AC 2)
Proof: run unit | test model::tests::place_is_the_orca_workspace ... ok

**C13** - Sem `workspace`, `projeto <basename>` (ORI-07, Linha AC 3)
Proof: run unit | test model::tests::place_falls_back_to_the_cwd_basename ... ok

**C14** - Sem `cwd`, só o tempo (ORI-07, Linha AC 4)
Proof: run unit | test model::tests::second_line_without_cwd_is_only_the_time ... ok

**C15** - `agora`, `2 min`, `1 h`, `1 h 5 min` (ORI-08, Linha AC 5)
Proof: run unit | test model::tests::elapsed_uses_the_short_format ... ok

**C16** - Mudança de estado recomeça o tempo (ORI-08, Linha AC 6)
Proof: run unit | test model::tests::elapsed_restarts_when_the_state_changes ... ok

**C17** - Em `Terminou` o tempo conta até o cartão expirar (ORI-08, Linha AC 7)
Proof: run unit | test model::tests::done_time_counts_until_the_card_expires ... ok

**C18** - Sem branch nem modelo (ORI-09, Linha AC 8)
Proof: run unit | test model::tests::second_line_is_only_place_and_time ... ok

**C19** - Nome longo é cortado com `…` e o tempo fica inteiro (ORI-10, Linha AC 9)
Proof: walk - captura `origem-nome-longo`

**C20** - O cartão cabe em 340 px (ORI-10, Linha AC 10)
Proof: walk - captura `origem-nome-longo` em 340 px e o teste `--ignored` de largura no host

**C21** - `Terminou` compacto tem símbolo e segunda linha (ORI-11, Linha AC 11)
Proof: run unit | test model::tests::done_card_has_symbol_and_second_line ... ok

**C22** - O cartão de pedido tem símbolo e lugar (ORI-01, ORI-06, Linha AC 12)
Proof: run unit | test model::tests::request_card_has_symbol_and_place ... ok

**C23** - A resposta traz o `displayName` (ORI-07, Contrato AC 1)
Proof: run unit | test workspace_is_listed_from_the_orca_origin ... ok

**C24** - Vários eventos, uma consulta (ORI-07, ORINF-01, Contrato AC 2)
Proof: run unit | test several_events_query_orca_once ... ok

**C25** - Sem origem, nenhuma consulta e nenhum campo (ORI-07, Contrato AC 3)
Proof: run unit | test session_without_origin_has_no_workspace_and_no_query ... ok

**C26** - Falha deixa o campo ausente e não repete (ORI-07, Contrato AC 4)
Proof: run unit | test failed_lookup_leaves_the_field_absent_and_is_not_retried ... ok
Proof: run unit | test timed_out_lookup_leaves_the_field_absent_and_is_not_retried ... ok
Proof: run unit | test orca_worktree_query_timeout_is_five_seconds ... ok

**C27** - O hook não espera o CLI (ORI-07, Contrato AC 5)
Proof: run unit | test events_do_not_wait_for_the_orca_cli ... ok

**C28** - O stream publica o nome quando chega (ORI-07, Contrato AC 6)
Proof: run unit | test stream_publishes_the_workspace_when_it_arrives ... ok

**C29** - Worktree novo é consultado uma vez (ORI-07, Contrato AC 7)
Proof: run unit | test changed_worktree_is_queried_again ... ok

**C30** - Resposta sem `workspace` é aceita (ORI-07, Contrato AC 8)
Proof: run unit | test protocol::tests::sessions_json_without_workspace_still_parses ... ok

**C31** - O contrato ganha só `workspace` (ORINF-04, Contrato AC 9)
Proof: run unit | test protocol::tests::sessions_json_adds_only_the_workspace_field ... ok

**C32** - No máximo um tick por minuto com cartão (ORINF-02, Tempo AC 1)
Proof: run unit | test model::tests::clock_ticks_once_a_minute_with_a_visible_card ... ok

**C33** - Recolhido não há relógio (ORINF-02, Tempo AC 2)
Proof: run unit | test model::tests::clock_stops_when_collapsed ... ok

**C34** - Sem cartão não há relógio (ORINF-02, Tempo AC 3)
Proof: run unit | test model::tests::clock_stops_without_cards ... ok

**C35** - Integrações iguais não redesenham (ORINF-02, Tempo AC 4)
Proof: run unit | test model::tests::unchanged_integrations_ask_no_redraw ... ok
Proof: run unit | test ui::tests::unchanged_integrations_do_not_redraw_in_the_widget_loop ... ok

**C36** - A pílula continua como no v3, âmbar só com pendente (ORI-12, Pílula AC 1)
Proof: run unit | test model::tests::pill_is_amber_only_with_a_pending_request ... ok

**C37** - A pílula não muda com o agente (ORI-12, Pílula AC 2)
Proof: run unit | test model::tests::pill_does_not_change_with_the_agent ... ok

**C38** - Dez sessões de três agentes: ≤ 25 MB e ≤ 80 MB (ORINF-01, Memória AC 1)
Proof: walk - `measurements.md` traz a mediana de 5 rodadas e a comparação

**C39** - Mesmo projeto: sufixo mantido e um workspace em cada (ORI-07, Edge Cases)
Proof: run unit | test model::tests::same_project_sessions_keep_the_suffix_and_show_each_workspace ... ok

**C40** - `displayName` com controles é escapado (ORI-07, Edge Cases)
Proof: run unit | test workspace_name_is_escaped_like_the_session_name ... ok

**C41** - `displayName` é cortado em 120 caracteres visíveis (ORI-07, Edge Cases)
Proof: run unit | test workspace_name_is_capped_at_120_visible_chars ... ok

**C42** - `displayName` em branco é ausente (ORI-07, Edge Cases)
Proof: run unit | test blank_workspace_name_is_absent ... ok

**C43** - Resultado de sessão que saiu é descartado (ORI-07, Edge Cases)
Proof: run unit | test workspace_of_a_gone_session_is_discarded ... ok

**C44** - `agent` vazio é `claude` (ORI-04, Edge Cases)
Proof: run unit | test agents::tests::empty_agent_is_claude ... ok
Proof: run unit | test model::tests::empty_agent_card_label_is_claude_in_a_mixed_list ... ok

**C45** - O símbolo contrasta 3:1 ou mais com todas as faixas nos dois temas, sem mudar o desenho (ORINF-05, Símbolo AC 11; WCAG 1.4.11)
Proof: run unit | test agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes ... ok
Proof: run unit | test agents::tests::the_dark_band_variant_keeps_the_drawing ... ok
Proof: run unit | test agents::tests::every_surface_variant_decodes_in_both_themes ... ok
Proof: walk - `view::tests::the_request_band_uses_the_amber_surface_texture_in_the_dark_theme` em Xvfb (2026-12-26) e capturas escuras refeitas (`screens.md` round 2)

**C46** - Ctrl+C durante uma consulta travada ao CLI do Orca encerra em menos de 1 s, cancela a consulta e mata o grupo de processos do filho (ORINF-06, Contrato AC 10)
Proof: run unit | test ctrl_c_during_a_hung_orca_query_exits_under_one_second_and_kills_the_group ... ok
Proof: run unit | test focus::tests::a_cancelled_workspace_query_kills_the_process_group ... ok

**C47** - A consulta ao CLI do Orca não deixa filho em segundo plano no timeout nem no encerramento (ORINF-06, Contrato AC 11)
Proof: run unit | test focus::tests::a_workspace_query_past_its_limit_leaves_no_process_behind ... ok
Proof: run unit | test focus::tests::a_cancelled_workspace_query_kills_the_process_group ... ok

---

## Handoff

**Settled mid-build:** none
**Dispatched:** 2026-12-25, screens sub-agent round 1 (independent), `HEAD` f9d3aa5, returned PASS (0 differing rows); Verifier independente (rodada 1), `HEAD` f9d3aa5, returned FAIL (5 achados, fechados em 0652362); Verifier independente (rodada 2, fechamento), `HEAD` a874a24, returned FAIL (2 achados, fechados em e770140); screens sub-agent round 2 (independent), `HEAD` e770140, returned PASS (4 linhas `matches`)
**Walked:** parcial, na fase 2 (2026-12-25), em contêiner com Xvfb, sem a tela do dono. `--capture origem-*` (captures/): três formas distintas também em cinza, dois temas, 340 px, `origem-um-agente` sem nome em texto, `origem-nome-longo` corta nome e lugar e mantém o tempo. Widget ao vivo por 185 s: expandido, 3 linhas `widget: clock tick`, uma por minuto; recolhido, nenhuma. Validação final (2026-12-25, Xvfb, `view::tests` `--ignored`): `the_symbol_has_the_agent_name_as_label_and_tooltip` passou com Label acessível e dica iguais ao nome do agente; as quatro capturas foram julgadas por `screens.md` (round 1, todas `matches`) e o Verifier independente está em `verification.md`. A dica do símbolo com o ponteiro não foi conferida. Fechamento (2026-12-26, Xvfb no contêiner noble, sem tela do dono): `view::tests::the_symbol_has_the_agent_name_as_label_and_tooltip` passou conferindo o valor do Label acessível por `gtk_test_accessible_check_property`, `view::tests::the_request_band_uses_the_amber_surface_texture_in_the_dark_theme` passou, e as três capturas escuras foram refeitas no mesmo ambiente das originais (sem montar fontes do host), com o tile escuro só na faixa âmbar; `screens.md` round 2 julgou as quatro como `matches`.

**Review do PR 110 (delta 82d4089):** o wrapper `claude` do `dev/perf/measure.sh` passou a fazer `exec 3<&0` antes de `"$@" <&3 &`, porque no dash o stdin de um comando em segundo plano vira `/dev/null` e o hook perdia o payload; conferido com `printf hello | sh -c 'cat & wait'` (vazio) contra o wrapper com fd 3 (`hello`) e com `--runs 1 --sessions 10`: 10 sessões (claude=4, opencode=4, cursor=2; 3 rodando, 2 esperando, 3 terminou, 2 pede permissão; workspace=4), 2 pedidos pendentes. A medição curta ficou em RSS 64 860 KiB e Anonymous + Swap 16 168 KiB, dentro da faixa de `measurements.md`, que não mudou.

**Review do PR 110 (delta 0492964):** o wrapper `claude` do `dev/perf/measure.sh` agora mata o `sentinel hook` filho no `stop_sessions` (trap de TERM/INT no wrapper, em vez de deixar o filho órfão até o daemon morrer); conferido com `bash -n` e teste direto do wrapper (TERM no wrapper derruba o filho em menos de 1 s). `measurements.md` fica no binário de `b5853f6`; a delta não muda código compilado e o QA repete a medição no head final. Validação final da feature: `check_proofs.py`, Verifier independente e `screens.md`.

**Review do PR 110 (2026-12-25):** troca de tema conferida ao vivo em Xvfb, sem a variável `ADW_DEBUG_COLOR_SCHEME` da imagem: com `color-scheme` trocado por GSettings (claro, escuro, claro) e o widget aberto, o mesmo processo trocou a paleta e o SVG do símbolo. `view::tests::cards_with_long_names_stay_within_340_px` rodado em Xvfb: passou (`view::` `--ignored`: 6 de 6). A segunda linha usava `.dim-label` do libadwaita, que aplica opacidade 0,55 e ficava abaixo do token aprovado; passou para a classe `.second-line` (`Dim` opaco, pares `card subtitle and state` e `request card: place` de `palette::PAIRS`) e as capturas foram refeitas. O trecho de saída e os títulos de grupo seguem com `.dim-label`, como antes da feature.

**Fechamento da origem-sessao (2026-12-26, 5 pontos do Tech Lead):** (1) contraste: variantes `simbolo-<agente>-dark-band.svg` com tile escuro e glifo claro só na faixa âmbar do tema escuro; o teste `agents::tests::every_symbol_contrasts_with_every_surface_in_both_themes` cobre os dois temas, os quatro símbolos e as faixas card, solid, window e âmbar em 3:1 (mínimo medido 3,52:1), e `the_dark_band_variant_keeps_the_drawing` mantém o desenho. (2) Ctrl+C/SIGINT e SIGTERM durante consulta travada: `Cancel` em `Ctx` chega ao `spawn_blocking`, mata o grupo do filho e o daemon sai em 0,03 s; `tests/orca_query_shutdown.rs` e `focus::tests::a_cancelled_workspace_query_kills_the_process_group` provam. (3) filho em segundo plano da CLI do Orca: é nosso; `strace -f -e trace=process` do CLI real em `worktree show` e `worktree ps` mostra só `execve` da cadeia de shims até `orca-runtime` no mesmo PID e a saída, sem filho sobrevivente; o `sleep 60 &` dos testes é do CLI falso, então o grupo é morto no timeout e no encerramento (AD-068, emenda 2). (4) Verifier independente rodada 2 achou 2 falhas (valor do Label acessível em C7; `request_card` sobre `Surface::Amber`/captura escura em C45), fechadas em `e770140`; as três capturas escuras foram refeitas só com a troca do tile da faixa e `screens.md` round 2 passou. (5) README linha 99 descreve o cartão `Terminou` em duas linhas. `measurements.md` foi refeito no binário final depois do merge de `origin/main` `95e8da7` (merge commit `a0039f3`, HEAD de código `e054ca1`): Anonymous + Swap 16 224 KiB e RSS 65 268 KiB, dentro dos limites.

**Limite dos testes `#[ignore]`:** `dev/cargo test --workspace --all-targets` não executa os 16 testes `#[ignore]` (15 do widget que precisam de display — 3 em `tail_text`, 8 em `view`, 4 em `x11` — e 1 em `src/notifier/dbus.rs`). Em Xvfb no contêiner noble rodaram manualmente, neste fechamento, `view::tests::the_symbol_has_the_agent_name_as_label_and_tooltip` e `view::tests::the_request_band_uses_the_amber_surface_texture_in_the_dark_theme`; o histórico da fase registra ainda `cards_with_long_names_stay_within_340_px` e `the_second_line_is_not_faded`. Os demais `#[ignore]` continuam fora dos proofs automáticos.
