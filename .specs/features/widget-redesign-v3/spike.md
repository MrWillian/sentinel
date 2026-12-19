# Spike T1: memória, CPU e contraste do widget v3

**Spec**: `.specs/features/widget-redesign-v3/spec.md` (P1: Spike de memória e contraste, AC 1 a 8)
**Base**: `main` em `7818fba`
**Resultado**: a memória e o CPU cabem; o contraste do tema claro não passa. Decisão no fim do arquivo.

## Como foi medido

- Protótipo descartável sobre a `main`, **fora do histórico** (não está neste PR): `@define-color` da paleta do mockup por tema, gradiente `160deg` na janela, cartão do pedido com borda âmbar de 2 px e `box-shadow: 0 0 22px` âmbar a 44%, faixa âmbar, três contadores, ícone de 34 px no cabeçalho e de 30 px na pílula, `Terminou` numa linha, pílula âmbar, e o pulso nas duas técnicas (escolhidas por `SPIKE_PULSE=a|b|off`). O selo `N sessões` saiu, como no v3. A janela abre em 340 × 620.
- **A**: `@keyframes arrive` (0,8 s, 3 vezes, `box-shadow` de 0 a 12 px de espalhamento) com `animation-delay` negativo igual ao tempo decorrido; o cartão recriado retoma a fase.
- **B**: passos de 0,4 s por timeout único que liga o redesenho, com as classes `glow-on` e `glow-off`; 6 passos.
- Release, imagem `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), `GSK_RENDERER=cairo`, display virtual (Xvfb) do `dev/perf/container.sh`. Nada tocou a tela do dono (AC 7).
- Memória: `dev/perf/container.sh <widget> --runs 5 --renderer cairo --sessions 3`, depois dos pulsos (30 s de acomodação). O pico durante os pulsos vem de um script descartável que lê `smaps_rollup` a cada 100 ms por 3 s depois da chegada do pedido (3 rodadas por variante).
- CPU: `dev/perf/cpu.sh --idle 60 --animation 20` (3 rodadas por binário) e o mesmo script descartável para a janela dos 3 pulsos e o ocioso depois deles (3 rodadas). Resolução do CPU: 1 tick = 10 ms.
- Contraste: `--capture v3-*` do protótipo (seis capturas e uma versão alta do expandido, para ver `Terminou`), razão WCAG 2.1 entre os pixels do texto ou do elemento e os do fundo, nos dois temas.

## 1. Memória (AC 1, 2)

`dev/perf/measure.sh`, 5 rodadas, 340 × 620, 3 sessões, cairo, em KiB: mediana (mín–máx).

| Binário | RSS | Anonymous (+ Swap 0) |
| --- | --- | --- |
| `main` | 63 536 (63 436–63 848) = 62,0 MiB | 14 372 (14 220–14 912) = 14,0 MiB |
| protótipo, pulso A | 66 136 (66 080–66 212) = 64,6 MiB | 15 476 (15 388–15 532) = 15,1 MiB |
| protótipo, pulso B | 66 156 (66 064–66 296) = 64,6 MiB | 15 448 (15 440–15 548) = 15,1 MiB |

O contêiner não tem swap; o `Swap` do `smaps_rollup` é 0, então Anonymous + Swap = Anonymous. O custo do protótipo é de cerca de +2,6 MiB de RSS e +1,1 MiB de Anonymous sobre a `main`, e as duas técnicas ficam iguais: o pulso não deixa memória depois que acaba.

Durante os 3 pulsos (máximo em 3 s, 3 rodadas, KiB, Anonymous + Swap / RSS):

| Binário | Anonymous + Swap | RSS |
| --- | --- | --- |
| `main` (sem pulso; mesma chegada do pedido) | 14 420–14 564 | 63 408–63 760 |
| pulso A | 14 784–14 848 | 64 480–64 808 |
| pulso B | 14 780–14 872 | 64 844–65 032 |

**Meta (AD-032): Anonymous + Swap ≤ 25 MB e RSS ≤ 80 MB. Passa nas duas técnicas, com folga de cerca de 10 MB e 15 MB.**

## 2. CPU (AC 3)

`dev/perf/cpu.sh`, widget sem sessão, 3 rodadas:

| Binário | Ocioso (60 s) | Recolher e expandir (20 s) |
| --- | --- | --- |
| `main` | 0,08 / 0,07 / 0,07 % | 0,44 / 0,45 / 0,40 % |
| protótipo | 0,05 / 0,10 / 0,05 % | 0,54 / 0,68 / 0,59 % |

Com 3 sessões, 3 rodadas, em % de um núcleo:

| Binário | Durante os 3 pulsos (3 s) | Ocioso depois dos pulsos (30 s) |
| --- | --- | --- |
| `main` (sem pulso) | 0,3 / 1,0 / 1,0 % (1 a 3 ticks) | 0,07 / 0,10 / 0,10 % |
| pulso A | 8,6 / 8,3 / 8,9 % (25 a 27 ticks) | 0,07 / 0,07 / 0,07 % |
| pulso B | 2,6 / 2,6 / 2,6 % (8 ticks) | 0,07 / 0,03 / 0,13 % |

- Durante o pulso, o A custa cerca de 8,6 % de um núcleo por 2,4 s (o Cairo redesenha o `box-shadow` borrado a cada quadro) e o B cerca de 2,6 %. É um custo único por pedido que chega; nenhum dos dois deixa timer ou animação depois do terceiro pulso.
- O ocioso do protótipo fica na ordem de 0,03 a 0,13 %, a mesma da `main` (0,07 a 0,10 %). Em dois pontos ele sai da faixa mín–máx da `main` por 1 a 2 ticks (10 a 20 ms de CPU em 30 a 60 s): o 0,10 % do protótipo no `cpu.sh` contra o máximo de 0,08 % da `main`, e o 0,13 % do B depois dos pulsos. Com a resolução de 10 ms e só 3 rodadas da `main`, a diferença é de ruído, mas o AC 3 exige estar dentro da faixa e nesses dois pontos o protótipo ficou fora dela; o A, nas medições com sessões, ficou dentro. Para fechar o AC 3 sem dúvida, a T-final repete a medição com mais rodadas.

## 3. Contraste (AC 4, 5)

Razão medida nos pixels das capturas do protótipo. Texto exige 4,5:1; elemento gráfico exige 3:1. Para cada par, a coluna "Cor 1" e "Cor 2" são os dois pixels medidos (o mais distante do fundo na região, e o fundo mais comum).

| Tema | Par | Tipo | Cor 1 | Cor 2 | Razão | Mín. | Resultado |
| --- | --- | --- | --- | --- | --- | --- | --- |
| escuro | Cabeçalho: título "Sentinel" | texto | `#f1efff` | `#1d113b` | 15.50:1 | 4.5:1 | passa |
| escuro | Cabeçalho: ponto de conexão | gráfico | `#1c113a` | `#5ad1ff` | 10.08:1 | 3.0:1 | passa |
| escuro | Cabeçalho: alfinete | gráfico | `#5ad1ff` | `#1e123e` | 9.91:1 | 3.0:1 | passa |
| escuro | Cabeçalho: recolher | gráfico | `#ebe8fa` | `#1e123f` | 14.38:1 | 3.0:1 | passa |
| escuro | Cabeçalho: fechar | gráfico | `#f1efff` | `#1e1240` | 15.24:1 | 3.0:1 | passa |
| escuro | Contador âmbar: número e rótulo | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| escuro | Contador rodando: número e rótulo | texto | `#b7b0dc` | `#2d224d` | 7.09:1 | 4.5:1 | passa |
| escuro | Contador terminaram: número e rótulo | texto | `#b7b0dc` | `#2e2350` | 6.97:1 | 4.5:1 | passa |
| escuro | Contador âmbar: preenchimento / fundo da janela | gráfico | `#ffb648` | `#1d113c` | 10.05:1 | 3.0:1 | passa |
| escuro | Contador neutro: borda / fundo da janela | gráfico | `#433e70` | `#1e123f` | 1.78:1 | 3.0:1 | **reprova** |
| escuro | Título do grupo `PEDE PERMISSÃO` (âmbar sobre a janela) | texto | `#ffb648` | `#1f1342` | 9.79:1 | 4.5:1 | passa |
| escuro | Subtítulo `Pede permissão` (âmbar sobre o cartão) | texto | `#ffb748` | `#2f2352` | 8.17:1 | 4.5:1 | passa |
| escuro | Nome da sessão (`dev-mobile`) | texto | `#f1efff` | `#2f2351` | 12.52:1 | 4.5:1 | passa |
| escuro | Faixa: `Pede permissão` | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| escuro | Faixa: tempo `40 s` | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| escuro | Bloco de código: ferramenta `Bash` | texto | `#5ad1ff` | `#0f0822` | 11.13:1 | 4.5:1 | passa |
| escuro | Bloco de código: comando | texto | `#f1efff` | `#0f0822` | 17.19:1 | 4.5:1 | passa |
| escuro | Botão `Aprovar` | texto | `#53d2f6` | `#10142e` | 10.26:1 | 4.5:1 | passa |
| escuro | Botão `Negar` | texto | `#ffffff` | `#c01c28` | 6.11:1 | 4.5:1 | passa |
| escuro | Botão `Sempre` | texto | `#f1efff` | `#302549` | 12.47:1 | 4.5:1 | passa |
| escuro | Borda âmbar do pedido / fundo ao redor (com o brilho) | gráfico | `#ffb648` | `#533d56` | 5.55:1 | 3.0:1 | passa |
| escuro | Borda âmbar do pedido / fundo do cartão de pedido | gráfico | `#ffb648` | `#1b1035` | 10.27:1 | 3.0:1 | passa |
| escuro | Título do grupo `ESPERANDO VOCÊ` (ciano) | texto | `#5ad1ff` | `#251551` | 9.20:1 | 4.5:1 | passa |
| escuro | Ícone `?` de Esperando você | gráfico | `#5ad1ff` | `#393e73` | 5.69:1 | 3.0:1 | passa |
| escuro | Nome `infra` | texto | `#f1efff` | `#34255b` | 11.87:1 | 4.5:1 | passa |
| escuro | Subtítulo `Esperando você` | texto | `#b7b0dc` | `#352459` | 6.63:1 | 4.5:1 | passa |
| escuro | Botão `Abrir` (Esperando você) | texto | `#f1efff` | `#493767` | 9.15:1 | 4.5:1 | passa |
| escuro | Título do grupo `RODANDO` | texto | `#b7b0dc` | `#23154f` | 7.94:1 | 4.5:1 | passa |
| escuro | Nome `danio` | texto | `#f1efff` | `#32265d` | 11.80:1 | 4.5:1 | passa |
| escuro | Estado `Rodando · 5 min` | texto | `#b7b0dc` | `#33265e` | 6.49:1 | 4.5:1 | passa |
| escuro | Ícone de rodando | gráfico | `#b7b0dc` | `#413569` | 5.29:1 | 3.0:1 | passa |
| escuro | Título do grupo `TERMINOU` (verde-água) | texto | `#2fd7c4` | `#241653` | 8.85:1 | 4.5:1 | passa |
| escuro | Terminou: nome da sessão | texto | `#f1efff` | `#34255d` | 11.81:1 | 4.5:1 | passa |
| escuro | Terminou: `Abrir` | texto | `#f1efff` | `#34255b` | 11.87:1 | 4.5:1 | passa |
| escuro | Terminou: `×` | gráfico | `#f1efff` | `#34245b` | 11.96:1 | 3.0:1 | passa |
| escuro | Terminou: ícone de visto | gráfico | `#2fd7c4` | `#333f6c` | 5.63:1 | 3.0:1 | passa |
| escuro | Pílula pendente: texto | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| escuro | Pílula tranquila: texto | texto | `#ffffff` | `#1b1035` | 17.92:1 | 4.5:1 | passa |
| claro | Cabeçalho: título "Sentinel" | texto | `#1b1035` | `#f5f3ff` | 16.34:1 | 4.5:1 | passa |
| claro | Cabeçalho: ponto de conexão | gráfico | `#0b6690` | `#f5f3ff` | 5.77:1 | 3.0:1 | passa |
| claro | Cabeçalho: alfinete | gráfico | `#0b6690` | `#f4f2ff` | 5.72:1 | 3.0:1 | passa |
| claro | Cabeçalho: recolher | gráfico | `#21173b` | `#f4f2ff` | 15.19:1 | 3.0:1 | passa |
| claro | Cabeçalho: fechar | gráfico | `#1b1035` | `#f4f1ff` | 16.10:1 | 3.0:1 | passa |
| claro | Contador âmbar: número e rótulo | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| claro | Contador rodando: número e rótulo | texto | `#554c80` | `#ffffff` | 7.69:1 | 4.5:1 | passa |
| claro | Contador terminaram: número e rótulo | texto | `#554c80` | `#ffffff` | 7.69:1 | 4.5:1 | passa |
| claro | Contador âmbar: preenchimento / fundo da janela | gráfico | `#ffb648` | `#f4f2ff` | 1.58:1 | 3.0:1 | **reprova** |
| claro | Contador neutro: borda / fundo da janela | gráfico | `#dad7e2` | `#f4f2ff` | 1.28:1 | 3.0:1 | **reprova** |
| claro | Título do grupo `PEDE PERMISSÃO` (âmbar sobre a janela) | texto | `#ffb648` | `#f3f1ff` | 1.56:1 | 4.5:1 | **reprova** |
| claro | Subtítulo `Pede permissão` (âmbar sobre o cartão) | texto | `#ffb647` | `#ffffff` | 1.75:1 | 4.5:1 | **reprova** |
| claro | Nome da sessão (`dev-mobile`) | texto | `#1b1035` | `#ffffff` | 17.92:1 | 4.5:1 | passa |
| claro | Faixa: `Pede permissão` | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| claro | Faixa: tempo `40 s` | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| claro | Bloco de código: ferramenta `Bash` | texto | `#0b6690` | `#efecff` | 5.46:1 | 4.5:1 | passa |
| claro | Bloco de código: comando | texto | `#1b1035` | `#efecff` | 15.45:1 | 4.5:1 | passa |
| claro | Botão `Aprovar` | texto | `#53d2f6` | `#10142e` | 10.26:1 | 4.5:1 | passa |
| claro | Botão `Negar` | texto | `#ffffff` | `#e01b24` | 4.83:1 | 4.5:1 | passa |
| claro | Botão `Sempre` | texto | `#1b1035` | `#e0ddeb` | 13.40:1 | 4.5:1 | passa |
| claro | Borda âmbar do pedido / fundo ao redor (com o brilho) | gráfico | `#ffb648` | `#fff3e1` | 1.59:1 | 3.0:1 | **reprova** |
| claro | Borda âmbar do pedido / fundo do cartão de pedido | gráfico | `#ffb648` | `#f6f4ff` | 1.60:1 | 3.0:1 | **reprova** |
| claro | Título do grupo `ESPERANDO VOCÊ` (ciano) | texto | `#0b6690` | `#efecff` | 5.46:1 | 4.5:1 | passa |
| claro | Ícone `?` de Esperando você | gráfico | `#0b6690` | `#dae8ee` | 5.05:1 | 3.0:1 | passa |
| claro | Nome `infra` | texto | `#1b1035` | `#ffffff` | 17.92:1 | 4.5:1 | passa |
| claro | Subtítulo `Esperando você` | texto | `#554c80` | `#ffffff` | 7.69:1 | 4.5:1 | passa |
| claro | Botão `Abrir` (Esperando você) | texto | `#1b1035` | `#e8e7eb` | 14.56:1 | 4.5:1 | passa |
| claro | Título do grupo `RODANDO` | texto | `#554c80` | `#f1eeff` | 6.74:1 | 4.5:1 | passa |
| claro | Nome `danio` | texto | `#1b1035` | `#ffffff` | 17.92:1 | 4.5:1 | passa |
| claro | Estado `Rodando · 5 min` | texto | `#554c80` | `#ffffff` | 7.69:1 | 4.5:1 | passa |
| claro | Ícone de rodando | gráfico | `#554c80` | `#edecef` | 6.53:1 | 3.0:1 | passa |
| claro | Título do grupo `TERMINOU` (verde-água) | texto | `#0c6f63` | `#f0edff` | 5.26:1 | 4.5:1 | passa |
| claro | Terminou: nome da sessão | texto | `#1b1035` | `#ffffff` | 17.92:1 | 4.5:1 | passa |
| claro | Terminou: `Abrir` | texto | `#1b1035` | `#ffffff` | 17.92:1 | 4.5:1 | passa |
| claro | Terminou: `×` | gráfico | `#1b1035` | `#ffffff` | 17.92:1 | 3.0:1 | passa |
| claro | Terminou: ícone de visto | gráfico | `#0c6f63` | `#dae9e7` | 4.84:1 | 3.0:1 | passa |
| claro | Pílula pendente: texto | texto | `#1b1035` | `#ffb648` | 10.27:1 | 4.5:1 | passa |
| claro | Pílula tranquila: texto | texto | `#1b1035` | `#f6f4ff` | 16.47:1 | 4.5:1 | passa |


### Âmbar sobre fundo claro (linha própria)

Com os valores do mockup, `#ffb648` sobre os fundos claros:

| Fundo | Razão | Exigido |
| --- | --- | --- |
| `#ebe7ff` (fim do gradiente da janela) | 1,45:1 | 3:1 gráfico, 4,5:1 texto |
| `#f6f4ff` (início do gradiente) | 1,60:1 | idem |
| `#ffffff` (cartão claro) | 1,74:1 | idem |

A faixa de 1,45:1 a 1,74:1 esperada se confirma. Para comparação, no tema escuro o âmbar sobre `#1b1035` dá 10,27:1 e sobre `#2e0f3f` dá 9,58:1.

### Pares reprovados

| Par | Tema | Razão | Origem |
| --- | --- | --- | --- |
| Título do grupo `PEDE PERMISSÃO` (texto âmbar sobre a janela) | claro | 1,56:1 | âmbar sobre claro |
| Subtítulo `Pede permissão` (texto âmbar sobre o cartão branco) | claro | 1,75:1 | âmbar sobre claro |
| Contador âmbar / fundo da janela (gráfico) | claro | 1,58:1 | âmbar sobre claro |
| Borda âmbar do pedido / fundo ao redor com o brilho (gráfico) | claro | 1,59:1 | âmbar sobre claro |
| Borda âmbar do pedido / fundo do cartão do pedido (gráfico) | claro | 1,60:1 | âmbar sobre claro |
| Borda do contador neutro / fundo da janela (gráfico) | escuro | 1,78:1 | `--line` translúcido (`#9fb3ff33`) |
| Borda do contador neutro / fundo da janela (gráfico) | claro | 1,28:1 | `--line` translúcido (`#2416532b`) |

Todo o resto passa nos dois temas, inclusive o texto escuro sobre o âmbar da faixa, do contador e da pílula (10,27:1), `Terminou`, `Esperando você` e o ciano e o verde-água do tema claro (`#0b6690` a 5,46:1 e `#0c6f63` a 5,26:1 sobre os fundos mais escuros). O `Negar` do tema claro passa por pouco (4,83:1).

Notas sobre a medição:

- O único par de âmbar que importa de verdade no v3 é a borda do pedido, o contador âmbar quando é maior que zero e a pílula pendente fora da janela. O texto sobre âmbar usa `#1b1035` e passa; o que reprova é o âmbar como cor de **primeiro plano** (o título do grupo e o subtítulo do cartão antigo, que o v3 pode trocar por outra cor) e como **borda e preenchimento** contra o fundo claro.
- A borda do contador neutro é decorativa se o texto do contador já o identifica (WCAG 1.4.11 só pede contraste do que é preciso para perceber o componente); a spec, porém, pede 3:1 em todo elemento gráfico, então a linha fica listada.
- A pílula recolhida flutua sobre o desktop do dono; o fundo dela não é mensurável aqui, então só o par texto/pílula entrou.
- O `Aprovar` dá a mesma razão nos dois temas porque o botão não muda com o tema: no mockup ele é o gradiente `#2fd7c4` → `#5ad1ff` com texto fixo `#10142e` (10,02:1 sobre `#2fd7c4` e 10,33:1 sobre `#5ad1ff`; a tabela mostra o pixel do gradiente sob o texto, igual nas duas capturas).
- Os pontos de amostra são regiões fixas das capturas (o primeiro plano é o pixel mais distante do fundo na região, que aproxima a cor cheia do glifo); o contraste de texto antialiasado pode ficar um pouco abaixo do nominal.

## 4. Pulso: o que o GTK faz (AC 6)

Sonda: um pixel ao lado da borda do cartão amostrado a cada 40 ms (`XGetImage` no display virtual).

| Pergunta | Resultado |
| --- | --- |
| `@keyframes` com `box-shadow` e `animation-delay` negativo funcionam no GTK 4.14.5? | Sim. A sonda mostra 3 pulsos de 0,8 s (picos em 0,24 s, 1,04 s e 1,81 s) e depois o brilho parado. |
| O GTK pula a animação com `gtk-enable-animations` falso? | Sim. Com a configuração falsa e o protótipo forçado a pôr a classe do pulso mesmo assim (`SPIKE_FORCE=1`), o pixel fica parado durante os 3 s e o CPU da janela fica em 2 ticks (como sem pulso). No A o GTK sozinho já deixa o brilho parado; no B, que troca classes por timeout, o `ui` precisa ler `gtk-enable-animations`, e a pílula também, se não usar a mesma técnica. |
| O pulso sobrevive à reconstrução do cartão (o `paint` remove e recria os filhos)? | **A**: sim. Com um evento de outra sessão 1,0 s depois da chegada, os picos ficam em 0,24 s, 1,04 s e 1,81 s, iguais aos da execução sem evento: o `animation-delay` negativo retoma a fase. **B**: sim, porque o `Model` guarda o passo (o brilho liga em 0,84 s e desliga em 1,2 s, no ritmo de 0,4 s), mas cada passo é um redesenho inteiro. |
| Aspecto | A é suave (32 a 43 valores de cor distintos na sonda); B é em degraus (2 valores: ligado e desligado). |
| Custo medido (seção 2) | A: ~8,6 % de núcleo por 2,4 s, sem memória extra. B: ~2,6 % de núcleo por 2,4 s, sem memória extra. Os dois acabam sem timer nem animação. |

**Técnica que fica: A** (`@keyframes` com atraso negativo), como o design prefere: o pulso é suave, o GTK para sozinho depois do terceiro pulso, a fase sobrevive à reconstrução sem timer nosso e o GTK já respeita `gtk-enable-animations`. O custo de CPU (8,6 % por 2,4 s, uma vez por pedido) é transitório e não afeta o ocioso nem a memória. O B fica de reserva se o dono medir o custo do A no desktop e não gostar.

## 5. Achados de layout do protótipo

- Em 340 px os rótulos dos contadores truncam (`precisa…`, `termin…`) com a fonte do sistema (Ubuntu Sans 11) e o preenchimento de 8 px × 12 px. O rótulo `precisam de você` precisa de fonte menor, de duas linhas ou de outro preenchimento nos contadores.
- Sem tirar o selo `N sessões`, o cabeçalho com o ícone de 34 px alargava a janela para 374 px. Com os contadores no lugar do selo ela volta a 340 px.

## Resultado

| Critério | Resultado |
| --- | --- |
| Memória, Anonymous + Swap ≤ 25 MB | passa (15,1 MiB, pico de 14,9 MB durante o pulso) |
| Memória, RSS ≤ 80 MB | passa (64,6 MiB, pico de 65,0 MB durante o pulso) |
| CPU ocioso dentro da faixa mín–máx da `main` | fora da faixa em dois pontos por 1 a 2 ticks (10 a 20 ms de CPU), provavelmente ruído; dentro com o A em sessões (seção 2) |
| Contraste AA nos dois temas | **reprova**: 5 pares no claro (todos o âmbar sobre claro) e 2 bordas neutras |

O AC 5 manda voltar ao dono quando algum par fica abaixo do limite. As cores do tema escuro estão todas dentro; o problema é o âmbar `#ffb648` no tema claro, e as bordas translúcidas `--line`.

### Opções de cor para o dono

1. **Âmbar escurecido no tema claro, só onde ele é cor de texto ou de borda** (mantém `#ffb648` como preenchimento da faixa, do contador e da pílula, onde o texto `#1b1035` já dá 10,27:1):
   - `#9a5700`: 5,16:1 sobre `#f6f4ff`, 4,66:1 sobre `#ebe7ff`, 5,62:1 sobre branco. Passa 4,5:1 (texto) e 3:1 (gráfico) em todos os fundos claros. É a opção mais próxima do âmbar: um laranja-queimado.
   - `#bb6f00`: 3,58:1 sobre `#f6f4ff`, 3,23:1 sobre `#ebe7ff`, 3,90:1 sobre branco. Só passa os 3:1 (borda do pedido, contorno do contador); **não** serve para texto.
   - `#8f5200`: 5,72:1 / 5,16:1 / 6,22:1; mais marrom, com folga.
2. **Preenchimento âmbar com contorno escuro no tema claro**: manter `#ffb648` como fundo da faixa, do contador e da pílula, e dar ao cartão do pedido e ao contador um contorno de `#1b1035` (17,9:1) ou do âmbar escurecido de 2 px. O preenchimento deixa de ser o único sinal que separa do fundo (a regra 1.4.11 aceita que o contorno carregue os 3:1).
3. **Linhas neutras (`--line`)**: no escuro, `#7b75b5` sobre `#1e123f` dá 4,16:1 (ou `#6f69a8`, 3,51:1); no claro, `#7b75a8` dá 3,90:1 sobre `#f6f4ff` e 3,52:1 sobre `#ebe7ff` (ou `#857fb0`, 3,41:1 / 3,08:1). Ou o dono aceita as bordas dos contadores neutros como decorativas (o número e o rótulo já os identificam) e a spec troca "todo elemento gráfico" por "todo elemento gráfico que carrega informação".
### Recomendação

Âmbar `#ffb648` fica como preenchimento (faixa, contador, pílula) nos dois temas. No tema claro, usar `#9a5700` onde o âmbar é cor de texto ou de borda: 5,16:1 sobre `#f6f4ff`, 4,66:1 sobre `#ebe7ff` e 5,62:1 sobre branco, acima de 4,5:1 e de 3:1 em todos os fundos claros. Juntar a opção 3: `--line` em `#7b75b5` no escuro (4,16:1) e `#7b75a8` no claro (3,90:1 e 3,52:1). Com as duas, todos os pares medidos passam nos dois temas, sem mudar o tema escuro nem o preenchimento do mockup.

A feature para aqui: nenhuma tarefa depois da T1 começa antes da resposta do dono (AC 2 e 5).

Decisão: voltar ao dono

Dono, 2026-12-19: cores aprovadas; seguir.
