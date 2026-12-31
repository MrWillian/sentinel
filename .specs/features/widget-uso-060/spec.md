# Uso do widget por teclado e clique Specification

## Problem Statement

No widget do PR 127, um aperto de Enter pode ser ignorado sem nenhum sinal, o teclado começa no alfinete, parte dos cliques no corpo do cartão se perde quando a lista redesenha e três textos não dizem o que acontece. Esta feature (versão alvo 0.6.0) corrige o uso por teclado e clique sem mudar quando um pedido pode ser aprovado.

Base do código: PR 127, head `4203208`. A implementação começa depois que ele entrar na `main`.

## Goals

- [ ] Todo aperto ignorado por causa do foco recém-ganho ou de uma rolagem até o botão aparece na tela.
- [ ] As setas e o Enter nunca deixam o cartão em que agem fora da área visível.
- [ ] Nenhum clique no corpo do cartão se perde durante um redesenho.
- [ ] Os textos de "Sempre permitir", do pedido sem resposta pelo widget e do motivo do Negar dizem o que de fato acontece.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Mudar as regras da AD-072 e da AD-073 (500 ms, soltar no mesmo botão, Aprovar inteiro visível, tecla presa não aprova) | Limite do pedido; nenhum critério daqui afrouxa nenhuma |
| Sinal para clique ignorado, ou para aperto ignorado só porque o cartão apareceu ou se moveu | O item 1 trata do aperto ignorado logo depois do ganho de foco |
| Clique em botão de ação feito durante o redesenho | Continua sem decidir nada |
| Textos e botões da notificação | A feature é o uso do widget |
| Mudança no protocolo do daemon | Os dados que o widget usa já vêm no stream |
| Subir a versão nos `Cargo.toml` | É do fechamento da release 0.6.0 |

---

## Assumptions & Open Questions

Linhas com `Confirmed? n` são decisões a confirmar pelo dono. Os critérios usam a proposta; se o dono escolher outra, o critério muda antes da implementação.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| D1: aparência do sinal de aperto ignorado (decisão a confirmar pelo dono) | A faixa âmbar do cartão troca `⚠ Pede permissão` por `Aperte de novo` durante 1500 ms. Alternativas: só piscar a borda do cartão, sem texto; um balão sobre o cartão | A faixa já existe e tem uma linha, então o cartão não muda de tamanho | n |
| D2: Enter depois de rolar com a roda, com o botão fora da área (decisão a confirmar pelo dono) | Continua sem aprovar: rola até o botão e mostra o sinal de D1. Alternativa: só rolar, sem sinal | Aprovar exige o botão inteiro visível (AD-073) | n |
| D3: foco inicial do teclado (decisão a confirmar pelo dono) | Nenhum controle focado e nenhum cartão selecionado; o primeiro Tab vai ao alfinete. Alternativas: foco no primeiro cartão de pedido, o que passa a selecioná-lo sem ação do usuário; foco no botão de recolher | Sem seleção, Enter e Esc já não fazem nada | n |
| D4: onde aparece o alcance de "Sempre permitir" (decisão a confirmar pelo dono) | Linha visível abaixo dos botões: `Sempre: vale para todos os projetos`. Alternativas: só na dica do botão (`Sempre permitir em todos os projetos: <regra>`); no rótulo do botão (`Sempre (todos)`) | A dica só aparece com o ponteiro parado em cima | n |
| D5: alcance de "Sempre permitir" no opencode (decisão a confirmar pelo dono) | `Sempre: vale neste projeto`. Alternativa: nenhuma linha no opencode | No Claude a regra é gravada em `userSettings`, para todos os projetos. A documentação do opencode v2 diz que o `always` é salvo por projeto; isso não foi medido aqui, e a T7 confere antes de escrever o texto | n |
| D6: texto do pedido que o widget não pode responder (decisão a confirmar pelo dono) | `Responda no terminal`, no lugar dos botões. Alternativas: `Só dá para responder no terminal`; manter como está, só com a linha no bloco do comando | Hoje o cartão fica sem botões e a explicação vem misturada ao comando | n |
| D7: motivo enviado ao negar pelo widget (decisão a confirmar pelo dono) | `Negado pelo usuário no widget`; pela notificação continua `Negado pelo usuário na notificação`. Alternativas: `Negado pelo usuário no Sentinel` nos dois casos; manter como está | Hoje o motivo diz "na notificação" também quando a negação veio do widget | n |

**Open questions:** D1 a D7, a confirmar pelo dono na aprovação desta spec.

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
6. The widget SHALL decidir sobre aprovação exatamente como no PR 127 com o sinal presente ou ausente (WUSO-01).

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

**Independent Test**: Com a lista maior que a janela, girar a roda 10 passos e apertar Enter na hora, 10 vezes: nas 10 o botão termina inteiro visível e nada é decidido.

### P1: Setas mantêm o cartão selecionado visível ⭐ MVP

**User Story**: Como dev que escolhe o pedido pelas setas, quero ver sempre o cartão escolhido.

**Why P1**: O PR 127 rola quando a seleção muda; na primeira e na última posição a seta não traz de volta um cartão que a roda levou para fora.

**Acceptance Criteria**:

1. WHEN uma seta muda a seleção THEN o widget SHALL deixar o cartão selecionado inteiro na área visível, ou com o topo no topo da área quando ele é mais alto que ela (WUSO-03).
2. WHEN uma seta para cima na primeira posição, ou para baixo na última, acontece com o cartão selecionado fora da área visível THEN o widget SHALL rolar até ele pela mesma regra, sem mudar a seleção (WUSO-03).
3. WHEN uma seta acontece com a lista em movimento pela roda THEN o widget SHALL ter o cartão selecionado na área visível 500 ms depois (WUSO-03).

**Independent Test**: Com 8 pedidos, selecionar o último, rolar ao topo com a roda e apertar seta para baixo: a lista volta ao último cartão.

### P1: Clique no corpo do cartão durante o redesenho ⭐ MVP

**User Story**: Como dev, quero que o clique no cartão o selecione mesmo que a lista esteja sendo redesenhada.

**Why P1**: Medido no PR 127: entre 0 e 40 ms depois de um redesenho, 8 de 360 cliques não selecionaram.

**Acceptance Criteria**:

1. WHEN o usuário aperta o botão 1 no corpo de um cartão depois que um redesenho começou e antes de o novo layout existir THEN o widget SHALL selecionar o pedido que estava na tela sob o ponteiro (WUSO-04).
2. IF esse pedido deixou a lista no redesenho THEN o widget SHALL não selecionar pedido nenhum com esse aperto (WUSO-04).
3. IF o aperto cai nesse intervalo THEN o widget SHALL não enviar decisão nenhuma (WUSO-04).

**Independent Test**: Redesenhar a lista e apertar no corpo de um cartão antes do layout, 360 vezes: 360 selecionam o pedido que estava na tela.

### P2: Foco inicial do teclado

**User Story**: Como dev, quero que o primeiro Enter ou espaço depois de abrir o widget não fixe a janela sem eu pedir.

**Why P2**: Incomoda, mas não decide pedido nenhum.

**Acceptance Criteria**:

1. WHEN o widget abre expandido THEN o widget SHALL não ter controle focado nem cartão selecionado (WUSO-05).
2. WHEN o usuário expande a pílula THEN o widget SHALL não ter controle focado nem cartão selecionado (WUSO-05).
3. WHEN o usuário aperta Tab sem nada focado THEN o widget SHALL focar o alfinete (WUSO-05).

**Independent Test**: Abrir o widget e apertar Enter e espaço: o alfinete não muda.

### P2: Textos que dizem o que acontece

**User Story**: Como dev, quero saber o alcance de "Sempre permitir", quando só o terminal responde e o que o agente recebe quando nego.

**Why P2**: Não bloqueia o uso, mas leva a escolhas erradas.

**Acceptance Criteria**:

1. WHEN um cartão do Claude oferece "Sempre permitir" THEN o widget SHALL mostrar o texto de D4, que diz que a regra vale para todos os projetos (WUSO-06).
2. WHEN um cartão do opencode oferece "Sempre permitir" THEN o widget SHALL mostrar o texto de D5, sem dizer que vale para todos os projetos (WUSO-06).
3. WHEN um pedido de sessão que não é só de observação chega sem decisão possível pelo widget (`can_decide` falso) THEN o widget SHALL mostrar o texto de D6 no lugar dos botões (WUSO-06).
4. WHEN o usuário nega um pedido do Claude pelo widget, por clique ou Esc, THEN o daemon SHALL enviar o motivo de D7 (WUSO-06).
5. WHEN o usuário nega um pedido do Claude pela notificação THEN o daemon SHALL enviar `Negado pelo usuário na notificação` (WUSO-06).

**Independent Test**: Abrir um pedido do Claude e um do opencode, ler as linhas; negar o do Claude com Esc e ler o motivo no Claude Code.

---

## Edge Cases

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
| WUSO-01 | P1: Saber que o aperto foi ignorado | Tasks | In Tasks |
| WUSO-02 | P1: Enter depois de rolar com a roda | Tasks | In Tasks |
| WUSO-03 | P1: Setas mantêm o cartão visível | Tasks | In Tasks |
| WUSO-04 | P1: Clique no corpo durante o redesenho | Tasks | In Tasks |
| WUSO-05 | P2: Foco inicial | Tasks | In Tasks |
| WUSO-06 | P2: Textos | Tasks | In Tasks |

**Coverage:** 6 total, 6 mapped to tasks, 0 unmapped.

---

## Sources

- Observações de QA e review dos PRs 125, 126 e 127, e o pedido do Tech Lead com o escopo fechado em seis itens.
- AD-058, AD-070 a AD-073 em `.specs/STATE.md` (a emenda de teclado da AD-073 está no PR 127).
- [Permissões no opencode v2](https://v2.opencode.ai/permissions): alcance do `always` (D5).

## Success Criteria

- [ ] 360 de 360 cliques no corpo do cartão selecionam durante o redesenho.
- [ ] 10 de 10 apertos logo depois da roda terminam com o botão inteiro visível e sem decisão.
- [ ] Nenhuma medição de aprovação do PR 127 muda de resultado.
