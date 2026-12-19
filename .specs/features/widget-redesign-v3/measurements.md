# Medições T16: memória e CPU do widget v3 construído

**Spec**: `.specs/features/widget-redesign-v3/spec.md` (P4: Memória do widget construído)
**Commit medido**: `5c46e63`, a correção dos marcadores de conflito de `widget/src/capture.rs`, sobre `ee3600e` (a `main`, que não compila). O binário medido é o de `5c46e63`; só esse commit muda código em relação a `ee3600e`
**Comparação**: `main` em `7818fba`, medida de novo nesta rodada
**Resultado**: memória e CPU dentro da meta da AD-032. Decisão: seguir.

## Como foi medido

- Release, imagem `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), display virtual (Xvfb) do contêiner, `GSK_RENDERER=cairo`, modo leve. Nada tocou a tela do dono.
- Memória: `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --size 340x620 --sessions 3 --finished 1`. O daemon do sandbox segurou 4 sessões e 1 pedido pendente na hora da leitura (3 sessões do `--sessions`, com o pedido de permissão, e 1 sessão em `Terminou`). A janela mapeou em 355 × 620 pixels do X (a margem da sombra).
- CPU: `dev/perf/cpu.sh --idle 60 --animation 20`, 5 rodadas por binário, `main` e v3, no mesmo contêiner (`--cpus 2`), com o widget sem sessão. 1 tick = 10 ms. O `container.sh` chama o `measure.sh` (memória, linhas 109 e 112) e não chama o `cpu.sh`; o contêiner foi montado à mão com os mesmos parâmetros dele.

## 1. Memória (meta: Anonymous + Swap ≤ 25 MB, RSS ≤ 80 MB)

5 rodadas, em KiB: mediana (mín–máx).

| Métrica | Mediana | Mín–máx | Meta | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous (+ Swap 0) | 15 336 = 15,0 MiB | 15 176–16 104 (14,8–15,7 MiB) | ≤ 25 MB | passa, folga de ~10 MB |
| RSS | 64 360 = 62,9 MiB | 62 644–64 416 (61,2–62,9 MiB) | ≤ 80 MB | passa, folga de ~15 MB |

Pss 52 095 (50 569–52 207), Private 45 480 (43 988–45 632), Shared 18 804 (18 656–19 056). O contêiner não tem swap, então Swap é 0 e Anonymous + Swap = Anonymous.

Referência do spike (`main`, 3 sessões, 5 rodadas): RSS 63 536 e Anonymous 14 372 KiB. O v3 construído custa cerca de +0,8 MiB de RSS e +0,9 MiB de Anonymous sobre isso, abaixo do protótipo do spike (64,6 MiB e 15,1 MiB).

## 2. CPU ocioso (display virtual)

5 rodadas, em % de um núcleo, 60 s.

| Binário | Rodadas | Mediana | Mín–máx |
| --- | --- | --- | --- |
| `main` | 0,15 / 0,23 / 0,25 / 0,12 / 0,13 | 0,15 | 0,12–0,25 |
| v3 | 0,08 / 0,08 / 0,07 / 0,05 / 0,22 | 0,08 | 0,05–0,22 |

O ocioso do v3 (0,05–0,22 %) fica dentro da faixa mín–máx da `main` (0,12–0,25 %), e a mediana é menor. A rodada 5 do v3 (0,22 %, 13 ticks) é a única acima da mediana da `main`, e ainda cabe na faixa dela. Esta é a remedição com mais rodadas (5, contra 3 do spike) que fecha o ponto de ruído que o spike deixou aberto: nenhum valor do v3 passa do máximo da `main`.

Recolher e expandir (20 s), `main`: 0,44–0,59 %, 12 trocas de tamanho. **O `cpu.sh` não recolhe o widget v3**: o clique em `271,33` (padrão de `--collapse-at`, botão de recolher do cabeçalho antigo) erra o cabeçalho v3, cujos botões mudaram de lugar; os 12 cliques não tiveram efeito (12 "cliques sem efeito", 0 trocas de tamanho). Ajustar `--collapse-at` ou o padrão do script fica para outra tarefa. Os 0,15–0,30 % do v3 nessa linha são só o widget parado, não uma animação, e não entram na comparação. A meta do AC é o CPU ocioso; o custo do pulso foi medido no spike.

## Decisão

Passa nas três metas (Anonymous + Swap, RSS, CPU ocioso). Decisão: seguir.
