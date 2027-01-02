# Uso do widget por teclado e clique Design

**Spec**: `.specs/features/widget-uso-060/spec.md`
**Status**: Draft

## Reprodução no PR 127 (head `4203208`), conferida na `main` `f7e93b3`

Feita por leitura do código, sem executar o widget. As medições citadas são do QA do PR 127 no head `ef39757`; o caminho de rolagem e de clique que elas exercitam não mudou até `4203208`, nem com o PR 130, que mexe no foco depois do redesenho e na abertura.

| Item | O que o PR 127 já resolve (cortado) | O que sobra |
| ---- | ----------------------------------- | ----------- |
| 1. Sinal do aperto ignorado | Nada de visual; o PR adia o aviso para a 0.6.0 | Tudo (WUSO-01) |
| 2. Enter depois da roda | Cortado: Enter não aprova botão fora da área; `keyboard_may_approve` rola até ele e reinicia os 500 ms. Com o botão visível e a lista parada, o Enter aprova | Até cerca de 1 s depois da roda o Enter às vezes é ignorado sem a lista chegar ao botão; e o aperto que só rola não se explica (WUSO-02) |
| 3. Setas e cartão visível | Cortado: seta que muda a seleção marca o cartão e chama `grab_focus`, que rola a lista (teste `keyboard_focus_scrolls_a_partly_visible_card_into_view`) | Na ponta da lista `Model::shift` devolve `None` e nada rola; lista em movimento pela roda (WUSO-03) |
| 4. Clique no corpo perdido | Cortado em parte: `hit_card` no gesto da janela seleciona depois que o layout novo existe (120 de 120) | 8 de 360 perdidos entre 0 e 40 ms depois do redesenho; a base de comparação, a `main` `5f6c196` (com o PR 125, antes do 127), perdeu 11 de 120 (WUSO-04) |
| 5. Foco inicial | Cortado pelo PR 130: ao abrir, nada vem focado; depois do redesenho o foco volta ao mesmo botão e, se ele não existe mais, nada fica selecionado | Selecionar o primeiro pedido na abertura e na expansão, com a confirmação (WUSO-05) |
| 6. Textos | Nada | Tudo (WUSO-06) |

Também cortado, por já estar no PR 127: cartão selecionado marcado, foco de volta depois do redesenho sem rolar, espera reiniciada quando a lista encolhe e só um novo aperto aprova.

**Dependência**: os testes de janela usam `sh dev/window-tests.sh`, que vem da T1 da spec `ajustes-060` (PR 131). A implementação começa depois dela.

## Architecture Overview

Tudo fica no widget, menos o motivo do Negar. Nenhuma condição de `decide_request`, `release_decision`, `enter_may_approve` ou `RequestGuard` sai nem afrouxa. Entram retorno visual, rolagem, seleção e texto, e duas condições a mais: a confirmação da seleção feita pelo widget e a espera contada da última movimentação até o botão.

```mermaid
flowchart TD
    E[Enter ou Esc no cartão] --> C{seleção confirmada?}
    C -->|não| F[confirmar, sem decidir] --> S
    C -->|sim| H
    K[Enter ou espaço num botão focado] --> H{HeldKeys}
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
- **Rolagem até o alvo** (WUSO-02, WUSO-03): causa confirmada na T3 com eventos reais de roda (XTEST): a roda que passa do fim da lista deixa a `ScrolledWindow` desacelerando ali, e o quadro seguinte desfaz o `scroll_to`. `scroll_to` cancela essa desaceleração (desliga e religa o scroll cinético) antes de mover, sem repetir nos quadros seguintes; uma roda nova move a lista normalmente. A rolagem até um botão mira o botão junto com a faixa do cartão, onde o sinal aparece, quando os dois cabem na área visível; num cartão em que não cabem, mira só o botão. Cada movimentação até um botão chama `RequestGuard::restart`, então os 500 ms contam da última, para teclado e clique. A rolagem que as setas fazem não reinicia a espera, como no PR 127.
- **Seleção durante o redesenho** (WUSO-04): a causa provável é que `window.pick` não acha os widgets novos antes do layout (hipótese, confirmada na T5). Enquanto algum cartão novo não tiver medida, o aperto no corpo é resolvido pela posição guardada dos cartões anteriores e pelo id do pedido. Só seleciona.
- **Foco inicial** (WUSO-05): o modelo ganha a escolha do primeiro pedido sem aviso, na ordem da lista (`rank`, depois `since`). A janela a aplica no máximo uma vez por abertura (na primeira lista recebida) e uma vez por expansão, com `grab_focus_without_scroll`, sem sobrepor uma seleção que já exista e sem chamar `present`. Uma reconexão limpa a seleção e não a repete. Sem pedido, nada muda: o PR 130 já deixa a janela abrir sem foco, e o primeiro Tab vai ao primeiro botão. Se o usuário focou um controle antes da primeira lista, o foco fica onde está. Foco em controle desconhecido num redesenho vai para nada, com a seleção limpa, como no código (decisão do Tech Lead). O destino do foco depende de o nome de cada controle ser único. Fica na janela, e não em `Model::apply`, para que pedido que chega depois não mude a seleção.
- **Confirmação da seleção** (WUSO-05): função pura em `widget/src/guard.rs`, com teste de unidade porque os testes de janela não rodam no CI. Recebe se a seleção é a não confirmada e o tipo do aperto (novo, presumido no ganho de foco, preso) e devolve: confirmar, deixar as regras decidirem ou ignorar. A janela guarda só o id não confirmado; clique, seta ou outra seleção o limpam. A tecla que confirmou não decide até ser solta, então `HeldKeys` acompanha o Esc só enquanto ele for a tecla que confirmou. Com a seleção confirmada, o Esc nega na hora, inclusive logo depois do ganho de foco, e nunca entra em `activation_codes`, as teclas presumidas presas. O Enter que confirma também segue a rolagem de WUSO-02.
- **Seta sem seleção** (WUSO-03): tratada na janela, com a mesma escolha do primeiro pedido. `Model::key` continua devolvendo `None` sem seleção, como fixa o teste `no_action_without_visible_selection`.

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| Pedido sinalizado sai da lista | Sinal descartado | Nenhum |
| Não há posição guardada no redesenho | O aperto não seleciona | Igual a hoje |

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| Cartão selecionado sem ação do usuário | `widget/src/ui.rs` | A primeira tecla depois de abrir poderia não ser uma resposta a esse pedido | A seleção nasce não confirmada: o primeiro Enter ou Esc só confirma. Depois valem as regras da AD-073. Pedido que chega não ativa a janela |
| Testes de janela não cobrem o CI na regra de confirmação | `widget/src/guard.rs` | A regra poderia regredir sem aviso | A regra é uma função pura com teste de unidade |
| Testes antigos fixam o texto da dica de "Sempre permitir" | `widget/src/model.rs` (testes) | Mudar a dica quebra a suíte congelada (AD-058) | O alcance vai em campo e linha novos; a dica não muda. Por isso não é preciso exceção aqui |
| Testes antigos fixam o motivo do Negar pela rota do widget | `tests/widget_audit.rs`, `tests/permission_flow.rs` | D7 muda o resultado de duas funções | Só `concurrent_decisions_one_wins` existe na base da suíte congelada e entra na exceção de `dev/frozen-suite.sh`. `long_command_denies_by_notification_and_post_and_refuses_approval` é posterior à base e é atualizada direto. A constante `DENY_REASON` fica |
| Testes de janela são `#[ignore]` e o CI não os roda | `widget/src/ui.rs` | Regressão passa no CI | O `**Run janela**` da tasks.md os roda sob Xvfb |
| O alcance do `always` no opencode não foi medido | `src/agents/opencode.rs` | Texto errado em D5 | A T7 mede no opencode antes; sem confirmação, não há linha no opencode |

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Sinal sem repintar a lista | Classe e texto aplicados nos widgets vivos | Repintar recria os botões no meio de um clique |
| Seleção durante o redesenho usa o que estava na tela | Posição guardada, não o layout futuro | O usuário clicou no que via |
| Enter depois de seta não espera 500 ms | Como no PR 127 | Decisão do Dev Sênior, com OK do Tech Lead |
| Registro de decisão | AD a numerar na implementação, com D1 a D7 | Outro PR em aberto também vai numerar ADs |
