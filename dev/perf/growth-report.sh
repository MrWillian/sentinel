#!/usr/bin/env bash
# Slope of a growth.sh CSV: least squares of Anonymous+Swap, Anonymous, Rss over the whole run
# and over the last N minutes (default 60). Usage: growth-report.sh <csv> [window-minutes]
set -euo pipefail
csv=${1:?uso: growth-report.sh <csv> [minutos]} win=${2:-60}
awk -F, -v win="$win" '
  NR == 1 { for (i = 1; i <= NF; i++) col[$i] = i; next }
  { n++; t[n] = $col["minuto"]; v["anon_swap",n] = $col["anon_swap_kib"]; v["anon",n] = $col["anonymous_kib"]; v["rss",n] = $col["rss_kib"] }
  function slope(name, from,   i, k, sx, sy, sxx, sxy, h) {
    for (i = from; i <= n; i++) { k++; h = t[i] / 60; y = v[name,i]; sx += h; sy += y; sxx += h * h; sxy += h * y }
    return (k * sxx - sx * sx) == 0 ? 0 : (k * sxy - sx * sy) / (k * sxx - sx * sx)
  }
  END {
    last = t[n]; from = 1
    for (i = 1; i <= n; i++) if (t[i] >= last - win) { from = i; break }
    printf "amostras: %d, até o minuto %.1f; janela final: %d amostras desde o minuto %.1f\n", n, last, n - from + 1, t[from]
    printf "inclinação, corrida inteira: Anonymous+Swap %+.2f MB/h, Anonymous %+.2f MB/h, Rss %+.2f MB/h\n", slope("anon_swap", 1) / 1024, slope("anon", 1) / 1024, slope("rss", 1) / 1024
    printf "inclinação, últimos %d min:   Anonymous+Swap %+.2f MB/h, Anonymous %+.2f MB/h, Rss %+.2f MB/h\n", win, slope("anon_swap", from) / 1024, slope("anon", from) / 1024, slope("rss", from) / 1024
    printf "Anonymous+Swap: início %d KiB, fim %d KiB (%+.1f%%)\n", v["anon_swap",1], v["anon_swap",n], (v["anon_swap",n] - v["anon_swap",1]) / v["anon_swap",1] * 100
  }' "$csv"
