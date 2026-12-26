# Memória do widget com o símbolo e a segunda linha

**Spec**: `.specs/features/origem-sessao/spec.md` (P2: Memória dentro da AD-032, ORINF-01)
**Base**: `e770140` (fechamento da origem-sessao; binário final com o contraste da faixa âmbar e o cancelamento da consulta)
**Resultado**: passa. Anonymous + Swap 15 996 KiB (limite 25 MB) e RSS 64 580 KiB (limite 80 MB). Decisão: seguir.

## Como foi medido

- Release, `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), Xvfb do contêiner (nada tocou a tela do dono), `GSK_RENDERER=cairo`, modo leve.
- `PERF_IMAGE=noble dev/perf/container.sh --build` em `e770140` e depois `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --sessions 10`.
- Binário medido: `target/noble/release/sentinel-widget`, sha256 `e25b20c621de2bddd8bbd19a47cf1ae37baa597356ae56c4244982754e8ff83b`; `sentinel` do mesmo build: `a35cb3ad7375753f9c32bb6b5fa55647a9ec947a3e5cb87df4b8024c4b64cc4d`.
- O daemon do sandbox segurou 10 sessões na leitura das cinco rodadas: 4 `claude`, 4 `opencode`, 2 `cursor`; 3 `Rodando`, 2 `Esperando você`, 3 `Terminou`, 2 `Pede permissão`; 4 com `workspace`.
- Os eventos do opencode e do Cursor saem das fixtures dos payloads reais (`tests/fixtures/agents/`). As sessões Claude levam origem Orca (`ORCA_WORKTREE_ID`) e um CLI falso do Orca responde o `displayName`, então a segunda linha desenha `workspace origem-medida-N` nas quatro; opencode e Cursor ficam sem origem e mostram `projeto medida-N`.
- O harness registrou Swap em todas as rodadas (0 nas cinco). A janela mapeou em 344×620 pixels do X (a margem da sombra).

## Cinco rodadas (KiB: mediana, mín–máx)

| Métrica | Mediana | Mín–máx | Limite | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous + Swap | 15 996 = 15,6 MiB | 15 976–16 068 | ≤ 25 MB | passa |
| RSS | 64 580 = 63,1 MiB | 64 376–64 896 | ≤ 80 MB | passa |

| Rodada | RSS | Pss | Private | Shared | Anonymous | Swap | Anonymous + Swap |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 64 808 | 52 835 | 45 584 | 19 224 | 16 068 | 0 | 16 068 |
| 2 | 64 484 | 52 554 | 45 356 | 19 128 | 16 040 | 0 | 16 040 |
| 3 | 64 580 | 52 832 | 45 652 | 18 928 | 15 996 | 0 | 15 996 |
| 4 | 64 376 | 52 502 | 45 304 | 19 072 | 15 976 | 0 | 15 976 |
| 5 | 64 896 | 50 643 | 41 592 | 23 304 | 15 992 | 0 | 15 992 |

A rodada 5 teve mais Shared e menos Private/Pss sem Swap, como já tinha acontecido em medições anteriores; Anonymous + Swap ficou dentro do limite e da faixa das outras rodadas (15 976–16 068 KiB). A mediana é a da rodada 3 para RSS e Anonymous + Swap, a da rodada 2 para Pss, Private e Shared.
