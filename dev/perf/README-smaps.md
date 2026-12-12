# Leitura por mapeamento (LEVE-12)

`smaps-groups.py` lê `/proc/<PID>/smaps` do widget a cada N minutos e grava um CSV com a memória de cada
grupo de mapeamentos. É só leitura: não usa ptrace, não manda sinal, não toca na janela, na sessão nem no
daemon (só um `GET /v1/sessions`, com o token do próprio dono, para contar as sessões).

## Para a noite de uso real (widget instalado, v0.1.1)

```sh
python3 -I dev/perf/smaps-groups.py --interval 30 --out ~/.cache/sentinel-leve12/smaps-groups.csv
```

Sem `--pid` ele acha o `sentinel-widget` (o de `~/.local/bin`, se houver mais de um). Deixe rodando num
terminal (ou `nohup ... &`); ele para sozinho quando o widget termina. Uma leitura avulsa, para testar:

```sh
python3 -I dev/perf/smaps-groups.py --once --out /tmp/teste.csv
```

Outras opções: `--pid N`, `--duration-min N`, `--port 7777`, `--token-file ~/.config/sentinel/token`.

## Resumo: qual grupo cresceu e quanto

```sh
python3 -I dev/perf/smaps-summary.py ~/.cache/sentinel-leve12/smaps-groups.csv --window 120
```

Mostra o total do `smaps_rollup`, a soma por tipo (heap, anon, stack, file, special) e os grupos que mais
crescem, com a inclinação em MB/h (mínimos quadrados de Anonymous + Swap) na corrida inteira e nos últimos
`--window` minutos, e a variação do Rss. Ordena pela janela final.

## Grupos

- `heap`: `[heap]` (o heap principal do malloc) e `malloc-arenas` (as arenas de outras threads).
- `anon`: anônimo sem nome (o que o malloc não gerencia: `mmap` direto de bibliotecas, buffers).
- `stack`: `[stack]` e pilhas de threads.
- `special`: `[vvar]`, `[vdso]`, `[vsyscall]` e anônimos nomeados pelo programa.
- `file`: um grupo por arquivo mapeado (biblioteca, fonte, cache). O Anonymous de um arquivo são as
  páginas privadas escritas (`.data`, relocações).

Como separa as arenas e as pilhas sem ptrace: a glibc 2.35+ nomeia as arenas (`[anon: glibc: malloc arena]`)
e as pilhas de thread; sem o nome, vale a heurística (mapeamento rw sem nome alinhado em 64 MiB é arena;
rw sem nome de 1 a 16 MiB logo depois de uma página de guarda `---p` é pilha). As colunas do CSV estão no
cabeçalho do script (`--help`).

## No contêiner

`dev/perf/growth.sh --smaps` (via `container.sh --growth`) chama o mesmo script a cada amostra e grava em
`<csv>.smaps.csv`. `dev/perf/growth.sh --text varied --notifier --pause-every N` usa texto variado,
um servidor de notificações (dunst) no barramento privado e pausa o widget (SIGSTOP) por alguns minutos.

Testes: `python3 -I dev/perf/test_smaps.py`.
