# Memória do widget com o símbolo e a segunda linha

**Spec**: `.specs/features/origem-sessao/spec.md` (P2: Memória dentro da AD-032, ORINF-01)
**Base**: `46e50df` (fechamento da origem-sessao, binário final com o contraste da faixa âmbar e o cancelamento da consulta)
**Resultado**: passa. Anonymous + Swap 16 044 KiB (limite 25 MB) e RSS 65 184 KiB (limite 80 MB). Decisão: seguir.

## Como foi medido

- Release, `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), Xvfb do contêiner (nada tocou a tela do dono), `GSK_RENDERER=cairo`, modo leve.
- `PERF_IMAGE=noble dev/perf/container.sh --build` em `46e50df` e depois `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --sessions 10`.
- Binário medido: `target/noble/release/sentinel-widget`, sha256 `91028de5c83a4207bf7c2337e332a806dca49b57e4e8a0a09c0d0d131826b223`; `sentinel` do mesmo build: `a35cb3ad7375753f9c32bb6b5fa55647a9ec947a3e5cb87df4b8024c4b64cc4d`.
- O daemon do sandbox segurou 10 sessões na leitura das cinco rodadas: 4 `claude`, 4 `opencode`, 2 `cursor`; 3 `Rodando`, 2 `Esperando você`, 3 `Terminou`, 2 `Pede permissão`; 4 com `workspace`.
- Os eventos do opencode e do Cursor saem das fixtures dos payloads reais (`tests/fixtures/agents/`). As sessões Claude levam origem Orca (`ORCA_WORKTREE_ID`) e um CLI falso do Orca responde o `displayName`, então a segunda linha desenha `workspace origem-medida-N` nas quatro; opencode e Cursor ficam sem origem e mostram `projeto medida-N`.
- O harness registrou Swap em todas as rodadas (0 nas cinco). A janela mapeou em 344×620 pixels do X (a margem da sombra).

## Cinco rodadas (KiB: mediana, mín–máx)

| Métrica | Mediana | Mín–máx | Limite | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous + Swap | 16 044 = 15,7 MiB | 14 908–16 176 | ≤ 25 MB | passa |
| RSS | 65 184 = 63,7 MiB | 64 512–65 628 | ≤ 80 MB | passa |

| Rodada | RSS | Pss | Private | Shared | Anonymous | Swap | Anonymous + Swap |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 65 184 | 53 231 | 46 012 | 19 172 | 16 176 | 0 | 16 176 |
| 2 | 65 460 | 53 693 | 46 552 | 18 908 | 16 060 | 0 | 16 060 |
| 3 | 65 628 | 53 451 | 46 344 | 19 284 | 16 044 | 0 | 16 044 |
| 4 | 64 984 | 52 890 | 45 740 | 19 244 | 15 300 | 0 | 15 300 |
| 5 | 64 512 | 35 355 | 17 844 | 46 668 | 14 908 | 0 | 14 908 |

A rodada 5 teve mais Shared e menos Private/Pss sem Swap, e por isso ficou no mínimo de RSS e Anonymous; Anonymous + Swap ficou dentro do limite e da faixa das outras rodadas (14 908–16 176 KiB). A mediana das cinco rodadas é a da rodada 3 para Anonymous + Swap e a da rodada 1 para RSS.
