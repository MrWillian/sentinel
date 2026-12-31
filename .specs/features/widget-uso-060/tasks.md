# Uso do widget por teclado e clique Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/widget-uso-060/design.md`
**Status**: Draft
**Build**: `dev/cargo build --workspace --all-targets --locked; dev/cargo clippy --workspace --all-targets --locked -- -D warnings; dev/cargo fmt --all --check`
**Run unit**: `dev/cargo test --workspace --all-targets --locked`
**Run janela**: `dev/cargo --version && docker run --rm -u "$(id -u):$(id -g)" -v "$PWD":/work -w /work -e CARGO_HOME=/work/.cargo sentinel-dev:1.95-x11 xvfb-run -a cargo test -p sentinel-widget --locked -- --include-ignored --test-threads=1`

Pré-requisito: PR 127 na `main`. D1 a D7 estão confirmadas pelo dono.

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
T6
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

- [ ] Testes cobrem os três resultados e a liberação da tecla
- [ ] `guard::tests` passa sem afrouxar nenhuma asserção de aprovação

**Tests**: unit
**Gate**: quick

### T2: Mostrar o sinal de aperto ignorado

**What**: Sinal de D1 na faixa do cartão, com prazo de 1500 ms, mantido no redesenho e sem mudar o tamanho (classe nova em `style.css`)
**Where**: `widget/src/ui.rs`
**Depends on**: T1
**Requirement**: WUSO-01

**Done when**:

- [ ] C1 a C6 têm teste de janela
- [ ] Pedido que sai e pílula recolhida descartam o sinal

**Tests**: integration
**Gate**: full

### T3: Levar a lista até o botão mesmo em movimento

**What**: Reproduzir em teste o Enter logo depois da roda, confirmar a causa e manter a rolagem até o botão ficar visível; mostrar o sinal
**Where**: `widget/src/ui.rs`
**Depends on**: T2
**Requirement**: WUSO-02

**Done when**:

- [ ] O teste falha antes da correção
- [ ] C7 a C10 têm teste de janela

**Tests**: integration
**Gate**: full

### T4: Manter o cartão visível pelas setas

**What**: Seta na ponta da lista, ou com a lista em movimento, rola até o cartão selecionado
**Where**: `widget/src/ui.rs`
**Depends on**: T3
**Requirement**: WUSO-03

**Done when**:

- [ ] C11 e C12 têm teste de janela

**Tests**: integration
**Gate**: full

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

**What**: Selecionar e focar o primeiro cartão de pedido na abertura e ao expandir a pílula, sem rolar nem ativar a janela; sem pedido, não deixar nada focado
**Where**: `widget/src/ui.rs`
**Depends on**: None
**Requirement**: WUSO-05

**Done when**:

- [ ] C16 a C18 e C24 a C31 têm teste de janela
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

**What**: Negar do widget envia o texto de D7; exceção fechada em `dev/frozen-suite.sh` para as funções que fixavam o texto antigo pela rota do widget
**Where**: `src/daemon/permission.rs`
**Depends on**: None
**Requirement**: WUSO-06

**Done when**:

- [ ] C22 e C23 têm teste
- [ ] `sh dev/frozen-suite.sh` passa

**Tests**: unit
**Gate**: build

### T10: Documentar o uso por teclado, clique e os textos

**What**: Atualizar `README.md` e `docs/widget.md` com o sinal, a rolagem, o foco inicial e os três textos aprovados
**Where**: `docs/widget.md`
**Depends on**: T4, T5, T6, T8, T9
**Requirement**: WUSO-01 a WUSO-06

**Done when**:

- [ ] `README.md` e `docs/widget.md` descrevem o comportamento implementado
- [ ] Nada é descrito que não esteja no código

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

**C18** - Sem pedido, nada é focado e o primeiro Tab foca o alfinete (WUSO-05, AC 4)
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

**C28** - Passadas as esperas, só um novo aperto aprova (WUSO-05, AC 9)
Proof: run janela | new_press_approves_initial_card ... ok

**C29** - Selecionar o cartão inicial não muda a rolagem nem ativa a janela (WUSO-05, AC 3)
Proof: run janela | initial_focus_no_scroll_no_activation ... ok

**C30** - Pedido que chega com a janela sem foco não a ativa (WUSO-05, AC 10)
Proof: run janela | arrival_does_not_activate ... ok

**C31** - Pedido que chega depois da primeira lista não muda a seleção; com dois ou mais na primeira, vale o primeiro da ordem (WUSO-05, AC 11)
Proof: run janela | later_arrival_keeps_selection ... ok

---

## Handoff

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none
