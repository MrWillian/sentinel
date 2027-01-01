# Uso do widget por teclado e clique Specification

**Approved**: 2026-12-31 - user: "Aprovo; você mergeia depois da tag"

## Problem Statement

No widget, um aperto de Enter pode ser ignorado sem nenhum sinal, o teclado não começa em nenhum pedido, parte dos cliques no corpo do cartão se perde quando a lista redesenha e três textos não dizem o que acontece. Esta feature (versão alvo 0.6.0) corrige o uso por teclado e clique sem afrouxar nenhuma regra de aprovação.

Base do código: `main` em `f7e93b3`, com os PRs 127 e 130.

O PR 130 já entrega parte do item de foco (WUSO-05), conferido no código de `widget/src/ui.rs`:

- Depois que a lista atualiza, o foco volta ao mesmo botão do mesmo pedido, sem rolar a lista nem ativar a janela, e a seleção fica como estava. Nos botões de sessão e do cabeçalho o foco volta ao mesmo controle.
- Se o botão não existe mais, ou não aceita o foco, nada fica focado e nada fica selecionado.
- Ao abrir a janela, nada vem focado: o foco que o GTK põe sozinho no primeiro botão é retirado, e a ordem do Tab fica como era.

Sobra de WUSO-05 selecionar o primeiro pedido, com a confirmação.

## Goals

- [ ] Todo aperto ignorado por causa do foco recém-ganho ou de uma rolagem até o botão aparece na tela.
- [ ] As setas e o Enter nunca deixam o cartão em que agem fora da área visível.
- [ ] Nenhum clique no corpo do cartão se perde durante um redesenho.
- [ ] Os textos de "Sempre permitir", do pedido sem resposta pelo widget e do motivo do Negar dizem o que de fato acontece.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Mudar as regras da AD-072 e da AD-073 (500 ms, soltar no mesmo botão, Aprovar inteiro visível, tecla presa não aprova) | Limite do pedido; nenhum critério daqui afrouxa nenhuma |
| Sinal para clique ignorado, ou para aperto ignorado só porque o cartão apareceu ou se moveu | Decisão do Dev Sênior, com OK do Tech Lead |
| Clique em botão de ação feito durante o redesenho | Continua sem decidir nada |
| Textos e botões da notificação, inclusive o alcance de "Sempre permitir" | Decisão do Dev Sênior, com OK do Tech Lead |
| Mudança no protocolo do daemon | Os dados que o widget usa já vêm no stream |
| Subir a versão nos `Cargo.toml` | É do fechamento da release 0.6.0 |

---

## Assumptions & Open Questions

D1 a D7 foram decididas pelo dono. As demais linhas dizem quem decidiu.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| D1: aparência do sinal de aperto ignorado | A faixa âmbar do cartão troca `⚠ Pede permissão` por `Aperte de novo` durante 1,5 s | A faixa já existe e tem uma linha, então o cartão não muda de tamanho | y |
| D2: Enter depois de rolar com a roda, com o botão fora da área | Não aprova: rola até o botão e mostra o sinal de D1 | Aprovar exige o botão inteiro visível (AD-073) | y |
| D3: foco inicial do teclado | O primeiro cartão de pedido fica selecionado e focado ao abrir expandido e ao expandir a pílula | Decisão do dono | y |
| D4: onde aparece o alcance de "Sempre permitir" | Linha visível abaixo dos botões: `Sempre: vale para todos os projetos` | A dica só aparece com o ponteiro parado em cima | y |
| D5: alcance de "Sempre permitir" no opencode | `Sempre: vale neste projeto`, somente depois de a T7 medir o alcance; sem confirmação, nenhuma linha | A documentação do opencode v2 diz que o `always` é salvo por projeto, e isso ainda não foi medido aqui | y |
| D6: texto do pedido que o widget não pode responder | `Responda no terminal`, no lugar dos botões | Hoje o cartão fica sem botões e a explicação vem misturada ao comando | y |
| D7: motivo enviado ao negar | Pelo widget, `Negado pelo usuário no widget`; pela notificação, `Negado pelo usuário na notificação` | Hoje o motivo diz "na notificação" também quando a negação veio do widget | y |
| Enter depois de uma seta rolar até um cartão | Não espera 500 ms, como no PR 127 | Decisão do Dev Sênior, com OK do Tech Lead. A seta não muda a posição do cartão na lista | y - Dev Sênior e Tech Lead |
| Sinal para clique ignorado ou para cartão recém-aparecido | Fora | Decisão do Dev Sênior, com OK do Tech Lead | y - Dev Sênior e Tech Lead |
| Alcance de "Sempre permitir" na notificação | Fora | Decisão do Dev Sênior, com OK do Tech Lead | y - Dev Sênior e Tech Lead |
| Qual é o primeiro pedido com dois ou mais | O primeiro na ordem da lista: o da sessão há mais tempo em `Pede permissão` e, na mesma sessão, o primeiro pedido dela | É a ordem que o widget já mostra | y |
| Widget aberto ou expandido sem nenhum pedido | Nada fica focado; um pedido que chegar depois não é selecionado sozinho | A seleção automática é de abrir e de expandir | y - Tech Lead |
| Seleção feita pelo widget | Nasce não confirmada: o primeiro aperto novo de Enter ou Esc só mostra o sinal de D1 e confirma | O usuário ainda não escolheu o cartão | y - Tech Lead |
| Espera depois que o widget move a lista até o botão | 500 ms contados da última movimentação, para teclado e clique | O botão só vale depois de parado na tela | y - Tech Lead |

**Open questions:** none - all resolved or logged above.

---

## User Stories

### P1: Saber que o aperto foi ignorado ⭐ MVP

**User Story**: Como dev que responde pelo teclado, quero ver que meu Enter não valeu, para apertar de novo em vez de achar que aprovei.

**Why P1**: No Wayland o primeiro Enter ou espaço depois do ganho de foco é sempre ignorado, sem sinal.

**Acceptance Criteria**:

1. IF um aperto de Enter ou espaço que aprovaria um pedido (cartão selecionado, ou botão Aprovar ou Sempre permitir focado) é ignorado porque a tecla é tratada como presa desde o ganho de foco THEN o widget SHALL mostrar o sinal de D1 no cartão desse pedido (WUSO-01).
2. IF esse aperto é ignorado porque a janela ganhou o foco há menos de 500 ms THEN o widget SHALL mostrar o sinal de D1 no cartão desse pedido (WUSO-01).
3. WHILE o sinal está na tela the widget SHALL manter a posição e o tamanho de todos os cartões (WUSO-01).
4. WHEN a lista é redesenhada antes de o sinal completar 1500 ms THEN o widget SHALL continuar mostrando o sinal no mesmo pedido até completar os 1500 ms (WUSO-01).
5. WHEN passam 1500 ms, ou um aperto é aceito no pedido, THEN o widget SHALL voltar o cartão ao normal (WUSO-01).
6. The widget SHALL não mudar nenhuma decisão de aprovação por causa do sinal (WUSO-01).

**Independent Test**: Em sessão Wayland, clicar no corpo de um cartão com o widget sem foco e apertar Enter duas vezes: o primeiro mostra o sinal e não decide, o segundo aprova.

### P1: Enter depois de rolar com a roda ⭐ MVP

**User Story**: Como dev com a lista maior que a janela, quero que o Enter depois de rolar leve a lista até o botão, para saber o que vou aprovar no aperto seguinte.

**Why P1**: Medido no PR 127: Enter até cerca de 1 s depois da roda às vezes é ignorado sem a lista ir até o botão.

**Acceptance Criteria**:

1. WHEN um novo aperto de Enter acontece com o botão Aprovar do cartão selecionado fora da área visível, inclusive com a lista ainda em movimento pela roda, THEN o widget SHALL ter o botão inteiro dentro da área visível 500 ms depois (WUSO-02).
2. WHEN um novo aperto de Enter ou espaço num botão Aprovar ou Sempre permitir focado e fora da área visível acontece com a lista em movimento THEN o widget SHALL ter o botão inteiro dentro da área visível 500 ms depois (WUSO-02).
3. IF um aperto só rolou a lista até o botão THEN o widget SHALL não enviar decisão nenhuma (WUSO-02).
4. IF um aperto só rolou a lista até o botão THEN o widget SHALL mostrar o sinal de D1 no cartão (WUSO-02).
5. WHEN o usuário rola de novo com a roda depois do aperto THEN o widget SHALL parar de reposicionar a lista (WUSO-02).
6. IF um Enter, ou um clique em Aprovar ou Sempre permitir, acontece menos de 500 ms depois da última vez que o widget moveu a lista até o botão THEN o widget SHALL não aprovar (WUSO-02).

**Independent Test**: Com a lista maior que a janela, girar a roda 10 passos e apertar Enter na hora, 10 vezes: nas 10 o botão termina inteiro visível e nada é decidido.

### P1: Setas mantêm o cartão selecionado visível ⭐ MVP

**User Story**: Como dev que escolhe o pedido pelas setas, quero ver sempre o cartão escolhido.

**Why P1**: O PR 127 rola quando a seleção muda; na primeira e na última posição a seta não traz de volta um cartão que a roda levou para fora.

**Acceptance Criteria**:

1. WHEN uma seta muda a seleção THEN o widget SHALL deixar o cartão selecionado inteiro na área visível, ou com o topo no topo da área quando ele é mais alto que ela (WUSO-03).
2. WHEN uma seta para cima na primeira posição, ou para baixo na última, acontece com o cartão selecionado fora da área visível THEN o widget SHALL rolar até ele pela mesma regra, sem mudar a seleção (WUSO-03).
3. WHEN uma seta acontece com a lista em movimento pela roda THEN o widget SHALL ter o cartão selecionado na área visível 500 ms depois (WUSO-03).
4. WHEN uma seta é apertada sem cartão selecionado e há pedido THEN o widget SHALL selecionar e mostrar o primeiro da ordem da lista, já confirmado, sem decidir nada (WUSO-03).

**Independent Test**: Com 8 pedidos, selecionar o último, rolar ao topo com a roda e apertar seta para baixo: a lista volta ao último cartão.

### P1: Clique no corpo do cartão durante o redesenho ⭐ MVP

**User Story**: Como dev, quero que o clique no cartão o selecione mesmo que a lista esteja sendo redesenhada.

**Why P1**: Medido no PR 127: entre 0 e 40 ms depois de um redesenho, 8 de 360 cliques não selecionaram. A base de comparação, a `main` em `5f6c196` (com o PR 125 e sem o 127), perdeu 11 de 120.

**Acceptance Criteria**:

1. WHEN o usuário aperta o botão 1 no corpo de um cartão depois que um redesenho começou e antes de o novo layout existir THEN o widget SHALL selecionar o pedido que estava na tela sob o ponteiro (WUSO-04).
2. IF esse pedido deixou a lista no redesenho THEN o widget SHALL não selecionar pedido nenhum com esse aperto (WUSO-04).
3. IF o aperto cai nesse intervalo THEN o widget SHALL não enviar decisão nenhuma (WUSO-04).

**Independent Test**: Redesenhar a lista e apertar no corpo de um cartão antes do layout, 360 vezes: 360 selecionam o pedido que estava na tela.

### P2: Foco inicial do teclado

**User Story**: Como dev, quero que o widget abra já no primeiro pedido, para responder pelo teclado sem precisar do mouse.

**Why P2**: Hoje nada vem focado ao abrir, e responder pelo teclado exige um clique ou Tab antes.

**Acceptance Criteria**:

1. WHEN o widget abre expandido e a primeira lista recebida do daemon tem pedido THEN o widget SHALL deixar o primeiro cartão de pedido selecionado e focado (WUSO-05).
2. WHEN o usuário expande a pílula e há pedido THEN o widget SHALL deixar o primeiro cartão de pedido selecionado e focado (WUSO-05).
3. WHEN o widget seleciona o primeiro cartão THEN o widget SHALL manter a rolagem da lista e não ativar a janela (WUSO-05).
4. WHEN o widget abre ou expande sem pedido THEN o widget SHALL não focar nada, e o primeiro Tab foca o alfinete (WUSO-05).
5. IF um Enter acontece menos de 500 ms depois de o cartão selecionado aparecer THEN o widget SHALL não aprovar (WUSO-05).
6. IF um Enter acontece menos de 500 ms depois de a janela ganhar o foco THEN o widget SHALL não aprovar (WUSO-05).
7. IF o botão Aprovar do cartão selecionado não está inteiro na área visível THEN o widget SHALL não aprovar com o Enter (WUSO-05).
8. IF a tecla já estava presa, ou é repetição automática, THEN o widget SHALL não aprovar (WUSO-05).
9. WHEN as condições dos critérios 5 a 8 deixam de valer THEN o widget SHALL exigir um novo aperto de Enter para aprovar (WUSO-05).
10. WHEN um pedido chega com a janela sem foco THEN o widget SHALL não ativar a janela (WUSO-05).
11. WHEN um pedido chega depois da primeira lista THEN o widget SHALL manter a seleção como está (WUSO-05).
12. WHEN o primeiro aperto novo de Enter atinge uma seleção não confirmada THEN o widget SHALL não decidir, mostrar o sinal de D1 e confirmar a seleção (WUSO-05).
13. WHEN o primeiro aperto novo de Esc atinge uma seleção não confirmada THEN o widget SHALL não decidir, mostrar o sinal de D1 e confirmar a seleção (WUSO-05).
14. IF esse Esc atinge um cartão que não está inteiro na área visível THEN o widget SHALL rolar até ele (WUSO-05).
15. WHILE a tecla que confirmou a seleção continua presa the widget SHALL não decidir nada com ela (WUSO-05).
16. WHEN um novo aperto acontece depois da confirmação THEN o widget SHALL decidir pelas regras da AD-073 (WUSO-05).
17. WHEN o Enter ignorado pelo ganho de foco no Wayland atinge uma seleção não confirmada THEN o widget SHALL contá-lo como o aperto que confirma (WUSO-05).
18. WHEN o usuário clica no cartão ou aperta uma seta THEN o widget SHALL confirmar a seleção (WUSO-05).
19. WHEN o usuário aciona Aprovar ou Negar por clique, ou com o botão focado por Tab, THEN o widget SHALL agir como no PR 127, confirmada ou não a seleção (WUSO-05).
20. WHEN um snapshot novo do daemon chega THEN o widget SHALL limpar a seleção, como na AD-073, sem repetir a seleção automática (WUSO-05).
21. The widget SHALL fazer a seleção automática no máximo uma vez por abertura e uma vez por expansão (WUSO-05).
22. WHEN um Esc acontece com a seleção confirmada THEN o widget SHALL negar na hora, inclusive logo depois de a janela ganhar o foco; o Esc é acompanhado só como a tecla que confirmou a seleção e nunca entra nas teclas presumidas presas no ganho de foco (`activation_codes`) (WUSO-05).
23. IF o usuário já focou um controle antes da primeira lista THEN o widget SHALL manter o foco onde está, sem seleção automática (WUSO-05).
24. IF o foco está num controle que o widget não reconhece quando a lista atualiza THEN o widget SHALL não focar nada e limpar a seleção (WUSO-05).

**Independent Test**: Com um pedido na fila, abrir o widget e apertar Enter na hora: nada é aprovado. Esperar, apertar de novo: o primeiro pedido é aprovado.

Seleção confirmada: toda seleção feita por clique, seta ou Tab, e a do widget depois de um primeiro aperto de Enter ou Esc.

---

### P2: Textos que dizem o que acontece

**User Story**: Como dev, quero saber o alcance de "Sempre permitir", quando só o terminal responde e o que o agente recebe quando nego.

**Why P2**: Não bloqueia o uso, mas leva a escolhas erradas.

**Acceptance Criteria**:

1. WHEN um cartão do Claude oferece "Sempre permitir" THEN o widget SHALL mostrar o texto de D4, que diz que a regra vale para todos os projetos (WUSO-06).
2. WHERE a T7 confirmou que o `always` do opencode vale por projeto, the widget SHALL mostrar `Sempre: vale neste projeto` no cartão do opencode que oferece "Sempre permitir" (WUSO-06).
3. WHEN um pedido de sessão que não é só de observação chega sem decisão possível pelo widget (`can_decide` falso) THEN o widget SHALL mostrar o texto de D6 no lugar dos botões (WUSO-06).
4. WHEN o usuário nega um pedido do Claude pelo widget, por clique ou Esc, THEN o daemon SHALL enviar o motivo de D7 (WUSO-06).
5. WHEN o usuário nega um pedido do Claude pela notificação THEN o daemon SHALL enviar `Negado pelo usuário na notificação` (WUSO-06).

**Independent Test**: Abrir um pedido do Claude e um do opencode, ler as linhas; negar o do Claude com Esc e ler o motivo no Claude Code.

---

## Edge Cases

- WHEN o widget abre ou expande com dois ou mais pedidos THEN o widget SHALL selecionar o primeiro na ordem da lista, o da sessão há mais tempo em `Pede permissão`.
- WHEN um pedido chega enquanto o usuário digita em outra janela THEN a janela do widget SHALL continuar sem foco, e as teclas vão para a outra janela.
- WHEN um pedido do opencode oferece "Sempre permitir" e a T7 não confirmou o alcance THEN o widget SHALL não mostrar linha de alcance.
- IF o pedido sinalizado sai da lista THEN o widget SHALL descartar o sinal.
- WHEN o widget é recolhido com um sinal ativo THEN o widget SHALL descartar o sinal.
- WHEN o cartão do sinal está fora da área visível e o aperto é ignorado pelo foco THEN o widget SHALL manter a rolagem como no PR 127 e mostrar o sinal no cartão.

---

## Implicit-Requirement Dimensions

Concorrência e ordem: WUSO-02 e WUSO-04. Transições de estado: WUSO-01. Validação, autenticação, dados, observabilidade, repetição e dependência externa: N/A, a feature não muda entrada, credencial, armazenamento nem chamada ao daemon.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| WUSO-01 | P1: Saber que o aperto foi ignorado | Execute | Implemented |
| WUSO-02 | P1: Enter depois de rolar com a roda | Execute | Implemented |
| WUSO-03 | P1: Setas mantêm o cartão visível | Execute | Implemented |
| WUSO-04 | P1: Clique no corpo durante o redesenho | Tasks | In Tasks |
| WUSO-05 | P2: Foco inicial | Tasks | In Tasks |
| WUSO-06 | P2: Textos | Tasks | In Tasks |

**Coverage:** 6 total, 6 mapped to tasks, 0 unmapped.

---

## Sources

- Observações de QA e review dos PRs 125, 126 e 127, o PR 130, e o pedido do Tech Lead com o escopo fechado em seis itens.
- AD-058, AD-070 a AD-073 em `.specs/STATE.md` (a emenda de teclado da AD-073 está no PR 127).
- [Permissões no opencode v2](https://v2.opencode.ai/permissions): alcance do `always` (D5).

## Success Criteria

- [ ] 360 de 360 cliques no corpo do cartão selecionam durante o redesenho.
- [ ] 10 de 10 apertos logo depois da roda terminam com o botão inteiro visível e sem decisão.
- [ ] Nenhuma regra de aprovação fica mais frouxa que no PR 127.
- [ ] O primeiro Enter ou Esc depois de abrir ou expandir não decide nada.
