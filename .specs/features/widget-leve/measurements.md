# Widget leve: medidas da fase 2

## Passo 1: imagem de perf com as bibliotecas do desktop

`dev/perf/Dockerfile.noble` (imagem `sentinel-perf:noble`), escolhida com `PERF_IMAGE=noble dev/perf/container.sh`. A imagem de desenvolvimento (bookworm, GTK 4.8.3) continua como está.

| Pacote | Desktop do dono | `sentinel-perf:noble` |
| --- | --- | --- |
| `libgtk-4-1` | 4.14.5+ds-0ubuntu0.10 | 4.14.5+ds-0ubuntu0.10 |
| `libadwaita-1-0` | 1.5.0-1ubuntu2 | 1.5.0-1ubuntu2 |
| glibc | 2.39 | 2.39 (Ubuntu 24.04) |
| rustc | (não instalado) | 1.95.0 |

Além das versões, a imagem leva o que o widget também mapeia no desktop: `librsvg` com o loader SVG, a fonte Ubuntu, os temas Yaru, as bibliotecas GL e os módulos ibus, gvfs e gstreamer. O `container.sh` monta as fontes do host só para leitura (`/usr/share/fonts`, `/etc/fonts`, `/var/cache/fontconfig`) e grava a fonte e o tema de ícones do dono em `settings.ini`. Contêiner com `--cpus 2 --memory 4g`, Xvfb 1280x800x24.

## Passo 2: binários de release

Compilados dentro da imagem (`PERF_IMAGE=noble dev/perf/container.sh --build`, saída em `target/noble/release/`), do código de `b449053` (`git diff b449053 -- src widget Cargo.toml Cargo.lock` vazio). Os mesmos arquivos rodam no contêiner e no desktop; no host, `ldd` resolve todas as bibliotecas.

| Binário | sha256 |
| --- | --- |
| `sentinel-widget` | `5966c67b8b05c6a86859df45166639076b16dca0223395164255d80cb11efa45` |
| `sentinel` | `ba280fac0a97ea99bf3aa9f31e32e14c0876878e685417cb7b6035c8ae8567a8` |

## Passo 3: ocioso no contêiner, e a validação contra o desktop

5 execuções por linha, janela 340x620, `renderer=GskCairoRenderer modo=leve` (linha do log) em todas. Valores em KiB: mediana (mín–máx). O mesmo binário nos dois lados, em 2026-12-07.

| Estado | Onde | Anonymous | Rss |
| --- | --- | --- | --- |
| ocioso | desktop | 15316 (13952–15504) | 64000 (62640–64120) |
| ocioso | contêiner, primeira imagem (sem SVG, fontes e temas) | 8428 (8388–8444), 342x620 | 40348 (39928–40420) |
| ocioso | contêiner com a imagem corrigida, sem as fontes do host | 12796 (12792–12804) | 57204 (56740–57588) |
| ocioso | **contêiner final** (imagem corrigida e fontes do host) | **13304 (13300–13940)** | 60976 (60812–61660) |
| 3 sessões, 1 pedido pendente | desktop | 15288 (15260–15988) | 64764 (63212–65608) |
| 3 sessões, 1 pedido pendente | contêiner final | 14276 (14188–14352) | 62644 (62524–62936) |

**Diferença do contêiner final para o desktop:** ocioso, 2012 KiB abaixo (13,1%); com 3 sessões, 1012 KiB abaixo (6,6%). A validação de ≤ 10% **não passa no ocioso**.

**Onde está a diferença.** Os mapeamentos de bibliotecas batem um a um; o que sobra no desktop está em `[heap]` e `[anon]`. A causa não foi investigada além disso (hipótese do Tech Lead: Xvfb contra XWayland, monitores, cursor e fontes). As medidas do desktop variam cerca de 1,5 a 2 MB entre execuções, o tamanho da própria diferença.

**Decisão do Tech Lead (2026-12-07): o soak do contêiner vale como LEVE-12.** Base: as duas conferências (ocioso 13,1% abaixo; 3 sessões com 1 pedido pendente, 6,6%), o ruído do próprio desktop (ocioso de 13952 a 15504 KiB) e a conclusão de que a diferença está dentro desse ruído. No lugar de um soak no desktop vem uma leitura do uso real, depois da T9.

## T5: capturas no modo leve

`sentinel-widget --capture` do binário do passo 2, no desktop do dono: `expandido-claro`, `expandido-escuro` e `recolhido-pilula`, as três com `renderer=GskCairoRenderer modo=leve`, gravadas em `.specs/features/widget-interface/captures/*.running.png` (760x1240 e 520x280, os tamanhos dos mockups).

Julgadas por quem as gerou (sem sub-agente de telas, que roda no fim da feature):

| Captura | Contra a captura anterior (GL) | Contra o mockup |
| --- | --- | --- |
| `expandido-claro` | igual, mais o `×` do cabeçalho (AD-030, posterior à captura anterior) | sem diferença nova |
| `expandido-escuro` | igual, mais o `×` do cabeçalho | sem diferença nova |
| `recolhido-pilula` | igual; só o antialiasing do texto muda | sem diferença nova |

As diferenças que já existiam entre as capturas da `widget-interface` e os mockups (cor de destaque do sistema, comando quebrado em duas linhas, "Negar" preenchido) continuam as mesmas: o modo leve não criou nenhuma.

## T6: ocioso e com 3 sessões contra a meta (AD-032)

Desktop do dono, `dev/perf/measure.sh`, 5 execuções, 340x620, monitores `DP-1@0,0=1.0 HDMI-1@1366,0=1.0`, binário do passo 2 (rodado de `target/noble/release`, sem instalar). As 3 sessões vêm de um daemon de sandbox (`--sessions 3`): uma pedindo permissão, uma esperando e uma rodando; o daemon tinha 3 sessões e 1 pedido pendente em cada leitura. Nada foi aprovado.

| Estado | Anonymous (meta ≤ 25 MB) | Rss (meta ≤ 80 MB) | Veredito |
| --- | --- | --- | --- |
| ocioso | 15316 KiB (13952–15504) | 64000 KiB (62640–64120) | dentro |
| 3 sessões | 15288 KiB (15260–15988) | 64764 KiB (63212–65608) | dentro |

Uma primeira corrida com 3 sessões foi descartada: as sessões abriram antes de o widget conectar, o daemon liberou o pedido (ninguém podia mostrá-lo) e a leitura ficou com 0 pendentes.

## T7: CPU

Desktop do dono, `dev/perf/cpu.sh`: percentual de **um núcleo**, de `utime+stime` do processo do widget. Widget leve conectado a um daemon de sandbox sem sessões, 30 s de acomodação antes. Na animação, `recolher` e `expandir` por cliques reais (XTest) a cada 1,5 s, com a troca de tamanho da janela conferida em cada clique.

| Medida | Janela de tempo | CPU média | Contra LEVE-13/14 |
| --- | --- | --- | --- |
| ocioso, 5 min | 22:38:34 às 22:43:34 | **0,20%** (0,61 s em 300 s) | dentro de ≤ 1% |
| animação, 1 min | 22:36:10 às 22:37:09 | **0,74%** (0,44 s em 59,6 s); 35 trocas, 0 cliques sem efeito | registrada |

**Condições.** Nas 23 amostras da corrida ociosa (a cada 15 s) não houve `cargo` nem `rustc`, nem contêiner de desenvolvimento. O soak do contêiner de perf rodava ao mesmo tempo; o `docker stats` dele ficou entre 0,06% e 17% (os valores baixos e altos vêm da amostra cair entre os ticks de 4 s ou sobre eles).

**Descartes.**

- Uma primeira checagem, às 22:29:03, achou um `cargo test` de outro worktree rodando; a medida não começou.
- Uma corrida completa das 22:30:13 às 22:37:09 teve o ocioso descartado: o intervalo começou às 22:30:44, dentro da faixa que o coordenador mandou descartar (22:27 a ~22:31), embora nenhuma amostra tenha achado build. O valor foi o mesmo, 0,20%. A animação dessa corrida ficou fora da faixa e é a da tabela.
- Um ensaio de 17 s (22:24:28 às 22:25:41), feito para conferir os cliques, não conta como medida.

## T8: soak de 2 h no contêiner (interrompido)

`PERF_IMAGE=noble dev/perf/container.sh --soak target/noble/release/sentinel-widget --minutes 120 --interval 5`, contêiner `sentinel-perf-260793`, iniciado em 2026-12-07 às 22:21:44.

**A corrida não terminou.** A máquina foi desligada em 2026-12-08 às 00:13 e o contêiner saiu com código 137 às 00:13:47 (`OOMKilled=false`), aos 112 dos 120 min. O `soak.sh` só imprime o resumo no fim: não há resumo, nem veredito, e o LEVE-12 não fecha com esta corrida. Nada foi rodado de novo.

O CSV parcial (`target/perf/soak-leve-noble-b449053.csv`, não versionado) tem 23 amostras, até o minuto 110:

| Minuto | Anonymous | Rss | Sessões |
| --- | --- | --- | --- |
| 0,07 | 14524 KiB | 63900 KiB | 3 |
| 5–50 | 15436–15476 KiB | 46616–63428 KiB | 6–7 |
| 55–60 | 12612 KiB | 43752 KiB | 6–7 |
| 65–110 | 6272–6324 KiB | 32948–33240 KiB | 6–7 |

Pico de Anonymous: 15476 KiB. A queda a partir do minuto 45 (Rss) e do 55 (Anonymous) não foi investigada. Hipótese: páginas levadas para a swap, que saem de Anonymous e Rss; o CSV não grava `Swap`, então não dava para conferir (a corrida parcial abaixo conferiu).

## T8: corrida parcial de 48 min (só indicativa)

Feita em 2026-12-08, das 22:12 às 23:00, no mesmo contêiner de GTK 4.14.5 (`PERF_IMAGE=noble`), sem a tela do dono (Xvfb), **sem limite de memória** (`PERF_MEMORY=none`; a corrida interrompida acima usou o `--memory 4g` do `container.sh`, que não chegou a pesar) e com `--minutes 48 --interval 1`. Não é o soak de 2 h: foi encurtada de propósito porque o dono ia desligar o PC cerca de 1 h depois (o desligamento veio às 23:53; a corrida terminou sozinha, às 23:00). **Corrida parcial, só indicativa; sem veredito da T8, que segue aberta.**

O `soak.sh` passou a gravar por amostra Anonymous, Rss e Pss/Private, mais `Swap` e `SwapPss` do `smaps_rollup` e `MemAvailable` e `SwapFree` do host (o `/proc/meminfo` não é isolado no contêiner), e a julgar Anonymous + Swap, com `--peak-max 25600`. CSV: `soak-parcial.csv` (49 amostras, esta pasta); a corrida interrompida está em `soak-interrompido.csv` (só as colunas antigas). Dados completos intactos; nada se perdeu.

Resumo impresso pelo script (indicativo): pico de Anonymous 15376 KiB (minuto 11,1); pico de Anonymous + Swap 15592 KiB (minuto 16,0), dentro de 25600 KiB; Anonymous + Swap das 3 primeiras amostras 14820 KiB, das 3 últimas 15560 KiB (+5,0%), inclinação +534 KiB/h. 38 sessões criadas, 3 a 7 no daemon (TTL de 5 min), 355 pedidos negados, 177 deixados ao timeout, 0 aprovados. Com 49 amostras e só 48 min, isto não substitui as 2 h.

### A queda da Anonymous coincidiu com o Swap

| Minuto | Rss | Anonymous | Swap | SwapPss | `SwapFree` do host |
| --- | --- | --- | --- | --- | --- |
| 13,05 | 62612 KiB | 15376 KiB | 0 | 0 | 7812792 KiB |
| 14,05 | 41428 KiB | 15376 KiB | 0 | 0 | 7779388 KiB |
| 15,02 | 26736 KiB | 6212 KiB | 9168 KiB | 9164 KiB | 7275680 KiB |
| 16,02 | 26664 KiB | 5844 KiB | 9748 KiB | 9536 KiB | 6353572 KiB |
| 48,00 | 20744 KiB | 5832 KiB | 9728 KiB | 9556 KiB | 4958220 KiB |

- **O swap explica a queda.** A Anonymous caiu de 15376 para 6212 KiB entre os minutos 14 e 15, e o Swap do processo subiu de 0 para 9168 KiB (9748 KiB no pico). Anonymous + Swap ficou em 15,4 a 15,6 MB o tempo todo: nenhuma liberação real (malloc trim ou cache do GTK) apareceu nesta corrida.
- O Rss caiu antes, no minuto 14 (62612 → 41428 KiB, com Anonymous ainda em 15376): páginas de arquivo (bibliotecas) devolvidas primeiro; as anônimas foram para o swap no minuto seguinte. O Rss continuou caindo até 20744 KiB.
- O swap veio do host, não do widget: o `SwapFree` do host caiu de 7,8 para 4,7 GB nos minutos 14 a 18 (cerca de 3 GB de swap-out no total), com o contêiner sem limite próprio. O `MemAvailable` do host ficou entre 4,9 e 9,4 GB, sem sinal claro de falta; a causa da pressão no host não foi investigada.
- A mesma queda apareceu na corrida interrompida (Anonymous 15476 → 6272 KiB, Rss 63140 → 33032 KiB), que não gravava Swap; esta corrida sustenta a hipótese que ficou lá.
- **Consequência para as leituras do uso real:** num widget ocioso por horas, Anonymous e Rss podem estar subestimados por páginas no swap. Ler `Swap` e `SwapPss` do `smaps_rollup` junto, e julgar Anonymous + Swap.

### Fechamento da T8 (decisão do Tech Lead)

O Tech Lead decidiu que os 48 min fecham a T8 junto com a corrida interrompida de 112 min, com a condição de a Anonymous do minuto 50 ao 112 estar plana. Inclinação (mínimos quadrados) da Anonymous em `soak-interrompido.csv`:

| Janela | Amostras | Inclinação | Mín–máx | Maior degrau para cima |
| --- | --- | --- | --- | --- |
| minuto 50 a 112 | 13 | **−7390 KiB/h** | 6272–15436 KiB | 4 KiB |
| minuto 65 a 112 (depois da queda) | 10 | **−21 KiB/h** | 6272–6324 KiB | 4 KiB |
| minuto 50 a 65 (a queda) | 3 | −17034 KiB/h | 12612–15436 KiB | 0 |

- **Sem crescimento.** Nenhum degrau para cima (o maior é 4 KiB) e, depois da queda, a inclinação é −21 KiB/h, praticamente zero. Atenção: a inclinação da janela inteira (50 a 112) **não** é próxima de zero, porque a janela contém a queda de 15,4 para 6,3 MB; o que o critério pedia, e o que vale, é a ausência de crescimento.
- **Na corrida de 48 min:** Anonymous + Swap com inclinação de +534 KiB/h (maior degrau para cima, 776 KiB) e pico de 15592 KiB; a Anonymous sozinha, do minuto 15 em diante, −138 KiB/h. As sessões foram trocadas a cada 5 ciclos nas duas corridas (38 criadas na de 48 min, 3 a 7 no daemon, podadas pelo TTL), sem crescimento ligado às rotações.
- **A queda é swap por pressão do host, não liberação real:** na corrida de 48 min o Swap do processo subiu de 0 para 9,2 MB no mesmo minuto em que a Anonymous caiu, e o `SwapFree` do host foi de 7,8 para 4,7 GB. A corrida de 112 min não gravava Swap; a atribuição dela vem da corrida de 48 min, com a mesma queda de mesmo tamanho.

**Veredito da T8 (critério do Tech Lead): estável.** Anonymous + Swap plano em 48 min, mais Anonymous plana em 112 min (depois da queda por swap), sem crescimento nas rotações de sessão. Não é um soak de 2 h seguido; o LEVE-12 só fecha com a 2ª leitura do uso real.

## T9: aprovar e negar no widget leve

### Daemon do dono atualizado (autorizado pelo dono: "Sim, atualizar e reiniciar")

**Por que.** O widget `b449053` não conectou ao daemon instalado: `GET /v1/stream` respondia 404. O binário em uso era de 17/nov, anterior ao endpoint (`sentinel 0.1.0`, sha256 `ed508d556e5c`).

**Antes.**

- Unit `~/.config/systemd/user/sentinel.service`: `ExecStart=/home/will-cavern/orca/projects/sentinel/target/release/sentinel daemon`.
- **Os hooks de `~/.claude/settings.json` não usam esse binário.** Os quatro (`UserPromptSubmit`, `Stop`, `PermissionRequest`, `Notification`) chamam `/home/will-cavern/orca/workspaces/sentinel/widget-interface/target/debug/sentinel`, um build de debug do worktree de outro agente (sha256 `fa47a42853ad` em 2026-12-07). Ele **não** foi atualizado nem tocado. Um `cargo clean` ou a remoção daquele worktree quebra os hooks.

**Troca (22:52).** Cópia do binário antigo em `sentinel.bak-20261207`, ao lado; o `sentinel` de `b449053` (sha256 `ba280fac0a97`) copiado para o caminho do `ExecStart` por troca atômica; `sentinel --version` roda no host; `systemctl --user restart sentinel`. Unit e `settings.json` sem mudança. O reinício zerou as sessões em memória do daemon.

**Depois.** Serviço `active`, PID 426187, `/proc/426187/exe` com sha256 `ba280fac0a97`; `GET /v1/health` 200, `GET /v1/sessions` 200 e `GET /v1/stream` 200 (`text/event-stream`, com o snapshot).

**Para voltar atrás:** `cp -p .../target/release/sentinel.bak-20261207 .../target/release/sentinel && systemctl --user restart sentinel`.

### Widget aberto

Unidade transitória `sentinel-widget-leve.service`, binário `~/.local/lib/sentinel-widget-leve/sentinel-widget` (cópia do passo 2, sha256 `5966c67b8b05`), conectado à porta 7777 desde 22:53, PID 426739, `sentinel-widget: renderer=GskCairoRenderer modo=leve`, janela 340x620. Roda com `XDG_STATE_HOME=~/.local/state/sentinel-widget-leve-uso` (cópia do `widget.json`), para o `widget.json` do dono ficar intacto.

### Aprovar e negar (LEVE-16)

O dono aprovou um pedido e negou outro no widget leve (PID 426739, `renderer=GskCairoRenderer modo=leve`), em 2026-12-07 às 23:01 (os `ts` do log estão em UTC). Linhas de `~/.local/state/sentinel/events.jsonl` do daemon do systemd:

```
{"ts":"2026-12-08T02:01:46.567553108Z","session_id":"010fa428-860c-4443-87f2-925a2543c120","event":"PermissionRequest","tool":"Bash","subject":"touch /tmp/sentinel-teste-1","decision":"allow","source":"widget","latency_ms":7124}
{"ts":"2026-12-08T02:01:54.003462015Z","session_id":"010fa428-860c-4443-87f2-925a2543c120","event":"PermissionRequest","tool":"Bash","subject":"touch /tmp/sentinel-teste-2","decision":"deny","source":"widget","latency_ms":1678}
```

Os pedidos vieram de uma sessão real do Claude Code, pelo hook de `settings.json` (o build de debug citado acima), que fala com o daemon novo.

## Leitura do uso real (no lugar de um soak no desktop)

O widget da T9 fica aberto como o widget do dia a dia do dono, ligado ao daemon do systemd.

| Leitura | Horário | PID | Anonymous (`smaps_rollup`) | Rss (`ps` e `smaps_rollup`) | Sessões em `/v1/sessions` | Idade do processo |
| --- | --- | --- | --- | --- | --- | --- |
| 1ª | 2026-12-07 23:02:04 | 426739 | 17512 KiB | 66644 KiB | 5 (0 pendentes) | 9 min |

Dentro da meta de AD-032 (Anonymous ≤ 25 MB, Rss ≤ 80 MB).

**A 2ª leitura deste ciclo não aconteceu.** A máquina foi desligada em 2026-12-08 às 00:13 (`last -x` e `journalctl --list-boots`) e só voltou às 21:57. O desligamento derrubou o widget (PID 426739, unidade transitória) e não houve leitura de fim de dia.

**Instalação do dono (achado do Tech Lead).** Não há `.desktop` do Sentinel em `~/.config/autostart` nem binário em `~/.local/bin`: a instalação do dono é de desenvolvimento e o widget estava aberto à mão, por isso não volta sozinho depois de um reinício. O instalador de produção corrige isso na fase 3 dele; nada foi corrigido aqui.

### Novo ciclo (decisão do Tech Lead)

Mesmo binário (`~/.local/lib/sentinel-widget-leve/sentinel-widget`, sha256 `5966c67b8b05`, de `b449053`), mesma unidade transitória e mesmo `XDG_STATE_HOME` separado, aberto em 2026-12-08 às 22:02:42 na sessão gráfica do dono, PID 20626, `renderer=GskCairoRenderer modo=leve`, ligado ao daemon do systemd (PID 5890, sha256 `ba280fac0a97`). `settings.json`, `widget.json` do dono e o serviço não foram mudados. Como o anterior, não volta sozinho se a máquina reiniciar.

| Leitura | Horário | PID | Anonymous (`smaps_rollup`) | Rss (`ps` e `smaps_rollup`) | Swap (`smaps_rollup`) | Sessões em `/v1/sessions` | Idade do processo |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1ª | 2026-12-08 22:07:47 | 20626 | 16264 KiB | 67108 KiB | 0 KiB | 6 (0 pendentes) | 5 min |

A 2ª leitura (≥ 8 h de uso, por lembrete do coordenador) fecha o LEVE-12.

## LEVE-12: investigação do crescimento (sem correção)

Os CSVs e as saídas citados nesta seção estão em `dev/perf/leve12/`.

Decisão do Tech Lead: medir e dizer onde a memória cresce antes de qualquer correção. Nada foi mudado no widget nem no daemon; só `dev/perf/` ganhou ferramentas (`growth.sh`, `growth_driver.py`, `growth-report.sh`, `Dockerfile.heaptrack`, `heaptrack-print.sh`, `heaptrack-growth.py`, modo `--growth` e imagem `noble-ht` no `container.sh`).

### Evidência no uso real: crescimento sem platô

Widget instalado, modo leve (PID 6371, `GskCairoRenderer`), leituras em `uso-real-leitura-3h.csv`. Anonymous + Swap:

| Leitura | Anonymous | Swap | Anonymous + Swap | Sessões |
| --- | --- | --- | --- | --- |
| 2026-12-10 21:58 | 15536 KiB | 0 | 15536 KiB | 4 |
| 22:10 | 16764 KiB | 0 | 16764 KiB | 5 |
| 23:10 | 17552 KiB | 0 | 17552 KiB | 2 |
| 12-11 00:12 | 18484 KiB | 0 | 18484 KiB | 4 |
| 00:32 | 17300 KiB | 1108 KiB | 18408 KiB | 5 |
| 01:02 | 15888 KiB | 5260 KiB | 21148 KiB | 5 |

- Anonymous + Swap subiu de 15536 para 21148 KiB (**+36%**) sem platô; a "queda" da Anonymous depois das 00:12 é swap (0 → 5260 KiB), como nas corridas de contêiner da T8. O número de sessões não explica (subiu com 2 sessões).
- Inclinação: o CSV cobre 3 h 04 min entre a primeira e a última leitura (+5612 KiB, cerca de 1,8 MB/h); o coordenador citou ~3 h 54 e ~1,4 MB/h (a idade do processo, provavelmente). Dos dois jeitos, ~1,4 a 1,8 MB/h; nas últimas 2 h, ~1,9 MB/h.
- O daemon não tem contador de eventos, então não se sabe quantos eventos houve.

### Corridas de 2 h no contêiner (noble, GTK 4.14.5, `GSK_RENDERER=cairo`, modo leve, Xvfb)

Mesma build de release (de `origin/main`, `6e68854`), 4 sessões de nome longo (75 a 77 caracteres), `session_ttl_mins` 1440, 2 CPUs por contêiner, as corridas em paralelo (um daemon e um widget por contêiner, sem tela do dono), amostra a cada 5 min. Iniciadas em 2026-12-11 às 21:42.

- **(a) controle ocioso** (`growth-idle-120.csv`): as 4 sessões criadas (UserPromptSubmit e Stop) e depois nenhum evento. `growth.sh --mode idle`.
- **(b) uso real** (`growth-real-120.csv`): a cada 30 s uma sessão (em rodízio) faz um ciclo: UserPromptSubmit, `PermissionRequest` pelo `sentinel hook` de verdade (decidido por `POST /v1/requests/<id>/decision` depois de 1 a 4 s, 2 aprovados para 1 negado), `Notification` `permission_prompt`, `Stop` com `last_assistant_message` de 0,3 a 1 KB e, a cada 10 ciclos, `idle_prompt`. A cada 3 min, recolher o widget, e expandir 20 s depois, com cliques reais (xdotool, XTest) na janela do Xvfb, conferidos pela mudança de tamanho. `growth.sh --mode real`. Total: 992 eventos, 240 pedidos (150 aprovados, 80 negados, 10 sem resposta do hook no tempo), 78 trocas de recolher/expandir, 0 cliques perdidos.
- **(c) (b) sob heaptrack 1.5.0** (`growth-real-ht-120.csv`): a mesma carga, `--wrap "heaptrack -o ..."`. Os números absolutos são de 30 MB maiores (o heaptrack mapeia memória no processo); só a inclinação serve.

| Corrida | Anon+Swap início | fim | Inclinação, corrida inteira | **Inclinação, última 1 h** | Rss, última 1 h |
| --- | --- | --- | --- | --- | --- |
| (a) ocioso | 13076 KiB | 13184 KiB (+0,8%) | +0,03 MB/h | **+0,12 MB/h** | −10,6 MB/h (swap) |
| (b) uso real | 14020 KiB | 15272 KiB (+8,9%) | +0,25 MB/h | **+0,02 MB/h** | −10,6 MB/h (swap) |
| (c) uso real, heaptrack | 43636 KiB | 46860 KiB (+7,4%) | +0,52 MB/h | **+0,01 MB/h** | −24,0 MB/h (swap) |

- **O crescimento no contêiner é por evento, e satura** (com texto repetido; a rodada 2, abaixo, mostra que com texto variado não satura em 2 h). O controle ocioso ficou plano (+108 KiB em 2 h). A corrida (b) subiu 1,2 MB nos primeiros 40 min (14020 → 15244 KiB, +0,8 MB só nos primeiros 5) e depois ficou plana (15244 → 15272 KiB nos 80 min seguintes). Não há crescimento sem fim: o que a carga de eventos faz é encher caches.
- **Não reproduziu o uso real.** O dono tem ~1,4 a 1,9 MB/h sem platô em 3 h; no contêiner, a última hora de (b) tem +0,02 MB/h. Anonymous e Rss caem nas três corridas por swap (o host levou páginas ao swap em torno do minuto 60 e do 100), então julgar Anonymous + Swap.
- Diferenças da carga real que o contêiner não tem, hipóteses para a próxima rodada: texto muito mais variado (o `LOREM` repete e enche o cache de glifos uma vez só; texto real com muitos caracteres, emoji e idiomas continua enchendo), notificações em um serviço D-Bus real (no contêiner o barramento é privado e sem serviço), vários monitores/escala, tema e ícones da sessão do dono.

### Heaptrack: onde cresce o que não é liberado

Imagem `noble-ht` (noble mais heaptrack). Os símbolos do GTK, libadwaita, pango, cairo e glib vêm só pelos nomes exportados (as bibliotecas do Ubuntu não trazem símbolos internos); as pilhas foram comparadas por função, pois os endereços mudam a cada execução (ASLR). Dois recortes, por `heaptrack-growth.py` (saídas completas em `heaptrack-real15-vs-idle15.txt` e `heaptrack-real120-vs-real15.txt`):

- Heap rastreado pelo heaptrack: pico de 6,7 MB, **5,35 MB vivos no fim das 2 h** (5,13 MB aos 15 min). Ou seja, de 15 para 120 min a memória vazada do heap cresceu **+224 KB**, bate com a Anonymous de (b) no mesmo trecho (+232 KB). O restante da Anonymous (15 MB) não é `malloc`: dados das bibliotecas, pilhas, `mmap` direto.

**Os 5 maiores pontos que crescem e não são liberados** (carga real em 15 min contra ocioso em 15 min; o mesmo ponto 1 aparece em 120 min contra 15 min com +223 KB):

| # | Crescimento | Ponto de alocação (da folha para quem chama) | De quem é |
| --- | --- | --- | --- |
| 1 | +218 KB (também +223 KB de 15 a 120 min) | `rsvg_handle_get_pixbuf` ← `gdk_pixbuf_loader_close` ← `gdk_pixbuf_new_from_stream_at_scale` ← `__clone` (thread do carregamento de ícone SVG; 42 quadros internos do librsvg sem nome) | librsvg e gdk-pixbuf (ícones SVG do tema) |
| 2 | +75 KB | `cairo_show_glyphs` ← `pango_renderer_draw_glyphs` ← `pango_cairo_show_glyph_string` ← `gsk_render_node_draw` (cache de glifos do cairo renderer) | cairo, pango e GSK |
| 3 | +28 KB | `pixman_glyph_cache_insert` ← `cairo_show_glyphs` ← `pango_renderer_draw_glyphs` ← `gsk_render_node_draw` | pixman e cairo |
| 4 | +18 KB | `hb_ot_metrics_get_position` ← `pango_fc_font_create_base_metrics_for_context` ← `pango_layout_get_size` ← `gtk_layout_manager_measure` | harfbuzz, pango e GTK |
| 5 | +11 KB | `FT_Load_Glyph` ← `cairo_show_glyphs` ← `pango_renderer_draw_glyphs` ← `gsk_render_node_draw` | freetype e cairo |

- **Nenhum é do Sentinel.** O único quadro do Sentinel entre os que crescem é `sentinel_widget::ui::paint` → `glib::source::timeout_add_local` (192 B em 2 h): nada.
- Os pontos 2 a 5 são caches de glifos e métricas de fonte, que crescem com o texto novo que o widget desenha; o ponto 1 é carga de ícone SVG que não devolve o que o librsvg guarda. São caches de biblioteca, limitados por quantos glifos e ícones existem, o que combina com a saturação de (b) depois de 40 min.
- Limite desta medida: o heaptrack só vê `malloc`; e o texto da carga é repetido, então o cache de glifos enche cedo. Não explica os 1,4 a 1,9 MB/h do dono.

### Rodada 2: texto variado, notificações por D-Bus e smaps por mapeamento

Decisão do Tech Lead: repetir a corrida (b) com texto variado e notificações reais, e dizer qual grupo de mapeamento cresce. Feita em 2026-12-12 (12:11 a 14:11; sob heaptrack, 14:12 a 16:15) com a build de `origin/main` `757191d` (v0.1.1, a que o dono usa; widget sha256 `3bf9b116f11e`), no mesmo contêiner noble, sem a tela do dono. Uma primeira tentativa, na noite de 11 para 12, foi interrompida aos ~18 min (o PC ia ser desligado); os dados foram descartados.

O que mudou na carga (`growth.sh --mode real --text varied --notifier --pause-every 2400 --pause-secs 240 --smaps`):

- **Texto:** a cada ciclo, nome de sessão novo (60 a 90 caracteres, o `cwd` muda), e comando, caminho, prompt, corpo da notificação e `last_assistant_message` novos, com palavras aleatórias em latino com acentos, cirílico, grego, árabe, hebraico, CJK, tailandês, devanágari e emoji. As 4 sessões continuam as mesmas (o id é fixo).
- **Notificações:** `dunst` como `org.freedesktop.Notifications` no barramento privado; o daemon usa o caminho de D-Bus de verdade (histórico do dunst cheio, 20, no fim).
- **Sem widget respondendo:** 2 vezes (aos ~40 e ~80 min; uma 3ª começou junto da última amostra e não entra em nenhuma medida), o widget recebe SIGSTOP por 4 min e depois SIGCONT (não é derrubado). Sem o `seen` em 3 s, o daemon mostra os pedidos de permissão como notificação. O stream continua aberto, então não é o mesmo que o widget fechado.
- **Smaps:** `smaps-groups.py` a cada 5 min. 993 eventos, 240 pedidos (160 aprovados, 80 negados), ~76 trocas de recolher/expandir.

| Corrida | Anon+Swap início | 15 min | 60 min | 120 min | **Inclinação, última 1 h** |
| --- | --- | --- | --- | --- | --- |
| ocioso (`leve12-r2-idle-120.csv`) | 13980 KiB | 13900 KiB | — | 14728 KiB | +0,17 MB/h |
| uso real, texto variado (`leve12-r2-real-120.csv`) | 13980 KiB | 26100 KiB | 30332 KiB | 34400 KiB | **+4,16 MB/h** |
| a mesma sob heaptrack (`leve12-r2-real-ht-120.csv`) | 43180 KiB | 58352 KiB | 64028 KiB | 68228 KiB | **+4,09 MB/h** |

- **Cresce sem platô em 2 h.** De 13980 para 34400 KiB (+146%), em degraus de ~1 MB; acima do limite de 0,2 MB/h do Tech Lead. O ocioso ficou quase plano (os +0,17 MB/h são um segmento de memória compartilhada do X, `/SYSV00000000`).
- **O grupo que cresce é o heap do malloc, o principal (`[heap]`):** +4,06 MB/h na última hora (5256 → 24292 KiB em 2 h). As arenas, o anônimo sem nome, os mmaps de arquivo e as pilhas ficam planos (`leve12-r2-smaps-resumo.txt`).

**De quem é o heap: do cache de glifos.** Heaptrack, memória viva no fim das 2 h contra a base de 15 min (`leve12-r2-heaptrack-real120-vs-real15.txt`): 21,7 MB contra 13,7 MB vivos, **+7,97 MB**, o mesmo tamanho do crescimento do heap no smaps (+8,1 MB de 15 a 120 min na corrida sem heaptrack).

| # | Crescimento (15 → 120 min) | Ponto de alocação (da folha para quem chama) | De quem é |
| --- | --- | --- | --- |
| 1 | +3,91 MB | `cairo_show_glyphs` ← `pango_renderer_draw_glyphs` ← `pango_cairo_show_glyph_string` ← `gsk_render_node_draw` | cache de glifos (cairo, desenho) |
| 2 | +1,82 MB | `cairo_scaled_font_glyph_extents` ← `pango_glyph_string_extents_range` ← `pango_layout_get_size` ← `gtk_layout_manager_measure` | cache de glifos (cairo, medidas) |
| 3 | +1,14 MB | `pixman_glyph_cache_insert` ← `cairo_show_glyphs` ← `pango_renderer_draw_glyphs` ← `gsk_render_node_draw` | cache de glifos (pixman) |
| 4 | +0,22 MB | `rsvg_handle_get_pixbuf` ← `gdk_pixbuf_loader_close` ← `gdk_pixbuf_new_from_stream_at_scale` ← `__clone` | ícone SVG (librsvg, gdk-pixbuf) |
| 5 | +0,21 MB | `g_hash_table_insert` ← `pango_layout_get_size` ← `gtk_layout_manager_measure` | pango (medidas de layout) |

- Os pontos 1 a 3, mais `FT_Load_Glyph` (+0,13 MB) e um segundo caminho de `cairo_scaled_font_glyph_extents` (+0,10 MB), somam ~7,1 MB de 7,97 (~89%): **glifos**. O pixbuf/SVG é pouco (+0,22 MB, o mesmo valor da rodada 1) e nenhum ponto é código do Sentinel. Os quadros internos do cairo, do pango e do GTK aparecem sem nome.
- **Pelo critério do Tech Lead** (malloc vindo de cache de glifos ou de pixbuf), a correção é limitar o cache ou carregar o ícone uma vez só; aqui o que pesa é o cache de glifos. Nada foi corrigido.
- **Limites:** o texto da carga é muito mais variado que o real (CJK aleatório traz glifos novos o tempo todo), então os 4 MB/h não são uma previsão do uso do dono (~1,4 a 1,8 MB/h). Não foi medido se o cairo e o pixman têm um teto desses caches, nem em quanto tempo ele seria atingido. A leitura por mapeamento do uso real (comando em `dev/perf/README-smaps.md`) é o que confirma se o que cresce no dono é o `[heap]`.

**O LEVE-12 e a AD-032 seguem abertos.**

### Rodada 3: saturação e corpus fechado

Pedido do Tech Lead antes de qualquer mudança de código. Duas corridas de 2 h em paralelo em 2026-12-12 (16:42 a 18:43), mesma build (v0.1.1, widget sha256 `3bf9b116f11e`), contêiner noble, `dunst` por D-Bus, pausas do widget e recolher/expandir como na rodada 2, sem a tela do dono. CSVs e resumos de smaps em `dev/perf/leve12/` (`r3-*`). No PC rodava também a leitura de uso real do dono.

- **(A) saturação** (`--text varied --round 6 --speed 5`): texto variado com os mesmos alfabetos e tamanhos da rodada 2, com os eventos 5x mais rápidos. A sequência de textos não é a mesma: nesta rodada o `growth_driver.py` passou a sortear o corpo da notificação antes do comando, então a rodada 2 não se repete letra por letra com o script atual. 4929 eventos, 1200 pedidos (800 aprovados, 400 negados).
- **(B) corpus fechado** (`--text corpus --round 30`): os mesmos alfabetos, 300 textos fixos (60 nomes de sessão, 30 comandos, 30 caminhos, 60 prompts, 60 corpos de notificação, 60 mensagens de Stop) em ciclo de 60 rodadas. 993 eventos, 240 pedidos. **O primeiro ciclo termina no minuto 30,0** (anotado pelo driver); a corrida tem 4 ciclos.

| Corrida | Anon+Swap início | 15 min | 30 min | 60 min | 120 min | Inclinação, última 1 h | última 30 min |
| --- | --- | --- | --- | --- | --- | --- | --- |
| (A) | 14300 KiB | 34384 KiB | 36396 KiB | 37948 KiB | 38144 KiB | +0,21 MB/h | 0,00 MB/h |
| (B) | 14308 KiB | 24092 KiB | 26796 KiB | 26960 KiB | 26976 KiB | +0,01 MB/h | −0,13 MB/h |

- **(A) chega a um platô: ~38144 KiB (37,3 MB).** 37948 KiB a partir do minuto 50 (~2060 eventos), um último degrau para 38144 no minuto ~80 a 90 e plano até o fim. A inclinação da última hora (+0,21 MB/h, um fio acima de 0,2) é esse degrau; nos últimos 30 min é zero.
- **(B) fica plano depois do primeiro ciclo.** Do minuto 30 ao 35 ainda sobe 212 KiB (26796 → 27008, começo do segundo ciclo); do 35 ao 120 oscila entre 26960 e 27056 KiB e termina em 26976.
- **O mapeamento que cresce é o `[heap]`** (A: 5508 → 27604 KiB; B: 5504 → 16528 KiB). Na última hora, A tem +0,20 MB/h no `[heap]` e B, zero; arenas, anônimo sem nome, arquivos e pilhas ficam planos.

**Contra o critério do Tech Lead:**

- Há platô em (A) e (B) é plano depois do primeiro ciclo: não há sinal de que o Sentinel crie fontes ou layouts novos sem fim por evento. O comportamento é o de um cache com teto. (Não foi rodado heaptrack nesta rodada; de quem é o heap vem da rodada 2.)
- **Mas o platô de (A) não cabe na meta do AD-032.** Anonymous ≤ 25 MB (25600 KiB) e o platô é de 38144 KiB; (B), com um corpus pequeno, também fica um pouco acima (26976 KiB). O Rss de pico foi de 111112 KiB em (A) e 95820 KiB em (B), acima dos 80 MB; o que o Rss soma a mais são em boa parte páginas de arquivo (+19 MB em (A), provavelmente as fontes de CJK e emoji), que o `smaps` mostra fora do heap.
- Ressalvas da comparação: a meta é medida no desktop, com até 3 sessões; aqui são 4 sessões, em contêiner, e um texto muito mais variado que o real (com texto repetido, na rodada 1, o platô foi de ~15 MB).

Por isso o LEVE-12 não fecha por esta rodada, e o AD-032 não foi mudado: a decisão é do Tech Lead. Nada foi corrigido no widget.

## LEVE-12 fechado: noite de uso real (2026-12-12)

Decisão do Tech Lead (2026-12-13), registrada no AD-032. Widget instalado, PID 6111, aberto em 12/12 às 12:08; leitura com `smaps-groups.py` a cada 30 min. CSV em `dev/perf/leve12/uso-real-smaps-groups.csv` (os caminhos do diretório pessoal foram trocados por `~`).

| Leitura | Anonymous | Swap | Rss | Sessões |
| --- | --- | --- | --- | --- |
| 16:46 | 14924 KiB | 1496 KiB | 45876 KiB | 5 |
| 17:16 | 14924 KiB | 1496 KiB | 45876 KiB | 5 |
| 19:01 | 14940 KiB | 1496 KiB | 45792 KiB | 4 |
| 19:31 | 14940 KiB | 1496 KiB | 45792 KiB | 5 |
| 20:01 | 14940 KiB | 1496 KiB | 45792 KiB | 2 |
| 20:31 | 14940 KiB | 1496 KiB | 45792 KiB | 0 |

- **Inclinação: +0,00 MB/h** (Anonymous + Swap de 16420 para 16436 KiB). Dentro da meta: Anonymous ≤ 25 MB e Rss ≤ 80 MB.
- Ressalvas: só 6 leituras em 3h45 (16:46 a 20:31), com lacuna de 17:16 a 19:01 porque a coleta caiu; o PC parou depois das 20:55; uso leve (39 eventos no log do daemon entre 16:46 e 20:55). Entre 16:46 e 18:43 o mesmo PC rodava as corridas de contêiner da rodada 3.

### O que o fechamento não mostra

O LEVE-12 foi aberto por um crescimento de ~1,4 a 1,9 MB/h sem platô no uso real (PID 6371, 10 a 11/12). A noite nova, com 39 eventos, mostra que o widget quase parado não cresce; não mostra que o crescimento sob uso sumiu. Fechar é aceitar esse risco, coberto pela regra de reabertura.

### Regras daqui em diante

- **Meta de uso real:** Anonymous ≤ 25 MB e Rss ≤ 80 MB.
- **Contêiner sintético** (teste de regressão, não meta de uso): com texto variado, platô com inclinação abaixo de 0,2 MB/h na última hora de uma corrida de 3 h e Anonymous ≤ 40 MB, as duas medidas em Anonymous + Swap.
- **Reabrir o LEVE-12** se o uso real passar de 25 MB em Anonymous + Swap (confirmado pelo Tech Lead em 13/12; a Anonymous sozinha cai quando há swap).

Até 13/12 o critério valia para uma corrida de 2 h; nela a (A) da rodada 3 ficou em +0,21 MB/h, um fio acima de 0,2 (um degrau aos ~80 min). O Tech Lead passou a corrida para 3 h, sem mudar o limite. Na velocidade normal (rodada 2) a memória ainda subia a +4,16 MB/h em 2 h, então o teste precisa da carga acelerada (`--round 6 --speed 5`) ou de mais tempo.

### Linha de base do critério: (A) por 3 h (2026-12-13)

Mesmo comando da (A), com `--minutes 180`; binário do build de `757191d` (v0.1.1), `GskCairoRenderer modo=leve`, contêiner sem GPU. 7389 eventos, 1800 pedidos, 4 pausas, 0 erros de hook, 2 cliques perdidos. Dados em `dev/perf/leve12/r4-a-3h.csv` e `r4-a-3h-smaps-resumo.txt`.

| Minuto | Anonymous | Swap | Anonymous + Swap |
| --- | --- | --- | --- |
| 0 | 14308 KiB | 0 KiB | 14308 KiB |
| 30 | 30152 KiB | 5940 KiB | 36092 KiB |
| 60 | 31288 KiB | 5872 KiB | 37160 KiB |
| 120 | 29148 KiB | 9360 KiB | 38508 KiB |
| 150 | 28764 KiB | 9072 KiB | 37836 KiB |
| 180 | 29416 KiB | 9000 KiB | 38416 KiB |

- **Passa:** +0,04 MB/h em Anonymous + Swap na última hora (minutos 120 a 180) e no máximo 38852 KiB (37,9 MB) em toda a corrida.
- **A Anonymous sozinha marca +0,28 MB/h na última hora**, acima de 0,2. O host levou até 11404 KiB do widget ao swap, e a Anonymous muda quando páginas vão e voltam; por isso o critério é julgado na soma, como nas rodadas anteriores.
- **Não é uma curva lisa.** A última hora oscila entre 37800 e 38852 KiB e termina 576 KiB acima da leitura anterior. Cortada no minuto 120, esta mesma corrida daria +2,03 MB/h (minutos 60 a 120), e não passaria: o platô chegou mais tarde que na (A) de 2 h.
- O `[heap]` segue sendo o grupo que cresce (5504 → 27904 KiB), com +0,06 MB/h na última hora.
- É uma corrida só; não mede a variação entre corridas.
