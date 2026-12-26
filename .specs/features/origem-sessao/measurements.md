# Memória do widget com o símbolo e a segunda linha

**Spec**: `.specs/features/origem-sessao/spec.md` (P2: Memória dentro da AD-032, ORINF-01)
**Base**: `b5853f6` (fase 2 com as correções do review); o harness desta task não muda o binário medido
**Resultado**: passa. Anonymous + Swap 16 076 KiB (limite 25 MB) e RSS 63 604 KiB (limite 80 MB). Decisão: seguir.

## Como foi medido

- Release, `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), Xvfb do contêiner (nada tocou a tela do dono), `GSK_RENDERER=cairo`, modo leve.
- `PERF_IMAGE=noble dev/perf/container.sh --build` em `b5853f6` (com o harness de `dev/perf/measure.sh` desta task no worktree; o harness não entra no binário) e depois `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --sessions 10`.
- Binário medido: `target/noble/release/sentinel-widget`, sha256 `ccd27977f556f0f7dc56cbe6b95e6ab292917821341f4259f6131ae1eb364259`; `sentinel` do mesmo build: `9e78739d9f2623cd83d40deb1c7c066fa8f3f0125a890230e364ca862f2a172a`.
- O daemon do sandbox segurou 10 sessões na leitura das cinco rodadas: 4 `claude`, 4 `opencode`, 2 `cursor`; 3 `Rodando`, 2 `Esperando você`, 3 `Terminou`, 2 `Pede permissão`; 4 com `workspace`.
- Os eventos do opencode e do Cursor saem das fixtures dos payloads reais (`tests/fixtures/agents/`). As sessões Claude levam origem Orca (`ORCA_WORKTREE_ID`) e um CLI falso do Orca responde o `displayName`, então a segunda linha desenha `workspace origem-medida-N` nas quatro; opencode e Cursor ficam sem origem e mostram `projeto medida-N`.
- O harness passou a registrar o Swap (0 em quatro rodadas, 4912 KiB na rodada 4, por pressão do host; Anonymous + Swap da rodada 4 foi 15 728 KiB). A janela mapeou em 344×620 pixels do X (a margem da sombra).

## Cinco rodadas (KiB: mediana, mín–máx)

| Métrica | Mediana | Mín–máx | Limite | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous + Swap | 16 076 = 15,7 MiB | 15 728–16 788 | ≤ 25 MB | passa |
| RSS | 63 604 = 62,1 MiB | 23 664–65 068 | ≤ 80 MB | passa |

| Rodada | RSS | Pss | Private | Shared | Anonymous | Swap | Anonymous + Swap |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 65 068 | 53 131 | 46 008 | 19 060 | 15 880 | 0 | 15 880 |
| 2 | 64 464 | 52 658 | 45 632 | 18 832 | 16 160 | 0 | 16 160 |
| 3 | 63 152 | 51 516 | 44 552 | 18 600 | 16 076 | 0 | 16 076 |
| 4 | 23 664 | 15 170 | 13 372 | 7 992 | 10 816 | 4 912 | 15 728 |
| 5 | 63 604 | 53 723 | 48 408 | 15 144 | 16 788 | 0 | 16 788 |

A rodada 4 teve 4,8 MB em swap e por isso caiu em RSS e Anonymous; somado o Swap, Anonymous + Swap ficou em 15 728 KiB, dentro do limite e da faixa das outras rodadas (15 880–16 788 KiB). O mínimo de RSS da tabela é o dela; a mediana das cinco rodadas é a da rodada 5.
