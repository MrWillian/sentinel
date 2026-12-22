# Redesign do widget (v3) Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/widget-redesign-v3/design.md`
**Status**: Draft - aguarda a aprovação da spec e das tarefas
**Approved**: 2026-12-18 - user: "aprovou a spec e as tasks do redesign v3" (passado pelo PM)
**Build**: `dev/cargo build --workspace --all-targets; dev/cargo clippy --workspace --all-targets -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets 2>&1`

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: none - strong defaults applied; `.github/workflows/ci.yml` roda build, clippy, fmt e testes; estilo de `widget/src/model.rs`, `widget/src/expiry.rs` e `widget/src/style_tests.rs` (`#[cfg(test)]`). Mesma matriz de `widget-ajustes`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras puras (`palette`, `pulse`, `model`, `capture` fixtures, `style.css` como texto) | unit | 1:1 com os critérios e casos de borda; todo contador, texto de pílula, layout de cartão, regra de pulso e razão de contraste passa por aqui | `widget/src/*.rs` (`#[cfg(test)]`) | `dev/cargo test --workspace --all-targets` |
| Ligação GTK (`view`, `ui`, `capture::run`) | none | O container não tem tela: captura (`--capture`) julgada contra as seis capturas e walk no desktop | `widget/src/` | build gate only |
| Spike, medidas, docs | none | Saída registrada em `.specs/features/widget-redesign-v3/` | `dev/perf/`, `docs/` | build gate only |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks com testes unitários | `dev/cargo test --workspace --lib --bins` |
| Full | Fim de fase | `dev/cargo test --workspace --all-targets` |
| Build | Tasks sem teste, fim de fase | `dev/cargo build --workspace --all-targets && dev/cargo clippy --workspace --all-targets -- -D warnings && dev/cargo fmt --all --check && dev/cargo test --workspace --all-targets` |

---

## Execution Plan

Um PR por fase, empilhados, quando o dono pedir. A T1 decide se as fases 2 a 4 existem: termina em `Decisão: seguir` ou `Decisão: voltar ao dono`, e só com `seguir` a T2 começa. Se o spike precisar da tela do dono, ele para e pede o OK.


### Phase 1: Spike (para e espera a decisão)

```
T1
```

### Phase 2: Identidade e pedido de permissão

```
T1 → T2 → T3 → T4 → T5 → T6 → T7
```

### Phase 3: Terminou compacto, contadores e pílula

```
T7 → T8 → T9 → T10 → T11 → T12 → T13
```

### Phase 4: Capturas, memória e documentação

```
T13 → T14 → T15 → T16 → T17
```

---

## Task Breakdown

### T1: Spike: memória, CPU e contraste

**What**: Medir no renderizador leve o custo de memória e CPU do brilho, dos gradientes e do pulso contra a meta da AD-032, conferir o contraste WCAG AA nos dois temas com o tema do sistema, e decidir `seguir` ou `voltar ao dono`.
**Where**: `.specs/features/widget-redesign-v3/spike.md`
**Depends on**: None
**Requirement**: V3NF-01, V3NF-02, V3NF-03

**Done when**:

- [ ] Protótipo descartável (fora do histórico: não entra no commit) com o brilho `0 0 22px`, os gradientes do mockup e o pulso nas abordagens A (`@keyframes` com `animation-delay` negativo) e B (passos), compilado em release
- [ ] Medido em `PERF_IMAGE=noble dev/perf/container.sh <widget> --runs 5 --renderer cairo --sessions 3` (display virtual) para a `main` e para o protótipo; Anonymous + Swap e RSS, mediana e mín–máx, contra 25 MB e 80 MB (AC 1 do spike)
- [ ] CPU ocioso depois dos pulsos e durante os 3 pulsos, na `main` e no protótipo, com `dev/perf/cpu.sh` no display virtual (AC 3)
- [ ] Tabela de contraste: cada par texto/fundo e elemento gráfico/fundo das seis capturas, nos dois temas, medido nos pixels do widget desenhado (`--capture` no protótipo) contra 4,5:1 e 3:1; o âmbar sobre o fundo claro (1,45:1 e 1,74:1 com os valores do mockup) tem linha própria (AC 4)
- [ ] Registrado: o GTK pula ou não a animação com `gtk-enable-animations` falso; o pulso sobrevive à reconstrução do cartão; qual técnica fica e o custo de cada uma (AC 6)
- [ ] Se o spike precisar do display real, da troca do tema do sistema ou do ponteiro do dono: o worker para e pede o OK ao coordenador antes, e só segue com a resposta (AC 7); sem essa necessidade, nada toca a tela do dono
- [ ] `spike.md` termina com uma linha `Decisão: seguir` ou `Decisão: voltar ao dono`; se for `voltar ao dono`, lista os números, os pares reprovados e as opções, e a feature para aqui (AC 2, 5, 8)
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(spec): spike of memory, cpu and contrast for the v3 widget`

---

### T2: Paleta e contraste

**What**: Módulo puro `palette` com a paleta clara e a escura (AD-049), `define_colors(theme)`, `contrast` e a tabela `PAIRS` com os testes de AA.
**Where**: `widget/src/palette.rs`
**Depends on**: T1
**Reuses**: `widget/src/style_tests.rs` (`colors_ok`)
**Requirement**: V3-01, V3NF-02

**Done when**:

- [ ] `spike.md` termina em `Decisão: seguir`; senão esta task não começa
- [ ] Testes `palette::tests::dark_and_light_values_match_the_mockup`, `palette::tests::every_text_pair_has_4_5_to_1_in_both_themes` e `palette::tests::every_graphic_pair_has_3_to_1_in_both_themes`
- [ ] Gate quick passa; 3 testes novos, nenhum removido

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): v3 palette with contrast checks`

---

### T3: CSS por nome de cor

**What**: Reescrever o `style.css` com o layout v3 e só nomes de cor (`@sentinel_*`), sem hex.
**Where**: `widget/src/style.css`
**Depends on**: T2
**Reuses**: `widget/src/style.css` atual
**Requirement**: V3-01, V3-04

**Done when**:

- [ ] Classes `.summary`, `.summary-chip`, `.summary-chip.attention`, `.request-band`, `.request-card.arriving`, `.session.done`, `.pill.hot`, `.pill-icon`; cartão do pedido com `border: 2px solid @sentinel_amber` e `box-shadow: 0 0 22px`
- [ ] Testes em `style_tests.rs`: `style_tests::style_css_has_no_hex_colors`, `style_tests::every_sentinel_color_in_style_css_is_defined_by_the_palette`, `style_tests::style_css_sets_no_font_family` e o `spacing_ok` de 4 px continua passando
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): v3 stylesheet on named palette colors`

---

### T4: Regra do pulso

**What**: Módulo puro `pulse` com `PULSES`, `PULSE_MS`, `TOTAL_MS` e `elapsed(arrived, now, animations)`.
**Where**: `widget/src/pulse.rs`
**Depends on**: T3
**Requirement**: V3-04, V3NF-03

**Done when**:

- [ ] Testes `pulse::tests::three_pulses_then_none`, `pulse::tests::elapsed_is_none_after_the_third_pulse`, `pulse::tests::no_pulse_when_animations_are_off` e `pulse::tests::clock_going_back_counts_as_zero`
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): pulse rule for a request that arrives`

---

### T5: Chegada do pedido no Model

**What**: O `Model` guarda `arrivals` só dos pedidos que chegam por evento `request` pendente depois do `snapshot` e põe `pulse_ms` no `RequestView` e no `PillView`; `view_with` recebe `animations`.
**Where**: `widget/src/model.rs`
**Depends on**: T4
**Requirement**: V3-04, V3NF-03

**Done when**:

- [ ] Testes `model::tests::a_request_that_arrives_by_event_pulses`, `model::tests::snapshot_requests_do_not_pulse`, `model::tests::a_redraw_keeps_the_pulse_elapsed`, `model::tests::a_replayed_request_keeps_its_first_arrival`, `model::tests::two_requests_pulse_once_each` e `model::tests::a_collapsed_pill_gets_the_pulse_of_the_newest_request`
- [ ] Os testes existentes de pedido (`model::tests::request_card_lines_buttons_and_order`, `model::tests::already_resolved_shows_for_two_seconds`) continuam passando
- [ ] Gate quick passa; conta de testes registrada no commit

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): keep the arrival of a request in the model`

---

### T6: Cartão do pedido com faixa

**What**: `request_card` com a faixa âmbar (`Pede permissão` e o tempo), o bloco mono e os três botões do mockup, e `.arriving` conforme `pulse_ms` pela técnica que o spike escolheu.
**Where**: `widget/src/view.rs`
**Depends on**: T5
**Requirement**: V3-04, V3-01

**Done when**:

- [ ] Cartão como em `.specs/features/widget-redesign-v3/captures/expandido-escuro.png` e `expandido-claro.png` (conferido na captura da T15)
- [ ] Botões `Aprovar ⏎`, `Negar Esc` e `Sempre` com o tooltip e o nome acessível da AD-019 e da AD-054
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): permission card with amber band and glow`

---

### T7: Tema, animações e repintura

**What**: `ui.rs` troca o provider da paleta em `connect_dark_notify`, lê `gtk-enable-animations`, repinta quando o ajuste muda e, na abordagem B, agenda o timeout único dos passos.
**Where**: `widget/src/ui.rs`
**Depends on**: T6
**Requirement**: V3-01, V3NF-03

**Done when**:

- [ ] `apply_theme(dark)` na abertura e a cada troca do tema do sistema, sem reiniciar
- [ ] Depois do terceiro pulso nenhum timer do pulso fica agendado
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): follow the system theme and animation setting`

---

### T8: Contadores no Model

**What**: `SummaryView` com `attention`, `running` e `ready`, os rótulos `precisam de você`/`precisa de você` e `terminaram`/`terminou`, e a saída do selo `count_text`.
**Where**: `widget/src/model.rs`
**Depends on**: T7
**Requirement**: V3-03

**Done when**:

- [ ] Testes `model::tests::summary_adds_pending_and_waiting_once_per_session`, `model::tests::summary_counts_running_and_ready`, `model::tests::summary_updates_on_state_change_expiry_dismiss_and_gone`, `model::tests::attention_label_is_singular_for_one`, `model::tests::ready_label_is_terminaram_and_singular_terminou`, `model::tests::zero_attention_is_not_highlighted` e `model::tests::summary_replaces_the_session_count_badge`
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): three summary counters in the model`

---

### T9: Cartão compacto de Terminou no Model

**What**: `SessionView.layout = CardLayout::Compact` para `terminou`, sem `excerpt` e sem `subtitle`; `Esperando você` e `Rodando` ficam como estão.
**Where**: `widget/src/model.rs`
**Depends on**: T8
**Requirement**: V3-02

**Done when**:

- [ ] Testes `model::tests::done_card_has_no_excerpt`, `model::tests::done_card_actions_are_open_and_dismiss`, `model::tests::waiting_card_keeps_the_output_layout` e `model::tests::running_card_is_unchanged`
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): compact layout for a finished session`

---

### T10: Pílula v3 no Model

**What**: `pill_view` sem `terminou`: escada que tira só `rodando`, `icon_only` quando só há terminadas e tom âmbar só com pedido pendente.
**Where**: `widget/src/model.rs`
**Depends on**: T9
**Requirement**: V3-05

**Done when**:

- [ ] Testes `model::tests::pill_does_not_count_finished`, `model::tests::pill_ladder_drops_only_running`, `model::tests::pill_with_only_finished_is_icon_only`, `model::tests::pill_without_a_session_says_nenhuma_sessao`, `model::tests::pill_is_amber_only_with_a_pending_request` e `model::tests::pill_text_fits_340_px_budget`
- [ ] Os testes antigos da pílula que esperavam `terminou` são trocados pelos novos (a AD-051 os substitui), sem apagar teste de outro comportamento
- [ ] O texto da pílula cabe em 340 px sem cortar dentro de uma parte; corte escada de rótulos conforme necessário.
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): pill without finished sessions`

---

### T11: Cabeçalho e contadores na tela

**What**: `view.rs` desenha o cabeçalho (ícone de 34 px, título, ponto de conexão, alfinete, recolher, fechar) e a linha dos três contadores.
**Where**: `widget/src/view.rs`
**Depends on**: T10
**Requirement**: V3-03, V3-01

**Done when**:

- [ ] Cabeçalho e contadores como em `.specs/features/widget-redesign-v3/captures/expandido-escuro.png` e `expandido-claro.png` (conferido na captura da T15)
- [ ] O ícone vem do mesmo texture de `app_icon()`, sem alteração (AD-026)
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): v3 header and summary counters`

---

### T12: Cartão de Terminou numa linha

**What**: `done_card` numa linha: estado, nome cortado com `…`, `Abrir` e `×`.
**Where**: `widget/src/view.rs`
**Depends on**: T11
**Requirement**: V3-02

**Done when**:

- [ ] Cartão como as três últimas linhas de `.specs/features/widget-redesign-v3/captures/expandido-escuro.png` (conferido na captura da T15)
- [ ] `Abrir` chama `open` e `×` chama `dismiss` pelas mesmas rotas de hoje; tooltip e nome acessível `Abrir sessão` e `Dispensar`
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): one-line finished session card`

---

### T13: Pílula com o ícone na tela

**What**: `build_pill` com o ícone, o texto, o âmbar com pedido pendente, o pulso e o caso só com o ícone.
**Where**: `widget/src/view.rs`
**Depends on**: T12
**Requirement**: V3-05, V3-04

**Done when**:

- [ ] Pílulas como em `.specs/features/widget-redesign-v3/captures/pilula-pendente-escuro.png` e `pilula-tranquila-escuro.png`, e as versões claras (conferido na captura da T15)
- [ ] Pílula só com o ícone tem nome acessível `Sentinel`
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `feat(widget): pill with the app icon`

---

### T14: Estados de captura v3

**What**: `--capture` com os seis estados `v3-*` e o tamanho de cada PNG de `captures/`.
**Where**: `widget/src/capture.rs`
**Depends on**: T13
**Requirement**: V3-01

**Done when**:

- [ ] Teste `capture::tests::v3_fixtures_exist_with_the_capture_sizes`
- [ ] No host, `sentinel-widget --capture v3-expandido-escuro /tmp/x.png` grava o PNG e sai 0 sem daemon
- [ ] Gate quick passa

**Tests**: unit
**Gate**: quick
**Commit**: `feat(widget): v3 states for --capture`

---

### T15: Capturas rodando

**What**: Rodar `--capture` para os seis estados e salvar `captures/<capture>.running.png` no tamanho da captura.
**Where**: `.specs/features/widget-redesign-v3/captures/expandido-escuro.running.png`
**Depends on**: T14
**Requirement**: V3-01, V3-02, V3-03, V3-04, V3-05

**Done when**:

- [ ] Seis PNGs gerados pelo `--capture`: `expandido-escuro`, `expandido-claro`, `pilula-pendente-escuro`, `pilula-pendente-claro`, `pilula-tranquila-escuro` e `pilula-tranquila-claro`, cada um com o tamanho exato da captura de mesmo nome
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(verify): running captures of the v3 widget`

---

### T16: Memória do widget construído

**What**: Medir o release com `dev/perf/measure.sh` e o CPU com `cpu.sh` e registrar contra a AD-032.
**Where**: `.specs/features/widget-redesign-v3/measurements.md`
**Depends on**: T15
**Requirement**: V3NF-01, V3NF-03

**Done when**:

- [ ] Modo leve, 340 × 620, 3 sessões, com um pedido pendente e sessões em `Terminou`: Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB, mediana e mín–máx
- [ ] CPU ocioso dentro da faixa mín–máx da `main`, medido no display virtual
- [ ] Remedição de CPU com mais rodadas para confirmar valor acima da faixa da main.
- [ ] Se passar da meta: a feature para e volta ao dono com os números
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(perf): memory and cpu of the v3 widget`

---

### T17: Documentação do widget

**What**: Atualizar `docs/widget.md`: paleta, contadores, cartão de `Terminou`, pílula, pulso e as AD-049 a AD-054.
**Where**: `docs/widget.md`
**Depends on**: T16
**Requirement**: V3-01, V3-02, V3-03, V3-04, V3-05

**Done when**:

- [ ] Trechos sobre o visual, o cartão, a pílula e o `--capture` reescritos; a AD-036 e a AD-040 citadas como parcialmente substituídas
- [ ] A seção `Abrir sessão e Dispensar` não é tocada (é da feature abrir-origem)
- [ ] Gate build passa

**Tests**: none
**Gate**: build
**Commit**: `docs(widget): describe the v3 redesign`

---

## Checks

Os nomes dos testes são os que a task correspondente cria; a linha que o teste imprime é `test <nome> ... ok`, a do `cargo test`. Os proofs `browser` usam os PNG da T15; os `walk` ficam registrados no `## Handoff`.

**C1** - `spike.md` traz, no modo leve em 340 × 620 com 3 sessões, a mediana de 5 rodadas de Anonymous + Swap e de RSS da `main` e do protótipo (V3NF-01, AC 1 do spike)
Proof: walk - abrir `spike.md`: duas linhas de tabela com mediana e mín–máx, `--runs 5`

**C2** - Se o protótipo passa de 25 MB ou 80 MB, `spike.md` termina em `Decisão: voltar ao dono` e nada depois da T1 começa (V3NF-01, AC 2 do spike)
Proof: walk - `spike.md` traz a comparação com 25 MB e 80 MB e a linha de decisão coerente com ela

**C3** - `spike.md` traz o CPU ocioso e durante os 3 pulsos, e o ocioso do protótipo cabe na faixa da `main` (V3NF-01, AC 3 do spike)
Proof: walk - `spike.md` traz os dois CPUs da `main` e do protótipo

**C4** - `spike.md` lista cada par e a razão medida contra 4,5:1 e 3:1, nos dois temas (V3NF-02, AC 4 do spike)
Proof: walk - `spike.md` traz a tabela de pares com a razão e o limite de cada um

**C5** - Par abaixo do limite leva a `Decisão: voltar ao dono` com os pares e as opções (V3NF-02, AC 5 do spike)
Proof: walk - `spike.md` lista os pares reprovados, ou diz que nenhum reprovou, e a decisão bate

**C6** - `spike.md` registra `gtk-enable-animations`, a reconstrução do cartão e a técnica escolhida com o custo (V3NF-01, V3NF-03, AC 6 do spike)
Proof: walk - `spike.md` responde as três perguntas com o número de cada técnica

**C7** - O spike só usa a tela do dono depois do OK (V3NF-01, AC 7 do spike)
Proof: walk - o histórico do task do spike mostra o pedido de OK antes de qualquer uso do display real, ou diz que só usou o display virtual

**C8** - `spike.md` termina com exatamente uma linha `Decisão: seguir` ou `Decisão: voltar ao dono` (V3NF-01, AC 8 do spike)
Proof: `test "$(grep -c '^Decisão: \(seguir\|voltar ao dono\)$' .specs/features/widget-redesign-v3/spike.md)" = 1`

**C9** - A janela expandida no tema escuro é a de `captures/expandido-escuro.png` (V3-01, V3-04, AC 1 da Identidade)
Proof: browser captures/expandido-escuro.running.png

**C10** - A janela expandida no tema claro é a de `captures/expandido-claro.png` (V3-01, V3-04, AC 2 da Identidade)
Proof: browser captures/expandido-claro.running.png

**C11** - As cores são as do mockup nos dois temas (V3-01, AC 3 da Identidade, AD-049)
Proof: run unit | test palette::tests::dark_and_light_values_match_the_mockup ... ok

**C12** - Trocar o tema do sistema troca a paleta na hora (V3-01, AC 4 da Identidade)
Proof: walk - com o widget aberto, trocar o tema do sistema de claro para escuro e voltar: a paleta troca sem reiniciar

**C13** - O ícone do app é o desenho do dono, sem alteração, no cabeçalho com 34 px (V3-01, AC 5 da Identidade, AD-026)
Proof: `cmp docs/assets/icone-sentinel.svg widget/assets/sentinel.svg`

**C14** - O `style.css` não define fonte: o widget usa a do sistema (V3-01, AC 6 da Identidade, AD-040)
Proof: run unit | test style_tests::style_css_sets_no_font_family ... ok

**C15** - O pedido pendente tem a faixa âmbar com `Pede permissão` e o tempo, o nome, o bloco mono, a borda e o brilho (V3-04, AC 7 da Identidade)
Proof: browser captures/expandido-escuro.running.png

**C16** - Um pedido que chega por evento pulsa 3 vezes de 0,8 s e depois fica parado (V3-04, AC 8 da Identidade)
Proof: run unit | test pulse::tests::three_pulses_then_none ... ok

**C17** - Redesenhar não recomeça o pulso de um pedido que já pulsou (V3-04, AC 9 da Identidade)
Proof: run unit | test model::tests::a_redraw_keeps_the_pulse_elapsed ... ok

**C18** - Com `gtk-enable-animations` falso o pedido aparece sem pulso (V3NF-03, AC 10 da Identidade)
Proof: run unit | test pulse::tests::no_pulse_when_animations_are_off ... ok

**C19** - Depois do terceiro pulso não sobra animação nem timer (V3NF-03, AC 11 da Identidade)
Proof: run unit | test pulse::tests::elapsed_is_none_after_the_third_pulse ... ok

**C20** - Os botões `Aprovar`, `Negar` e `Sempre`, os atalhos e o `Já resolvido` ficam como estão (V3-04, AC 12 da Identidade)
Proof: run unit | test model::tests::request_card_lines_buttons_and_order ... ok; run unit | test model::tests::already_resolved_shows_for_two_seconds ... ok

**C21** - Todo par texto/fundo chega a 4,5:1 e todo elemento gráfico a 3:1 nos dois temas (V3NF-02, AC 13 da Identidade)
Proof: run unit | test palette::tests::every_text_pair_has_4_5_to_1_in_both_themes ... ok; run unit | test palette::tests::every_graphic_pair_has_3_to_1_in_both_themes ... ok

**C22** - O cartão de `Terminou` é uma linha com estado, nome, `Abrir` e `×`, como nas capturas (V3-02, AC 1 de Terminou)
Proof: browser captures/expandido-claro.running.png

**C23** - O cartão de `Terminou` não mostra o trecho da saída (V3-02, AC 2 de Terminou, AD-050)
Proof: run unit | test model::tests::done_card_has_no_excerpt ... ok

**C24** - `Abrir` no cartão de `Terminou` chama `open` como hoje (V3-02, AC 3 de Terminou)
Proof: run unit | test model::tests::done_card_actions_are_open_and_dismiss ... ok

**C25** - `×` no cartão de `Terminou` chama `dismiss` como hoje (V3-02, AC 4 de Terminou)
Proof: walk - clicar em `×` numa sessão terminada tira a sessão da lista

**C26** - Nome longo é cortado com `…` e `Abrir` e `×` ficam inteiros, sem alargar a janela (V3-02, AC 5 de Terminou)
Proof: walk - uma sessão terminada com nome de 80 caracteres mostra `…`, `Abrir` e `×` inteiros e a janela segue com 340 px

**C27** - Tooltip e nome acessível `Abrir sessão` e `Dispensar` continuam (AD-019, AC 6 de Terminou)
Proof: run unit | test model::tests::done_card_actions_are_open_and_dismiss ... ok

**C28** - O cartão de `Esperando você` fica com `Abrir` embaixo, sem `×` e com a saída em duas linhas (AJU-01, AJU-02, AC 7 de Terminou)
Proof: run unit | test model::tests::waiting_card_keeps_the_output_layout ... ok

**C29** - A expiração de `Terminou` em 2 minutos continua (AD-043, AC 8 de Terminou)
Proof: run unit | test expiry::tests::a_finished_session_expires_after_120_seconds_expanded ... ok

**C30** - A sessão em `Rodando` é a linha `danio` das capturas (V3-01, AC 9 de Terminou)
Proof: browser captures/expandido-escuro.running.png

**C31** - Três contadores abaixo do cabeçalho, o âmbar, `rodando` e `terminaram`, como nas capturas (V3-03, AC 1 dos Contadores)
Proof: browser captures/expandido-escuro.running.png

**C32** - O contador âmbar soma `Pede permissão` e `Esperando você`, uma vez por sessão (V3-03, AC 2 dos Contadores, AD-052)
Proof: run unit | test model::tests::summary_adds_pending_and_waiting_once_per_session ... ok

**C33** - `rodando` e `terminaram` contam `Rodando` e `Terminou` na lista (V3-03, AC 3 dos Contadores)
Proof: run unit | test model::tests::summary_counts_running_and_ready ... ok

**C34** - Os contadores se atualizam com mudança de estado, expiração, dispensa e saída (V3-03, AC 4 dos Contadores)
Proof: run unit | test model::tests::summary_updates_on_state_change_expiry_dismiss_and_gone ... ok

**C35** - O rótulo âmbar é `precisam de você`, e `precisa de você` com 1 (V3-03, AC 5 dos Contadores)
Proof: run unit | test model::tests::attention_label_is_singular_for_one ... ok

**C36** - Com o âmbar em 0 ele fica neutro e mostra `0` (V3-03, AC 6 dos Contadores)
Proof: run unit | test model::tests::zero_attention_is_not_highlighted ... ok

**C37** - Os contadores substituem o selo `N sessões` (V3-03, AC 7 dos Contadores, AD-052)
Proof: run unit | test model::tests::summary_replaces_the_session_count_badge ... ok

**C38** - A pílula âmbar com pedido pendente é a de `captures/pilula-pendente-escuro.png` e `pilula-pendente-claro.png` (V3-05, AC 1 da Pílula)
Proof: browser captures/pilula-pendente-escuro.running.png

**C39** - A pílula neutra com sessão rodando é a de `captures/pilula-tranquila-escuro.png` e `pilula-tranquila-claro.png` (V3-05, AC 2 da Pílula)
Proof: browser captures/pilula-tranquila-escuro.running.png

**C40** - A pílula não conta `Terminou` (V3-05, AC 3 da Pílula, AD-051)
Proof: run unit | test model::tests::pill_does_not_count_finished ... ok

**C41** - Sem caber em 340 px a pílula tira só `rodando` e põe o texto completo no tooltip (V3-05, AC 4 da Pílula)
Proof: run unit | test model::tests::pill_ladder_drops_only_running ... ok

**C42** - Só com terminadas a pílula mostra só o ícone (V3-05, AC 5 da Pílula)
Proof: run unit | test model::tests::pill_with_only_finished_is_icon_only ... ok

**C43** - Sem sessão visível a pílula diz `Nenhuma sessão` (AD-036, AC 6 da Pílula)
Proof: run unit | test model::tests::pill_without_a_session_says_nenhuma_sessao ... ok

**C44** - Um pedido que chega com o widget recolhido faz a pílula pulsar 3 vezes e parar (V3-04, V3NF-03, AC 7 da Pílula)
Proof: run unit | test model::tests::a_collapsed_pill_gets_the_pulse_of_the_newest_request ... ok

**C45** - Clicar na pílula expande, e o alfinete e o arraste ficam como hoje (V3-05, AC 8 da Pílula)
Proof: walk - com o widget recolhido, clicar na pílula expande; com o alfinete ligado ela não arrasta

**C46** - A pílula só é âmbar com pedido pendente (V3-05, AC 9 da Pílula)
Proof: run unit | test model::tests::pill_is_amber_only_with_a_pending_request ... ok

**C47** - No modo leve em 340 × 620 e com 3 sessões, Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB (V3NF-01, AC 1 da Memória)
Proof: walk - `measurements.md` traz a tabela de `dev/perf/measure.sh` do release dentro da meta

**C48** - O CPU ocioso fica dentro da faixa da `main` (V3NF-03, AC 2 da Memória)
Proof: walk - `measurements.md` traz o CPU ocioso do release e o da `main`

**C49** - `--capture` grava cada estado `v3-*` no tamanho da captura (AD-025, AC 1 da Documentação)
Proof: run unit | test capture::tests::v3_fixtures_exist_with_the_capture_sizes ... ok

**C50** - `docs/widget.md` descreve a paleta, os contadores, o cartão, a pílula, o pulso e as AD-049 a AD-054 (AC 2 da Documentação)
Proof: `grep -q 'AD-054' docs/widget.md && grep -q 'precisam de você' docs/widget.md`

**C51** - O rótulo das terminadas é `terminaram`, e `terminou` com 1 (V3-03, AC 5 dos Contadores, AD-052)
Proof: run unit | test model::tests::ready_label_is_terminaram_and_singular_terminou ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4

Phase 1:  T1
Phase 2:  T1 → T2 ------→ T3 ------→ T4 ------→ T5 ------→ T6 ------→ T7
Phase 3:  T8 ------→ T9 ------→ T10 ------→ T11 ------→ T12 ------→ T13
Phase 4:  T14 ------→ T15 ------→ T16 ------→ T17
```

Execução estritamente sequencial; a T1 é o portão: com `Decisão: voltar ao dono` nada depois dela roda.
