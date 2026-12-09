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

Pico de Anonymous: 15476 KiB. A queda a partir do minuto 45 (Rss) e do 55 (Anonymous) não foi investigada. Hipótese: páginas levadas para a swap, que saem de Anonymous e Rss; o CSV não grava `Swap`, então não dá para conferir.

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
