# Redesign do widget (v3) Specification

**Approved**: pendente - o dono aprova a spec respondendo a lista de perguntas abaixo (`## Assumptions & Open Questions`).

## Problem Statement

O widget funciona, mas não tem identidade própria e o pedido de permissão não se destaca de canto de olho. O PRD "Redesign do widget (v3)", aprovado pelo dono em 17/12, dá ao widget a paleta do ícone (violeta escuro, ciano e âmbar), três contadores no topo, o pedido de permissão com faixa âmbar e brilho que pulsa 3 vezes, `Terminou` numa linha só e a pílula com o ícone, sem contar as terminadas. O mockup aprovado é a referência visual. O custo de memória do brilho e dos gradientes no modo leve ainda não foi medido; por isso a primeira tarefa é um spike que decide se a feature segue.

## Goals

- [ ] O spike mede memória e CPU do brilho, dos gradientes e do pulso no modo leve e o contraste WCAG AA nos dois temas, e termina em `seguir` ou `voltar ao dono`.
- [ ] O pedido pendente se destaca: faixa âmbar, brilho e 3 pulsos, sem piorar o tempo mediano de decisão (≤ 8 s, `events.jsonl`).
- [ ] O dono vê em três contadores quantas sessões pedem ação, rodam ou estão prontas, e limpa `Terminou` numa linha por sessão.
- [ ] A memória fica dentro da AD-032 no tamanho inicial: Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB, no modo leve.
- [ ] O dono fica sem reserva ao visual depois de 1 semana de uso.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Novo ícone do app | O ícone não muda (AD-026, V3-01) |
| Animação contínua, ou pulso depois da terceira vez | V3NF-03 do PRD; CPU parada em repouso |
| Escolher o tema dentro do widget | O tema claro ou escuro é o do sistema |
| Mudar botões e atalhos do pedido, o corpo inteiro do pedido (AD-020), os estados `Esperando você`, lista vazia, `Daemon parado` e `Já resolvido` | PRD, "Sem mudança"; eles só ganham a paleta nova |
| Mudar a expiração de `Terminou` (2 minutos, AD-043), o redimensionar e o alfinete (AD-042) | PRD, "Sem mudança" |
| Daemon, protocolo e contrato HTTP | O redesign é só do `sentinel-widget` |
| O que o `Abrir` faz no daemon | É a feature abrir-origem (AD-048); este cartão só chama a mesma rota |
| `NO_REPLY` e `\n` crus no resumo da sessão | Achado à parte, tratado na AD-047 |
| Ordem de entrega em relação à validação de uso em andamento e ao passo 4 | Decisão do dono (PRD, Roadmap) |

---

## Assumptions & Open Questions

Linhas com `Confirmed? y` são decisão do dono. Linhas com `n` são defaults que o dono corrige ao aprovar; as seis primeiras com `n` estão na lista de perguntas abaixo da tabela.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| O contador âmbar soma `Pede permissão` e `Esperando você` | Soma, contando cada sessão uma vez | Decisão do dono (PRD V3-03; AD-052) | y |
| A pílula não mostra as terminadas | Não conta `terminou` | Decisão do dono (PRD V3-05; AD-051) | y |
| O ícone do app | Não muda | AD-026; PRD V3-01 | y |
| Pulso | 3 vezes ao chegar, depois parado; nenhuma animação contínua; sem pulso com `gtk-enable-animations` falso | Decisão do dono (PRD V3-04, V3NF-03; AD-053) | y |
| Meta de memória | Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB, no modo leve (`GSK_RENDERER=cairo`), em 340 × 620 | AD-032; AD-044 (a meta vale no tamanho inicial) | y |
| T1 é o spike e as demais tarefas dependem dele | Termina em `Decisão: seguir` ou `Decisão: voltar ao dono`; se o spike precisar da tela do dono, para e pede o OK | Pedido do dono, 18/12 | y |
| Rótulo do contador âmbar | `precisam de você`, no singular `precisa de você` | O mockup diz `pede permissão`, mas o contador agora soma quem espera você. Proposta do PM, sem decisão do dono (PRD, Riscos) | n - pergunta 1 |
| Pílula só com terminadas | Só o ícone, sem texto | Sem a contagem não sobra texto. Proposta do PM, sem decisão do dono (PRD, Riscos) | n - pergunta 2 |
| Nome do contador e do grupo | Contador `prontas` (`pronta` com 1), grupo `Terminou`, como no mockup | O PRD aponta a divergência e não decide | n - pergunta 3 |
| Ponto de conexão do cabeçalho (AD-022) | O ponto continua, entre o ícone e o nome: ciano conectado, cinza com `Daemon parado` | O mockup desenha o ícone de 34 px e não desenha o ponto; o PRD diz que `Daemon parado` não muda | n - pergunta 4 |
| Contadores sem sessão naquele grupo, e pílula âmbar | O contador âmbar com 0 fica neutro como os outros e os três mostram `0`; a pílula só fica âmbar com **pedido** pendente, não com `Esperando você` | PRD V3-05: "âmbar quando há pedido pendente"; o mockup só mostra números maiores que zero | n - pergunta 5 |
| Dicas `⏎` e `Esc` nos botões | O mockup desenha `Aprovar ⏎` e `Negar Esc`; o produto copia o desenho, e o nome acessível e o tooltip seguem a AD-019 | A captura é binding, e a AD-019 só fixa o rótulo curto sem dizer das dicas. Se o dono confirmar, vira AD ao aprovar | n - pergunta 6 |
| Fonte | A do sistema | A AD-040 manda a fonte do tema; o mockup usa `var(--font-sans)` | n - default |
| Tempo no cabeçalho do pedido | O formato de hoje (`agora`, `N min`, `H h`); o `40 s` do mockup é dado de exemplo | Segundos exigiriam um relógio a cada segundo, contra V3NF-03 | n - default |
| Quando o pedido pulsa | Só o pedido que chega com o widget rodando; os pedidos do `snapshot` inicial e da reconexão não pulsam | "Pulsa 3 vezes ao chegar" | n - default |
| Glifos do mockup (`📌`, `⌄`, `✕`, `⚠`, `◌`, `✓`) | O produto mantém os ícones simbólicos de hoje nos mesmos lugares; o glifo é desenho de exemplo | Emoji muda de tamanho e cor com a fonte do sistema | n - default |
| Cartão de `Esperando você` | Mantém o desenho da AJU-01 com a paleta nova e a borda ciano com barra de 4 px à esquerda que o CSS do mockup define (`.s.wait`) | O mockup não desenha esse cartão; o CSS dele o define | n - default |
| Contagem de pedidos e de sessões | Os contadores contam sessões; a pílula segue a AD-036 (`pendente` conta como hoje) | A AD-036 não muda nesse ponto | n - default |

**Open questions** (uma lista só, para o dono responder de uma vez ao aprovar a spec):

1. **Rótulo do contador âmbar.** `precisam de você` (recomendado, no singular `precisa de você`), ou manter `pede permissão` do mockup, que deixa de descrever o que o número soma.
2. **Pílula só com terminadas.** Só o ícone (recomendado), ou o ícone com `Nenhuma sessão ativa`, ou a pílula some.
3. **`prontas` ou `Terminou`.** Manter os dois nomes como no mockup (recomendado), ou chamar os dois de `Terminou`/`terminaram`.
4. **Ponto de conexão.** Manter o ponto ao lado do nome (recomendado), ou mostrar `Daemon parado` só como texto, sem ponto.
5. **Zero e pílula âmbar.** Contador âmbar neutro quando for 0 e os três contadores sempre visíveis (recomendado); pílula âmbar só com pedido pendente (recomendado), ou também com `Esperando você`, que o contador âmbar já soma.
6. **Dicas nos botões.** Mostrar `Aprovar ⏎` e `Negar Esc` como o mockup (recomendado, é a captura aprovada), ou manter `Aprovar` e `Negar` da AD-019.

Os defaults marcados `n - default` valem se o dono não disser o contrário.

---

## User Stories

### P1: Spike de memória e contraste ⭐ MVP

**User Story**: Como dono, quero saber antes de qualquer implementação se o brilho, os gradientes e o pulso cabem na meta de memória e se as cores passam no contraste AA, para decidir se o redesign segue.

**Why P1**: V3NF-01 e V3NF-02 pedem a medição antes do resto; a meta da AD-032 já foi apertada duas vezes (LEVE-12).

**Acceptance Criteria**:

1. WHEN o spike roda THEN `spike.md` SHALL registrar, no modo leve (`GSK_RENDERER=cairo`) em 340 × 620 com 3 sessões, a mediana de 5 rodadas de Anonymous + Swap e de RSS de `dev/perf/measure.sh` para a `main` e para o protótipo com brilho, gradientes e pulso (V3NF-01).
2. IF Anonymous + Swap do protótipo passa de 25 MB ou o RSS passa de 80 MB THEN `spike.md` SHALL terminar em `Decisão: voltar ao dono`, com os números e as opções, e nenhuma tarefa depois da T1 SHALL começar (V3NF-01).
3. WHEN o spike roda THEN `spike.md` SHALL registrar o CPU do widget ocioso depois dos pulsos e durante os 3 pulsos, na `main` e no protótipo, e o CPU ocioso do protótipo SHALL ficar dentro da faixa mín–máx da `main` (V3NF-01, V3NF-03).
4. WHEN o spike roda THEN `spike.md` SHALL listar cada par texto/fundo e cada par elemento gráfico/fundo das capturas, nos dois temas, com a razão medida nos pixels do widget desenhado com o tema do sistema, contra 4,5:1 para texto e 3:1 para elementos gráficos (V3NF-02).
5. IF algum par fica abaixo do limite THEN `spike.md` SHALL terminar em `Decisão: voltar ao dono`, com os pares reprovados e as opções (V3NF-02).
6. WHEN o spike testa o pulso THEN `spike.md` SHALL registrar se o GTK pula a animação com `gtk-enable-animations` falso, se o pulso sobrevive à reconstrução do cartão (o `paint` remove e recria todos os filhos a cada evento) e qual técnica fica, com o custo medido de cada uma: `@keyframes` do CSS ou troca de classe em passos (V3NF-01, V3NF-03).
7. IF o spike precisa da tela do dono (o display real, a troca do tema do sistema ou o ponteiro) THEN o worker SHALL parar e pedir o OK antes; sem essa necessidade ele SHALL usar o display virtual de `dev/perf/container.sh` (V3NF-01).
8. The `spike.md` SHALL terminar com exatamente uma linha `Decisão: seguir` ou `Decisão: voltar ao dono` (V3NF-01).

**Independent Test**: Abrir `spike.md`: números de memória, CPU e contraste, e a linha de decisão.

---

### P1: Identidade e pedido de permissão em destaque ⭐ MVP

**User Story**: Como dev que acompanha várias sessões, quero um widget com a cara do ícone e o pedido de permissão em destaque, para notar o pedido de canto de olho.

**Why P1**: É o problema do PRD: identidade e destaque do pedido.

**Acceptance Criteria**:

1. WHEN o sistema está no tema escuro e a lista tem um pedido pendente, uma sessão rodando e sessões em `Terminou` THEN o widget SHALL desenhar a janela expandida como em `.specs/features/widget-redesign-v3/captures/expandido-escuro.png` (V3-01, V3-04).
2. WHEN o sistema está no tema claro e a lista tem os mesmos estados THEN o widget SHALL desenhar a janela expandida como em `.specs/features/widget-redesign-v3/captures/expandido-claro.png` (V3-01, V3-04).
3. The widget SHALL usar a paleta do mockup: fundo escuro `#1b1035` → `#241653` (55%) → `#2e0f3f` a 160°, fundo claro `#f6f4ff` → `#ebe7ff`, âmbar `#ffb648`, ciano `#5ad1ff` no escuro e `#0b6690` no claro, verde-água `#2fd7c4` no escuro e `#0c6f63` no claro, e as demais variáveis do `.stage` de `docs/assets/redesign-widget-v3.html` (V3-01, AD-049).
4. WHEN o tema do sistema muda entre claro e escuro THEN o widget SHALL trocar de paleta na hora, sem reiniciar (V3-01).
5. The widget SHALL manter o ícone do app sem alteração e desenhá-lo no cabeçalho com 34 px (V3-01, AD-026).
6. The widget SHALL manter a fonte do sistema (V3-01, AD-040).
7. WHEN um pedido de permissão está pendente THEN o cartão SHALL mostrar a faixa âmbar com `Pede permissão` e o tempo desde a chegada à direita, o nome da sessão, o bloco monoespaçado com o corpo inteiro (AD-020), borda âmbar de 2 px e brilho âmbar (V3-04).
8. WHEN um pedido chega com o widget rodando THEN o brilho do cartão SHALL pulsar 3 vezes, de 0,8 s cada, e depois ficar parado (V3-04).
9. WHEN o widget redesenha por um evento de outra sessão, por uma reconexão do stream, por redimensionar ou por recolher e expandir THEN o pulso de um pedido que já pulsou SHALL NOT recomeçar (V3-04).
10. IF `gtk-enable-animations` está falso THEN o widget SHALL mostrar o pedido que chega com o brilho parado e sem pulso (V3NF-03).
11. WHEN o terceiro pulso termina THEN o widget SHALL ficar sem animação nem timer do pulso (V3NF-03).
12. The widget SHALL manter os botões `Aprovar`, `Negar` e `Sempre`, os atalhos Enter e Esc e o `Já resolvido` como estão (V3-04).
13. The widget SHALL manter em cada par texto/fundo contraste de pelo menos 4,5:1 e em cada elemento gráfico de pelo menos 3:1, nos dois temas, incluindo `Esperando você`, a lista vazia, `Daemon parado` e `Já resolvido` (V3NF-02).

**Independent Test**: Com o widget aberto, disparar um pedido de permissão: a faixa âmbar e o brilho aparecem e pulsam 3 vezes; tocar em outra sessão não reinicia o pulso. Com `gsettings set org.gnome.desktop.interface enable-animations false`, o pedido aparece sem pulso.

---

### P1: Terminou compacto ⭐ MVP

**User Story**: Como dev, quero cada sessão terminada numa linha só, para limpar as terminadas sem rolar a lista.

**Why P1**: É o cenário 3 do PRD.

**Acceptance Criteria**:

1. WHEN uma sessão em `Terminou` aparece na lista THEN o widget SHALL desenhar o cartão numa linha, com o estado, o nome, `Abrir` e `×`, como as três últimas linhas de `.specs/features/widget-redesign-v3/captures/expandido-escuro.png` e de `.specs/features/widget-redesign-v3/captures/expandido-claro.png` (V3-02).
2. The widget SHALL NOT mostrar o trecho da saída no cartão de `Terminou` (V3-02, AD-050).
3. WHEN o usuário usa `Abrir` no cartão de `Terminou` THEN o widget SHALL chamar `POST /v1/sessions/{id}/open` como hoje (V3-02).
4. WHEN o usuário usa `×` no cartão de `Terminou` THEN o widget SHALL chamar `POST /v1/sessions/{id}/dismiss` como hoje (V3-02).
5. IF o nome da sessão não cabe na linha THEN o widget SHALL cortá-lo com `…` e manter `Abrir` e `×` inteiros, sem alargar a janela (V3-02).
6. The widget SHALL manter o tooltip e o nome acessível `Abrir sessão` e `Dispensar` (AD-019).
7. The widget SHALL manter o cartão de `Esperando você` com `Abrir` embaixo, sem `×` e com a saída em duas linhas sempre (AJU-01, AJU-02, AD-040, AD-041, AD-045), na paleta nova.
8. The widget SHALL manter a expiração de `Terminou` em 2 minutos com o widget expandido (AD-043).
9. WHEN uma sessão está em `Rodando` THEN o widget SHALL desenhá-la como a linha `danio` das capturas (V3-01).

**Independent Test**: Encerrar um turno: a sessão aparece em `Terminou` numa linha com `Abrir` e `×`, sem trecho da resposta.

---

### P1: Contadores no topo ⭐ MVP

**User Story**: Como dev, quero ver no topo quantas sessões pedem ação, rodam e estão prontas, para saber o estado de tudo sem ler a lista.

**Why P1**: É o cenário 2 do PRD.

**Acceptance Criteria**:

1. WHEN o widget está expandido THEN o widget SHALL mostrar abaixo do cabeçalho três contadores, o âmbar, `rodando` e `prontas`, como em `.specs/features/widget-redesign-v3/captures/expandido-escuro.png` e `.specs/features/widget-redesign-v3/captures/expandido-claro.png` (V3-03).
2. The contador âmbar SHALL somar as sessões em `Pede permissão` e em `Esperando você`, contando cada sessão uma vez (V3-03, AD-052).
3. The contador `rodando` SHALL contar as sessões em `Rodando` e o contador `prontas` as sessões em `Terminou` que ainda estão na lista (V3-03).
4. WHEN uma sessão muda de estado, expira, é dispensada ou sai do stream THEN o widget SHALL atualizar os três contadores no mesmo redesenho (V3-03).
5. The contador âmbar SHALL ter o rótulo `precisam de você`, e `precisa de você` quando o número é 1 (V3-03; pergunta 1).
6. WHILE o contador âmbar é 0 o widget SHALL desenhá-lo no estilo neutro dos outros dois e mostrar `0` (V3-03; pergunta 5).
7. The três contadores SHALL substituir o selo `N sessões` do cabeçalho (V3-03, AD-052).

**Independent Test**: Com um pedido pendente, uma sessão esperando, uma rodando e três terminadas: `2`, `1` e `3`.

---

### P1: Pílula com o ícone ⭐ MVP

**User Story**: Como dev com o widget recolhido, quero a pílula com o ícone e âmbar quando há pedido, para notar o pedido sem expandir.

**Why P1**: V3-05; a pílula é o que o dono vê a maior parte do tempo.

**Acceptance Criteria**:

1. WHEN o widget está recolhido com pelo menos um pedido pendente THEN o widget SHALL mostrar a pílula âmbar com o ícone e o texto, como em `.specs/features/widget-redesign-v3/captures/pilula-pendente-escuro.png` no tema escuro e em `.specs/features/widget-redesign-v3/captures/pilula-pendente-claro.png` no claro (V3-05).
2. WHEN o widget está recolhido sem pedido pendente e com sessões rodando THEN o widget SHALL mostrar a pílula neutra com o ícone e o texto, como em `.specs/features/widget-redesign-v3/captures/pilula-tranquila-escuro.png` no tema escuro e em `.specs/features/widget-redesign-v3/captures/pilula-tranquila-claro.png` no claro (V3-05).
3. The pílula SHALL NOT contar as sessões em `Terminou`: o texto leva `pendente`, `rodando` e `esperando`, só as partes diferentes de zero, na ordem da lista, com as regras de flexão e de `Nenhuma sessão` da AD-036 (V3-05, AD-051).
4. WHEN o texto completo não cabe em 340 px THEN a pílula SHALL tirar a parte `rodando` inteira e pôr o texto completo no tooltip; `pendente` e `esperando` nunca saem (V3-05, AD-036).
5. WHEN o widget está recolhido e as únicas sessões visíveis estão em `Terminou` THEN a pílula SHALL mostrar só o ícone, sem texto (V3-05; pergunta 2).
6. WHEN o widget está recolhido e não há sessão visível THEN a pílula SHALL mostrar `Nenhuma sessão` (AD-036).
7. WHEN um pedido chega com o widget recolhido THEN a pílula SHALL pulsar 3 vezes, de 0,8 s cada, e depois ficar parada, e SHALL ficar parada se `gtk-enable-animations` está falso (V3-04, V3NF-03).
8. WHEN o usuário clica na pílula THEN o widget SHALL expandir, e o alfinete e o arraste SHALL continuar como hoje (V3-05).
9. WHILE só há `Esperando você`, `Rodando` ou `Terminou` o widget SHALL desenhar a pílula neutra; só um pedido pendente a pinta de âmbar (V3-05; pergunta 5).

**Independent Test**: Recolher com um pedido pendente: pílula âmbar com `1 pendente · 1 rodando`. Resolver o pedido: pílula neutra com `1 rodando`.

---

### P2: Memória dentro da meta

**User Story**: Como dono, quero que o redesign não custe memória, para o widget continuar leve.

**Why P2**: A meta é da AD-032 e o spike (P1) é o portão; esta história mede o que foi construído.

**Acceptance Criteria**:

1. The widget SHALL ficar, no modo leve, em 340 × 620 e com até 3 sessões, com Anonymous + Swap de até 25 MB e RSS de até 80 MB, medidos com `dev/perf/measure.sh` (V3NF-01, AD-032, AD-044).
2. WHILE nenhum pedido acabou de chegar o widget SHALL ficar com o CPU ocioso dentro da faixa mín–máx medida na `main` (V3NF-03).

**Independent Test**: `dev/perf/measure.sh` com a build de release do widget: as duas linhas dentro da meta.

---

### P2: Documentação e capturas

**User Story**: Como dev do projeto, quero `docs/widget.md` e as capturas de referência atualizados, para o próximo spec partir do que existe.

**Why P2**: Cada feature do widget deixou `docs/widget.md` em dia.

**Acceptance Criteria**:

1. WHEN `sentinel-widget --capture <estado> <arquivo.png>` roda com um dos estados `v3-expandido-claro`, `v3-expandido-escuro`, `v3-pilula-pendente-claro`, `v3-pilula-pendente-escuro`, `v3-pilula-tranquila-claro` ou `v3-pilula-tranquila-escuro` THEN o widget SHALL gravar um PNG com os dados fixos do mockup e o tamanho da captura de mesmo nome (AD-025).
2. The `docs/widget.md` SHALL descrever a paleta, os contadores, o cartão compacto de `Terminou`, a pílula, o pulso e o que as AD-049 a AD-053 substituem.

**Independent Test**: Rodar `--capture` para cada estado e abrir os PNG ao lado das capturas.

---

## Edge Cases

- WHEN uma sessão tem dois pedidos pendentes THEN o contador âmbar SHALL contá-la uma vez.
- WHEN dois pedidos chegam com o widget rodando THEN cada um SHALL pulsar 3 vezes, uma vez cada.
- WHEN um pedido pulsou e o widget recolhe e expande THEN o cartão SHALL ficar parado.
- IF o widget abre com pedidos pendentes no `snapshot` THEN nenhum SHALL pulsar (default marcado `n`).
- IF o nome da sessão é longo THEN o cartão de `Rodando` SHALL cortá-lo com `…` como hoje.
- WHEN o tema do sistema muda com um pulso em andamento THEN o pulso SHALL seguir até o fim com a paleta nova.
- WHEN o stream cai THEN o widget SHALL mostrar `Daemon parado` e manter os contadores do último estado conhecido.

---

## Requirement Traceability

IDs `V3-01` a `V3-05` são os do PRD. `V3NF-01` a `V3NF-03` são `V3-NF-01` a `V3-NF-03` do PRD, sem o segundo hífen por causa do formato de ID dos scripts.

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| V3NF-01 | P1: Spike; P2: Memória | Tasks | Pending |
| V3NF-02 | P1: Spike; P1: Identidade | Tasks | Pending |
| V3NF-03 | P1: Identidade; P1: Pílula; P2: Memória | Tasks | Pending |
| V3-01 | P1: Identidade | Tasks | Pending |
| V3-04 | P1: Identidade; P1: Pílula | Tasks | Pending |
| V3-02 | P1: Terminou compacto | Tasks | Pending |
| V3-03 | P1: Contadores | Tasks | Pending |
| V3-05 | P1: Pílula | Tasks | Pending |

**Coverage:** 8 total, 8 mapped to tasks, 0 unmapped.

---

## Differences from the source

O produto segue o mockup. As substituições de regras anteriores (UI-05, AJU-01 e AJU-02 para `Terminou`, AD-036) estão nas AD-049 a AD-051; as perguntas abertas estão em `## Assumptions & Open Questions`.

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| Selo `N sessões` ausente do cabeçalho; três contadores no topo | Os três contadores no lugar do selo `N sessões` (UIW-19) | y - AD-052 |
| Cartão de `Terminou` numa linha, com `Abrir` e `×` na linha do nome | Igual; substitui a AJU-01 e a AJU-02 para `Terminou` | y - AD-050 |
| Pílula sem a contagem de terminadas | Igual; substitui a parte `terminou` da AD-036 | y - AD-051 |

## Sources

- `docs/PRD Redesign do widget (v3).md` - requisitos V3-01 a V3-05, V3-NF-01 a V3-NF-03, o que substitui e as perguntas abertas do PM.
- `docs/assets/redesign-widget-v3.html` - mockup aprovado pelo dono em 17/12; origem das capturas e das cores.
- ![expandido-escuro](captures/expandido-escuro.png) - binding - janela expandida no tema escuro: cabeçalho com ícone, três contadores, pedido com faixa âmbar e brilho, `Rodando` e três `Terminou` compactos.
- ![expandido-claro](captures/expandido-claro.png) - binding - o mesmo no tema claro.
- ![pilula-pendente-escuro](captures/pilula-pendente-escuro.png) - binding - pílula âmbar com pedido pendente, tema escuro.
- ![pilula-pendente-claro](captures/pilula-pendente-claro.png) - binding - pílula âmbar com pedido pendente, tema claro.
- ![pilula-tranquila-escuro](captures/pilula-tranquila-escuro.png) - binding - pílula neutra com sessão rodando, tema escuro.
- ![pilula-tranquila-claro](captures/pilula-tranquila-claro.png) - binding - pílula neutra com sessão rodando, tema claro.
- `.specs/STATE.md` - AD-019, AD-020, AD-022, AD-026, AD-032, AD-036, AD-040 a AD-045 e as novas AD-049 a AD-053 (a AD-048 é da feature abrir-origem).
- `docs/widget.md`, `.specs/features/widget-interface/` e `.specs/features/widget-ajustes/` - o que muda e o formato.

As capturas foram geradas do mockup com o Chrome sem cabeça em escala 2, com as animações paradas no estado de repouso (o brilho parado, sem o pulso em andamento), e o fundo branco em volta.

---

## Success Criteria

- [ ] O spike termina em `seguir` com memória dentro da AD-032 e contraste AA nos dois temas.
- [ ] Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB no widget construído.
- [ ] Tempo mediano de decisão do pedido ≤ 8 s em `events.jsonl`, sem piora.
- [ ] O dono, depois de 1 semana de uso, aprova o visual sem reserva.
