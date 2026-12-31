# Uso do widget por teclado e clique Design

**Spec**: `.specs/features/widget-uso-060/spec.md`
**Status**: Draft

## Reprodução no PR 127 (head `4203208`)

Feita por leitura do código, sem executar o widget. As medições citadas são do QA do PR 127 no head `ef39757`; o caminho de rolagem e de clique que elas exercitam não mudou até `4203208`.

| Item | O que o PR 127 já resolve (cortado) | O que sobra |
| ---- | ----------------------------------- | ----------- |
| 1. Sinal do aperto ignorado | Nada de visual; o PR adia o aviso para a 0.6.0 | Tudo (WUSO-01) |
| 2. Enter depois da roda | Cortado: Enter não aprova botão fora da área; `keyboard_may_approve` rola até ele e reinicia os 500 ms. Com o botão visível e a lista parada, o Enter aprova | Até cerca de 1 s depois da roda o Enter às vezes é ignorado sem a lista chegar ao botão; e o aperto que só rola não se explica (WUSO-02) |
| 3. Setas e cartão visível | Cortado: seta que muda a seleção marca o cartão e chama `grab_focus`, que rola a lista (teste `keyboard_focus_scrolls_a_partly_visible_card_into_view`) | Na ponta da lista `Model::shift` devolve `None` e nada rola; lista em movimento pela roda (WUSO-03) |
| 4. Clique no corpo perdido | Cortado em parte: `hit_card` no gesto da janela seleciona depois que o layout novo existe (120 de 120) | 8 de 360 perdidos entre 0 e 40 ms depois do redesenho; a base de comparação, a `main` `5f6c196` (com o PR 125, antes do 127), perdeu 11 de 120 (WUSO-04) |
| 5. Foco inicial | Nada; o alfinete é o primeiro controle focável e recebe o foco na abertura | Tudo (WUSO-05) |
| 6. Textos | Nada | Tudo (WUSO-06) |

Também cortado, por já estar no PR 127: cartão selecionado marcado, foco de volta depois do redesenho sem rolar, espera reiniciada quando a lista encolhe e só um novo aperto aprova.

**Dependência**: a implementação começa depois que o PR 127 entrar na `main`.

## Architecture Overview

Tudo fica no widget, menos o motivo do Negar. Nenhuma decisão de aprovação muda: `decide_request`, `release_decision`, `enter_may_approve` e `RequestGuard` mantêm as condições; o que entra é retorno visual, rolagem, seleção e texto.

```mermaid
flowchart TD
    K[aperto de Enter ou espaço] --> H{HeldKeys}
    H -->|presa desde o foco, ou foco há menos de 500 ms| S[sinal no cartão]
    H -->|novo aperto| V{botão inteiro visível?}
    V -->|não| R[rolar até o botão e manter] --> S
    V -->|sim| D[regras do PR 127 decidem]
```

## Code Reuse Analysis

| Component | Location | How to Use |
| --------- | -------- | ---------- |
| `HeldKeys` | `widget/src/guard.rs` | `press` passa a distinguir tecla nova, tecla presumida no ganho de foco e repetição; só a nova decide, como hoje |
| `mark_selected` | `widget/src/ui.rs` | Mesmo padrão para o sinal: estado fora da árvore, reaplicado depois de cada redesenho, sem repintar a lista |
| `scroll_to`, `fully_visible` | `widget/src/ui.rs` | Base de WUSO-02 e WUSO-03 |
| `hit_card`, `replace_list` | `widget/src/ui.rs` | `replace_list` guarda a posição na tela dos cartões que saem; `hit_card` a consulta enquanto o layout novo não existe |
| `request_buttons`, `RequestView` | `widget/src/model.rs` | Campos novos para o alcance e para o estado só no terminal; o modelo já conhece o agente da sessão |
| `Origin` | `src/daemon/permission.rs` | `response` recebe a origem e escolhe o motivo do Negar |

## Components

- **Sinal** (WUSO-01): guarda `(id do pedido, prazo)` na janela; classe CSS e texto da faixa; um timeout único o remove. Só troca texto e cor dentro da faixa, porque mudar a altura do cartão reinicia os 500 ms.
- **Rolagem até o alvo** (WUSO-02, WUSO-03): depois de `scroll_to`, repete nos quadros seguintes até o alvo estar visível ou passarem 500 ms; uma rolagem nova do usuário cancela. A causa provável do defeito é o movimento da própria `ScrolledWindow` (desaceleração ou excesso no topo) sobrescrever o valor; é uma hipótese, e a T3 a confirma com um teste antes de escolher o mecanismo.
- **Seleção durante o redesenho** (WUSO-04): a causa provável é que `window.pick` não acha os widgets novos antes do layout (hipótese, confirmada na T5). Enquanto algum cartão novo não tiver medida, o aperto no corpo é resolvido pela posição guardada dos cartões anteriores e pelo id do pedido. Só seleciona.
- **Foco inicial** (WUSO-05): o modelo ganha a escolha do primeiro pedido sem aviso, na ordem da lista (`rank`, depois `since`). A janela a aplica uma vez por abertura (na primeira lista recebida) e uma vez por expansão, com `grab_focus_without_scroll`, sem sobrepor uma seleção que já exista. Sem pedido, limpa o foco. Não chama `present`. A seleção inicial fica na janela, e não em `Model::apply`, para que pedido que chega depois não mude a seleção.

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Pedido sinalizado sai da lista | Sinal descartado | Nenhum |
| Não há posição guardada no redesenho | O aperto não seleciona | Igual a hoje |

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| Enter acidental: o cartão nasce selecionado sem ação do usuário | `widget/src/ui.rs` | Um Enter dirigido a outra coisa poderia aprovar | As regras da AD-073 valem sem mudança: novo aperto, 500 ms do cartão, 500 ms do foco, botão inteiro visível e tecla presa nunca aprova. A janela não ganha foco sozinha. C24 prova que o Enter logo após abrir não aprova |
| Esc logo ao abrir nega o primeiro pedido | `widget/src/ui.rs` | Negar não espera (AD-073), e antes era preciso selecionar um cartão | Aceito com D3: é o lado que não libera nada. Documentado na T10 |
| Testes antigos fixam o texto da dica de "Sempre permitir" | `widget/src/model.rs` (testes) | Mudar a dica quebra a suíte congelada (AD-058) | O alcance vai em campo e linha novos; a dica não muda. Por isso não é preciso exceção aqui |
| Testes antigos fixam o motivo do Negar pela rota do widget | `tests/widget_audit.rs`, `tests/permission_flow.rs` | D7 quebra esses testes | Exceção fechada caminho:função em `dev/frozen-suite.sh`, trocando só a linha do motivo. A exceção troca só a linha do motivo nas funções que passam pela rota do widget |
| Testes de janela são `#[ignore]` e o CI não os roda | `widget/src/ui.rs` | Regressão passa no CI | O `**Run janela**` da tasks.md os roda sob Xvfb |
| Rolagem repetida pode brigar com o usuário | `widget/src/ui.rs` | Lista presa | Limite de 500 ms e cancelamento por rolagem nova |
| O alcance do `always` no opencode não foi medido | `src/agents/opencode.rs` | Texto errado em D5 | A T7 mede no opencode antes; sem confirmação, não há linha no opencode |

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Sinal sem repintar a lista | Classe e texto aplicados nos widgets vivos | Repintar recria os botões no meio de um clique |
| Seleção durante o redesenho usa o que estava na tela | Posição guardada, não o layout futuro | O usuário clicou no que via |
| Enter depois de seta não espera 500 ms | Como no PR 127 | Decisão do dono; a seta não muda a posição do cartão na lista |
| Registro de decisão | AD a numerar na implementação, com D1 a D7 | Outro PR em aberto também vai numerar ADs |
