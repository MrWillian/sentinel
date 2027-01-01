# Memória do widget com o símbolo e a segunda linha

**Spec**: `.specs/features/origem-sessao/spec.md` (P2: Memória dentro da AD-032, ORINF-01)
**Base**: `e054ca1` (fechamento da origem-sessao depois do merge de `origin/main` `95e8da7`; binário final com o contraste da faixa âmbar e o cancelamento da consulta)
**Resultado**: passa. Anonymous + Swap 16 224 KiB (limite 25 MB) e RSS 65 268 KiB (limite 80 MB). Decisão: seguir.

## Como foi medido

- Release, `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), Xvfb do contêiner (nada tocou a tela do dono), `GSK_RENDERER=cairo`, modo leve.
- `PERF_IMAGE=noble dev/perf/container.sh --build` no código de `a0039f3`/`e054ca1` e depois `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --sessions 10`.
- Binário medido: `target/noble/release/sentinel-widget`, sha256 `d06fdabdcf9a7b0ab6703bb9d221f2b936be89f4d30e4c60761116cf634d160a`; `sentinel` do mesmo build: `ef6e116ce03c55f7b6358f8388222dc05dcd5fbf8c96f44619e2ffba366ec252`.
- O daemon do sandbox segurou 10 sessões na leitura das cinco rodadas: 4 `claude`, 4 `opencode`, 2 `cursor`; 3 `Rodando`, 2 `Esperando você`, 3 `Terminou`, 2 `Pede permissão`; 4 com `workspace`.
- Os eventos do opencode e do Cursor saem das fixtures dos payloads reais (`tests/fixtures/agents/`). As sessões Claude levam origem Orca (`ORCA_WORKTREE_ID`) e um CLI falso do Orca responde o `displayName`, então a segunda linha desenha `workspace origem-medida-N` nas quatro; opencode e Cursor ficam sem origem e mostram `projeto medida-N`.
- O harness registrou Swap em todas as rodadas (0 nas cinco). A janela mapeou em 344×620 pixels do X (a margem da sombra).

## Cinco rodadas (KiB: mediana, mín–máx)

| Métrica | Mediana | Mín–máx | Limite | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous + Swap | 16 224 = 15,8 MiB | 16 140–16 840 | ≤ 25 MB | passa |
| RSS | 65 268 = 63,7 MiB | 64 928–66 148 | ≤ 80 MB | passa |

| Rodada | RSS | Pss | Private | Shared | Anonymous | Swap | Anonymous + Swap |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 64 928 | 48 692 | 41 440 | 23 488 | 16 236 | 0 | 16 236 |
| 2 | 65 140 | 48 764 | 41 532 | 23 608 | 16 224 | 0 | 16 224 |
| 3 | 65 268 | 48 952 | 41 772 | 23 496 | 16 140 | 0 | 16 140 |
| 4 | 66 148 | 49 861 | 42 656 | 23 492 | 16 840 | 0 | 16 840 |
| 5 | 65 812 | 49 318 | 42 072 | 23 740 | 16 156 | 0 | 16 156 |

As cinco rodadas ficaram na mesma faixa, sem Swap: Anonymous + Swap entre 16 140 e 16 840 KiB e RSS entre 64 928 e 66 148 KiB. A mediana é a da rodada 3 para RSS, Pss, Private e Shared, e a da rodada 2 para Anonymous + Swap.
