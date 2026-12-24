# T30: memória do widget com três agentes e dez sessões

**Spec**: `.specs/features/multiagente/spec.md` (P2: Memória dentro da AD-032, AGENF-03)
**Base**: `d21423c` (main, com as fases 1 a 5); o harness desta task não muda o binário medido
**Resultado**: passa. Anonymous + Swap 14 788 KiB (limite 25 MB) e RSS 63 032 KiB (limite 80 MB). Decisão: seguir.

## Como foi medido

- Release, `PERF_IMAGE=noble` (GTK 4.14.5, libadwaita 1.5), Xvfb do contêiner (nada tocou a tela do dono), `GSK_RENDERER=cairo`, modo leve.
- `PERF_IMAGE=noble dev/perf/container.sh --build` e depois `PERF_IMAGE=noble dev/perf/container.sh target/noble/release/sentinel-widget --runs 5 --renderer cairo --sessions 10`.
- O daemon do sandbox segurou 10 sessões na leitura das cinco rodadas: 4 `claude`, 4 `opencode`, 2 `cursor`; 3 `Rodando`, 2 `Esperando você`, 3 `Terminou`, 2 `Pede permissão` (um do Claude, um do opencode).
- Os eventos do opencode e do Cursor saem das fixtures dos payloads reais (`tests/fixtures/agents/`).
- O host estava carregado (load de 21 a 45). O harness passou a registrar o Swap, que ficou em 0 nas cinco rodadas.

## Cinco rodadas (KiB: mediana, mín–máx)

| Métrica | Mediana | Mín–máx | Limite | Resultado |
| --- | --- | --- | --- | --- |
| Anonymous + Swap | 14 788 = 14,4 MiB | 14 024–15 704 | ≤ 25 MB | passa |
| RSS | 63 032 = 61,6 MiB | 62 472–64 236 | ≤ 80 MB | passa |

| Rodada | RSS | Pss | Private | Shared | Anonymous | Swap |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 62 876 | 51 488 | 44 276 | 18 600 | 14 788 | 0 |
| 2 | 64 236 | 52 700 | 45 404 | 18 832 | 15 704 | 0 |
| 3 | 63 032 | 51 352 | 43 952 | 19 080 | 14 024 | 0 |
| 4 | 62 472 | 50 778 | 43 516 | 18 956 | 14 288 | 0 |
| 5 | 63 860 | 52 157 | 45 024 | 18 836 | 15 512 | 0 |

## Uma série descartada

Antes desta, uma série sem a coluna de Swap deu uma rodada fora da faixa (RSS 37 760, Anonymous 4 500), com o host usando 3,5 GB de swap. Essa leitura não somava o Swap, que é o que o limite da AD-032 conta, e por isso a série foi refeita inteira. As outras quatro rodadas dela ficaram entre 62 612 e 64 168 de RSS e entre 14 628 e 15 396 de Anonymous.
