# Uso do widget por teclado e clique Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/widget-uso-060/design.md`
**Status**: Approved
**Approved**: 2026-12-31 - user: "Aprovo; você mergeia depois da tag"

A citação acima é do dono e cobre só a aprovação original do PR 129 (spec, design e tasks até a T11). T12 e T13 não estão nela: entraram depois, em 2027-01-01, a partir do review do PR 130, e foram aprovadas pelo Tech Lead.
**Build**: `dev/cargo build --workspace --all-targets --locked; dev/cargo clippy --workspace --all-targets --locked -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets --locked`
**Run janela**: `sh dev/window-tests.sh`

Pré-requisito: `dev/window-tests.sh` na `main`. O script é a T1 da spec `ajustes-060` (PR 131); sem ele o `**Run janela**` não roda. D1 a D7 estão confirmadas pelo dono.

---

## Test Coverage Matrix

> Gerada do código e do CI. Guias: `README.md` (seção Development) e `.github/workflows/`. Testes de janela são `#[ignore]` e rodam só sob Xvfb.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Regras e modelo do widget, daemon | unit | Um teste por critério e por borda | `widget/src/**`, `src/**`, `tests/**` | run unit |
| Janela do widget | integration | Um teste de janela por critério | `widget/src/ui.rs`, `widget/src/view.rs` | run janela |
| Documentação | none | Só o build | `README.md`, `docs/**` | - |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | Tasks só com teste de unidade | run unit |
| Full | Tasks de janela | run unit e run janela |
| Build | Daemon e documentação | Build, run unit e `sh dev/frozen-suite.sh` |

---

## Execution Plan

### Phase 1: Teclado

```
T1 → T2 → T3 → T4
```

### Phase 2: Clique, foco e textos

```
T5
T1 → T11
T11 → T6
T2 → T6
T4 → T6
T6 → T12
T13
T7 → T8
T9
```

### Phase 3: Documentação

```
T4 → T10
T5 → T10
T6 → T10
T8 → T10
T9 → T10
```

---

## Task Breakdown

### T1: Distinguir a tecla presumida no ganho de foco

**What**: `HeldKeys::press` devolve nova, presumida ou repetição; só a nova decide
**Where**: `widget/src/guard.rs`
**Depends on**: None
**Requirement**: WUSO-01

**Done when**:

- [x] Testes cobrem os três resultados e a liberação da tecla
- [x] `guard::tests` passa sem afrouxar nenhuma asserção de aprovação

**Tests**: unit
**Gate**: quick
**Status**: Implemented

### T2: Mostrar o sinal de aperto ignorado

**What**: Sinal de D1 na faixa do cartão, com prazo de 1500 ms, mantido no redesenho e sem mudar o tamanho (classe nova em `style.css`)
**Where**: `widget/src/ui.rs`
**Depends on**: T1
**Requirement**: WUSO-01

**Done when**:

- [x] C1 a C6 têm teste de janela
- [x] Pedido que sai e pílula recolhida descartam o sinal

**Tests**: integration
**Gate**: full
**Status**: Implemented

### T3: Levar a lista até o botão mesmo em movimento

**What**: Reproduzir em teste o Enter logo depois da roda, confirmar a causa e manter a rolagem até o botão ficar visível; mostrar o sinal
**Where**: `widget/src/ui.rs`
**Depends on**: T2
**Requirement**: WUSO-02

**Done when**:

- [x] O teste falha antes da correção
- [x] C7 a C10, C32 e C33 têm teste de janela
- [x] Cada movimentação até o botão reinicia a espera

**Tests**: integration
**Gate**: full
**Status**: Implemented

### T4: Manter o cartão visível pelas setas

**What**: Seta na ponta da lista, ou com a lista em movimento, rola até o cartão selecionado; seta sem seleção escolhe o primeiro pedido da ordem, com a escolha no modelo
**Where**: `widget/src/ui.rs`
**Depends on**: T3
**Requirement**: WUSO-03

**Done when**:

- [x] C11, C12 e C34 têm teste de janela
- [x] `no_action_without_visible_selection` passa sem mudança

**Tests**: integration
**Gate**: full
**Status**: Implemented

### T5: Selecionar pelo clique durante o redesenho

**What**: Resolver o aperto no corpo do cartão pela posição na tela anterior enquanto o layout novo não existe
**Where**: `widget/src/ui.rs`
**Depends on**: None
**Requirement**: WUSO-04

**Done when**:

- [ ] O teste falha antes da correção
- [ ] C13 a C15 têm teste de janela

**Tests**: integration
**Gate**: full

### T6: Abrir no primeiro pedido

**What**: Selecionar e focar o primeiro cartão de pedido, não confirmado, na abertura e ao expandir a pílula, no máximo uma vez em cada, sem rolar nem ativar a janela; aplicar a regra de confirmação da T11; sem pedido, manter a janela sem foco, como o PR 130 já deixa
**Where**: `widget/src/ui.rs`
**Depends on**: T2, T4, T11
**Requirement**: WUSO-05

**Done when**:

- [ ] C16 a C18, C24 a C31 e C35 a C43 têm teste de janela
- [ ] O teste de C24 prova que o Enter logo após abrir não aprova
- [ ] Os testes antigos de teclado sem seleção passam sem mudança

**Tests**: integration
**Gate**: full

### T7: Modelar alcance e estado só no terminal

**What**: Campos do cartão para o texto de D4, D5 e D6; antes, medir no opencode o alcance do `always`
**Where**: `widget/src/model.rs`
**Depends on**: None
**Requirement**: WUSO-06

**Done when**:

- [ ] A medição roda com HOME e configuração do opencode temporários, sem ler nem copiar a configuração do usuário da máquina
- [ ] Nenhum teste existente muda além de campo novo em literal
- [ ] Resultado da medição anotado no Handoff; sem confirmação, sem linha no opencode

**Tests**: unit
**Gate**: quick

### T8: Desenhar as linhas novas do cartão

**What**: Linha de alcance abaixo dos botões e linha de D6 no lugar deles
**Where**: `widget/src/view.rs`
**Depends on**: T7
**Requirement**: WUSO-06

**Done when**:

- [ ] C19 a C21 têm teste de janela

**Tests**: integration
**Gate**: full

### T9: Enviar o motivo conforme a origem

**What**: Negar do widget envia o texto de D7; exceção fechada em `dev/frozen-suite.sh` só para `tests/widget_audit.rs:concurrent_decisions_one_wins`; `tests/permission_flow.rs:long_command_denies_by_notification_and_post_and_refuses_approval` (posterior à base) é atualizada direto; a constante `DENY_REASON` fica
**Where**: `src/daemon/permission.rs`
**Depends on**: None
**Requirement**: WUSO-06

**Done when**:

- [ ] C22 e C23 têm teste
- [ ] `sh dev/frozen-suite.sh` passa

**Tests**: unit
**Gate**: build

### T10: Documentar o uso por teclado, clique e os textos

**What**: Atualizar `README.md` e `docs/widget.md` com o sinal, a rolagem e a espera, o foco inicial com o aperto de confirmação, as setas e os três textos aprovados
**Where**: `docs/widget.md`
**Depends on**: T4, T5, T6, T8, T9
**Requirement**: WUSO-01 a WUSO-06

**Done when**:

- [ ] `README.md` e `docs/widget.md` descrevem o comportamento implementado
- [ ] Nada é descrito que não esteja no código

**Tests**: none
**Gate**: build

### T11: Regra de confirmação da seleção

**What**: Função pura que, dada a seleção não confirmada e o tipo do aperto, manda confirmar, deixar as regras decidirem ou ignorar; a tecla que confirmou não decide até ser solta
**Where**: `widget/src/guard.rs`
**Depends on**: T1
**Requirement**: WUSO-05

**Done when**:

- [ ] C44 a C49 têm teste de unidade
- [ ] Nenhuma asserção de aprovação existente afrouxa

**Tests**: unit
**Gate**: quick

### T12: Fixar por teste o foco na abertura e no redesenho

**What**: Testes de janela para a abertura sem pedido, a chegada da primeira lista e o foco em controle desconhecido; comentário ou `debug_assert` de que o nome de cada controle é único
**Where**: `widget/src/ui.rs`
**Depends on**: T6
**Requirement**: WUSO-05

**Done when**:

- [ ] C50 e C51 têm teste de janela
- [ ] Nome de controle único está registrado em comentário ou `debug_assert` onde os controles são coletados

**Tests**: integration
**Gate**: full

### T13: Alinhar o texto da AD-073

**What**: Dizer na AD-073 que o botão do pedido volta a ter o foco depois do redesenho com a seleção mantida, e que o foco inicial do GTK é retirado ao abrir
**Where**: `.specs/STATE.md`
**Depends on**: None
**Requirement**: WUSO-05

**Done when**:

- [ ] A AD-073 descreve os dois comportamentos como o código os faz, sem mudar as demais regras

**Tests**: none
**Gate**: build

---

## Checks

**C1** - Tecla presumida presa no ganho de foco: o aperto que aprovaria mostra o sinal (WUSO-01, AC 1)
Proof: run janela | signal_on_presumed_key ... ok

**C2** - Aperto com foco há menos de 500 ms mostra o sinal (WUSO-01, AC 2)
Proof: run janela | signal_inside_focus_wait ... ok

**C3** - Com o sinal na tela, retângulo de todos os cartões igual ao de antes (WUSO-01, AC 3)
Proof: run janela | signal_keeps_card_rects ... ok

**C4** - Redesenho antes de 1500 ms mantém o sinal no mesmo pedido (WUSO-01, AC 4)
Proof: run janela | signal_survives_redraw ... ok

**C5** - Aos 1500 ms, ou no aperto aceito, o sinal sai (WUSO-01, AC 5)
Proof: run janela | signal_clears ... ok

**C6** - Com o sinal ativo, Enter aos 499 ms do cartão não aprova e aos 500 ms aprova (WUSO-01, AC 6)
Proof: run janela | signal_does_not_change_approval ... ok

**C7** - Enter com a lista em movimento deixa o botão Aprovar inteiro visível em 500 ms (WUSO-02, AC 1)
Proof: run janela | enter_during_wheel_reaches_button ... ok

**C8** - Botão focado fora da área, lista em movimento: fica inteiro visível em 500 ms (WUSO-02, AC 2)
Proof: run janela | focused_button_during_wheel ... ok

**C9** - Aperto que só rolou não envia decisão e mostra o sinal (WUSO-02, AC 3 e 4)
Proof: run janela | scroll_only_press_decides_nothing ... ok

**C10** - Roda nova depois do aperto não é desfeita (WUSO-02, AC 5)
Proof: run janela | new_wheel_cancels_reposition ... ok

**C11** - Seta que muda a seleção deixa o cartão visível, ou o topo dele se for mais alto (WUSO-03, AC 1)
Proof: run janela | arrow_shows_selected_card ... ok

**C12** - Seta na ponta, ou com a lista em movimento, traz o cartão de volta sem mudar a seleção (WUSO-03, AC 2 e 3)
Proof: run janela | arrow_at_end_scrolls_back ... ok

**C13** - Aperto no corpo antes do layout novo seleciona o pedido que estava na tela (WUSO-04, AC 1)
Proof: run janela | press_before_layout_selects_seen_card ... ok

**C14** - Se esse pedido saiu, nada é selecionado (WUSO-04, AC 2)
Proof: run janela | press_before_layout_on_gone_card ... ok

**C15** - Aperto nesse intervalo não envia decisão (WUSO-04, AC 3)
Proof: run janela | press_before_layout_decides_nothing ... ok

**C16** - Widget aberto expandido com pedido na primeira lista: o primeiro cartão fica selecionado e focado (WUSO-05, AC 1)
Proof: run janela | opens_on_first_request ... ok

**C17** - Expandir a pílula seleciona e foca o primeiro cartão de pedido (WUSO-05, AC 2)
Proof: run janela | expand_selects_first_request ... ok

**C18** - Abrir ou expandir sem pedido não foca nada e o primeiro Tab foca o alfinete (WUSO-05, AC 4)
Proof: run janela | no_request_no_focus_tab_pin ... ok

**C19** - Cartão do Claude com Sempre mostra o texto de D4 (WUSO-06, AC 1)
Proof: run janela | claude_card_shows_always_scope ... ok

**C20** - Com o alcance confirmado na T7, o cartão do opencode mostra `Sempre: vale neste projeto`; sem confirmação, nenhuma linha (WUSO-06, AC 2)
Proof: run janela | opencode_card_scope ... ok

**C21** - `can_decide` falso fora de observação mostra o texto de D6 sem botões (WUSO-06, AC 3)
Proof: run janela | undecidable_card_shows_terminal_line ... ok

**C22** - Negar pela rota do widget devolve o motivo de D7 (WUSO-06, AC 4)
Proof: run unit | widget_deny_sends_widget_reason ... ok

**C23** - Negar pela notificação devolve `Negado pelo usuário na notificação` (WUSO-06, AC 5)
Proof: run unit | notification_deny_keeps_reason ... ok

**C24** - Enter logo após abrir, antes dos 500 ms do cartão, não aprova (WUSO-05, AC 5)
Proof: run janela | enter_right_after_open_does_not_approve ... ok

**C25** - Enter antes dos 500 ms do ganho de foco não aprova (WUSO-05, AC 6)
Proof: run janela | initial_card_waits_focus ... ok

**C26** - Botão Aprovar do cartão inicial fora da área: Enter não aprova (WUSO-05, AC 7)
Proof: run janela | initial_card_hidden_button ... ok

**C27** - Tecla presa desde antes de abrir, e repetição, nunca aprovam o cartão inicial (WUSO-05, AC 8)
Proof: run janela | held_key_never_approves_initial_card ... ok

**C28** - Passadas as esperas, e com a seleção confirmada, só um novo aperto aprova (WUSO-05, AC 9)
Proof: run janela | new_press_approves_initial_card ... ok

**C29** - Selecionar o cartão inicial não muda a rolagem nem ativa a janela (WUSO-05, AC 3)
Proof: run janela | initial_focus_no_scroll_no_activation ... ok

**C30** - Pedido que chega com a janela sem foco não a ativa (WUSO-05, AC 10)
Proof: run janela | arrival_does_not_activate ... ok

**C31** - Pedido que chega depois da primeira lista não muda a seleção; com dois ou mais na primeira, vale o primeiro da ordem (WUSO-05, AC 11)
Proof: run janela | later_arrival_keeps_selection ... ok

**C32** - Enter aos 499 ms da última movimentação até o botão não aprova; um novo aos 500 ms aprova (WUSO-02, AC 6)
Proof: run janela | enter_waits_from_last_move ... ok

**C33** - Clique em Aprovar aos 499 ms da última movimentação não aprova; aos 500 ms aprova (WUSO-02, AC 6)
Proof: run janela | click_waits_from_last_move ... ok

**C34** - Seta sem seleção seleciona e mostra o primeiro da ordem, confirmado, sem decidir (WUSO-03, AC 4)
Proof: run janela | arrow_without_selection_picks_first ... ok

**C35** - Na abertura, o primeiro Enter mostra o sinal, confirma e não decide; o novo aperto após as esperas aprova (WUSO-05, AC 12 e 16)
Proof: run janela | first_enter_after_open_confirms ... ok

**C36** - Na expansão, o primeiro Enter mostra o sinal, confirma e não decide (WUSO-05, AC 12)
Proof: run janela | first_enter_after_expand_confirms ... ok

**C37** - Na abertura, o primeiro Esc mostra o sinal, confirma e não nega; o novo Esc nega (WUSO-05, AC 13 e 16)
Proof: run janela | first_escape_after_open_confirms ... ok

**C38** - Na expansão, o primeiro Esc mostra o sinal, confirma e não nega (WUSO-05, AC 13)
Proof: run janela | first_escape_after_expand_confirms ... ok

**C39** - Esc de confirmação com o cartão fora da área rola até ele (WUSO-05, AC 14)
Proof: run janela | confirming_escape_shows_card ... ok

**C40** - No ganho de foco sem consulta ao teclado, o Enter ignorado confirma e o seguinte aprova após as esperas (WUSO-05, AC 17)
Proof: run janela | ignored_focus_enter_confirms ... ok

**C41** - Clique no cartão e seta confirmam a seleção (WUSO-05, AC 18)
Proof: run janela | click_and_arrow_confirm ... ok

**C42** - Clique e botão focado por Tab agem como no PR 127 com a seleção não confirmada (WUSO-05, AC 19)
Proof: run janela | buttons_unchanged_while_unconfirmed ... ok

**C43** - Snapshot novo limpa a seleção e a automática não se repete; uma por abertura e uma por expansão (WUSO-05, AC 20 e 21)
Proof: run janela | reconnect_does_not_reselect ... ok

**C44** - Função pura: Enter novo em seleção não confirmada confirma sem decidir (WUSO-05, AC 12)
Proof: run unit | gate_first_enter_only_confirms ... ok

**C45** - Função pura: Esc novo em seleção não confirmada confirma sem decidir (WUSO-05, AC 13)
Proof: run unit | gate_first_escape_only_confirms ... ok

**C46** - Função pura: a tecla que confirmou, ainda presa, não decide (WUSO-05, AC 15)
Proof: run unit | gate_held_confirming_key_is_ignored ... ok

**C47** - Função pura: o aperto presumido no ganho de foco confirma; o preso conhecido não (WUSO-05, AC 17)
Proof: run unit | gate_presumed_press_confirms ... ok

**C48** - Função pura: com a seleção confirmada, o aperto novo segue para as regras da AD-073 (WUSO-05, AC 16)
Proof: run unit | gate_confirmed_press_passes ... ok

**C49** - Função pura: o Esc só fica retido enquanto é a tecla que confirmou; com a seleção confirmada nega na hora, mesmo logo após o ganho de foco, e não está em `activation_codes` (WUSO-05, AC 22)
Proof: run unit | gate_escape_only_tracked_as_confirming_key ... ok

**C50** - Ao abrir sem lista nada fica focado e o primeiro Tab foca o primeiro botão; quando a primeira lista traz pedido, o primeiro cartão é selecionado, e o foco não sai de um controle que o usuário já focou (WUSO-05, AC 4 e 23)
Proof: run janela | open_without_focus_then_first_list ... ok

**C51** - Foco num controle desconhecido, depois do redesenho: nada focado e seleção limpa (WUSO-05, AC 24)
Proof: run janela | focus_on_unknown_control_goes_nowhere ... ok

---

## Handoff

**Settled mid-build:** (2027-01-02, escolha do implementador, sem resposta do coordenador; não é aprovação do dono e pode ser revista) num cartão em que a faixa e o botão Aprovar não cabem juntos na área visível, o Enter que só rola mostra o botão inteiro (WUSO-02 AC1) e o sinal fica na faixa, fora da tela; D1 não muda.
**Dispatched:** none
**Walked:** none
