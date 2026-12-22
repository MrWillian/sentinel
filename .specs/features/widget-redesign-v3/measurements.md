# Medições T16: memória e CPU do widget v3 construído

**Spec**: `.specs/features/widget-redesign-v3/spec.md` (P4: Memória do widget construído)
**Base**: `ee3600e` (cabeça da branch, com a correção dos marcadores de conflito de `widget/src/capture.rs`, commit à parte)
**Comparação**: `main` em `7818fba`, medida de novo nesta rodada
**Resultado**: memória e CPU dentro da meta da AD-032. Decisão: seguir.

## Como foi medido

- Release, imagem `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), display virtual (Xvfb) do contêiner, `GSK_RENDERER=cairo`, modo leve. Nada tocou a tela do dono.
- Memória: `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --size 340x620 --sessions 3 --finished 1`. O daemon do sandbox segurou 4 sessões e 1 pedido pendente na hora da leitura (3 sessões do `--sessions`, com o pedido de permissão, e 1 sessão em `Terminou`). A janela mapeou em 355 × 620 pixels do X (a margem da sombra).
- CPU: `dev/perf/cpu.sh --idle 60 --animation 20`, 5 rodadas por binário, `main` e v3, no mesmo contêiner (`--cpus 2`), com o widget sem sessão. 1 tick = 10 ms. O `container.sh` não embrulha o `cpu.sh`; o contêiner foi montado à mão com os mesmos parâmetros dele.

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

Recolher e expandir (20 s), `main`: 0,44–0,59 %, 12 trocas de tamanho. No v3 o `cpu.sh` não conseguiu recolher: os 12 cliques em `271,33` (botão de recolher do cabeçalho antigo) não tiveram efeito, porque o cabeçalho v3 mudou de lugar. Os 0,15–0,30 % do v3 nessa linha são só o widget parado, não uma animação, e não entram na comparação. A meta do AC é o CPU ocioso; o custo do pulso foi medido no spike.

## Decisão

Passa nas três metas (Anonymous + Swap, RSS, CPU ocioso). Decisão: seguir.


---

# Medição da 0.4.1: memória depois do gradiente e dos espaçamentos (#77, #78)

**Base**: `447c5a0` (main, v0.4.0) com as mudanças desta branch. **Resultado**: dentro da AD-032. Decisão: seguir.

- Como: release, `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), Xvfb do contêiner (nada tocou a sessão do dono), `GSK_RENDERER=cairo`, modo leve. Comando: `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --size 340x620 --sessions 3 --finished 1` (o mesmo da T16). O daemon do sandbox segurou 4 sessões e 1 pedido pendente na leitura.

| Métrica | Mediana (KiB) | Mín–máx (KiB) | Limite | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous (+ Swap 0) | 15 708 = 15,3 MiB | 15 164–15 792 | ≤ 25 MB | passa, folga de ~9,7 MB |
| RSS | 64 732 = 63,2 MiB | 63 948–65 108 | ≤ 80 MB | passa, folga de ~16,8 MB |

Pss 54 364, Private 49 020, Shared 15 816. Contra a T16 (Anonymous 15 336, RSS 64 360): +0,4 MiB de Anonymous e +0,4 MiB de RSS, dentro do ruído entre rodadas (as faixas se sobrepõem). O contêiner não tem swap. CPU não foi remedido: o gradiente é estático e o pulso não mudou.

**Tamanho de medição (0.4.1).** O expandido de referência passou a ser 340 × 595 (#78), mas a medição continua em `--size 340x620`: 620 é o tamanho inicial da janela (`geometry::INITIAL`, AD-042/AD-044, a meta vale no tamanho inicial), e o conteúdo de ≈ 595 px cabe nela. Os números acima são, portanto, comparáveis com a T16. Os limites (Anonymous + Swap ≤ 25 MB, RSS ≤ 80 MB) seguem os mesmos.
