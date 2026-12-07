#!/usr/bin/env bash
# Idle memory of a GTK binary: opens it, waits for the window to map plus a settle time,
# then reads RSS (ps), smaps_rollup (Pss, Private, Shared, Anonymous) and smaps (top 10
# by RSS, classified), the renderer and the scale factor. Repeats N times and prints the
# median and the min–max as markdown.
#
# usage: dev/perf/measure.sh <binary> [--runs 5] [--renderer <name>] [--label <x>] [--settle 30]
#                            [--size WxH] [--env VAR=VAL]...
# --renderer sets GSK_RENDERER (cairo; gl on GTK < 4.14, ngl on GTK >= 4.14); the table records
# it as forçado beside the renderer the run reports or the mapped libraries imply.
# --env VAR=VAL (repeatable) adds an environment variable to the measured binary and the table
# prints it above the table; for example GDK_DEBUG=gl-disable.
# --size sets SENTINEL_MINIMAL_SIZE for examples/minimal; the janela column always records the
# geometry the window really mapped with.
# The binary opens a real window on $DISPLAY: use dev/perf/container.sh for a virtual one.
# Only release binaries belong here (WPF-14).
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=lib.sh
. "$HERE/lib.sh"

bin="" runs=5 renderer="" label="" settle=30 size="" extra_env=()
while [ $# -gt 0 ]; do
  case $1 in
    --runs) runs=$2; shift 2 ;;
    --renderer) renderer=$2; shift 2 ;;
    --label) label=$2; shift 2 ;;
    --settle) settle=$2; shift 2 ;;
    --size) size=$2; shift 2 ;;
    --env) extra_env+=("$2"); shift 2 ;;
    -h | --help) sed -n 2,14p "$0"; exit 0 ;;
    -*) echo "opção desconhecida: $1" >&2; exit 2 ;;
    *) bin=$1; shift ;;
  esac
done
[ -n "$bin" ] && [ -x "$bin" ] || { echo "uso: measure.sh <binário> [--runs N] [--renderer R] [--label X] [--settle S] [--size WxH]" >&2; exit 2; }
[ -n "${DISPLAY:-}" ] || { echo "DISPLAY vazio: sem servidor X (use dev/perf/container.sh)" >&2; exit 2; }
label=${label:-$(basename "$bin")}
exe=$(basename "$bin")

work=$(mktemp -d)
pid=""
cleanup() {
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  perf_bus_stop
  rm -rf "$work"
}
trap cleanup EXIT
monitors=$(perf_monitors)
perf_bus_start "$work/bus"

declare -a RSS PSS PRIV SHR ANON RENDERERS SCALES SIZES
for ((n = 1; n <= runs; n++)); do
  perf_sandbox "$work/sb$n" "$(perf_free_port)"
  env_args=(XDG_CONFIG_HOME="$work/sb$n/config" XDG_STATE_HOME="$work/sb$n/state" "${PERF_BUS_ENV[@]}")
  [ -n "$renderer" ] && env_args+=(GSK_RENDERER="$renderer")
  [ -n "$size" ] && env_args+=(SENTINEL_MINIMAL_SIZE="$size")
  [ ${#extra_env[@]} -gt 0 ] && env_args+=("${extra_env[@]}")
  env "${env_args[@]}" "$bin" >"$work/out$n" 2>"$work/err$n" &
  pid=$!
  perf_wait_mapped "$pid" 30 || { echo "run $n: a janela não mapeou em 30 s" >&2; cat "$work/err$n" >&2; exit 1; }
  sleep "$settle"
  kill -0 "$pid" 2>/dev/null || { echo "run $n: o processo morreu" >&2; cat "$work/err$n" >&2; exit 1; }
  read -r rss pss priv shr anon < <(perf_mem "$pid")
  perf_smaps "$pid" "$exe" >"$work/smaps$n"
  # Renderer: the binary's own report, else inferred from the mapped libraries. A forced renderer
  # (--renderer, GSK_RENDERER) is always recorded beside it, so the inference can be checked
  # against a forced run of the same binary.
  r=$(sed -n 's/^renderer=//p' "$work/err$n" | head -1)
  if [ -z "$r" ]; then
    if grep -qE 'libvulkan|vulkan' "/proc/$pid/maps"; then r="vulkan (inferido)"
    elif grep -qE 'libEGL|libGL|/dri/' "/proc/$pid/maps"; then r="gl (inferido)"
    else r="cairo (inferido)"; fi
  fi
  [ -n "$renderer" ] && r="$r [forçado: GSK_RENDERER=$renderer]"
  s=$(sed -n 's/^scale=//p' "$work/err$n" | head -1)
  if [ -z "$s" ]; then
    if [ -n "${GDK_SCALE:-}" ]; then s="$GDK_SCALE (GDK_SCALE)"
    else s=$(printf "%s\n" "$monitors" | sed -n 's/.*@0,0=\([0-9.]*\).*/\1 (GNOME, monitor em 0,0)/p'); s=${s:-n/d}; fi
  fi
  # Mapped window size, as X reports it (device pixels): the render surfaces scale with it.
  read -r _ sz < <(perf_find_window "$pid" || echo "- n/d")
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  pid=""
  RSS+=("$rss"); PSS+=("$pss"); PRIV+=("$priv"); SHR+=("$shr"); ANON+=("$anon")
  RENDERERS+=("$r"); SCALES+=("$s"); SIZES+=("$sz")
  echo "run $n/$runs: rss=$rss pss=$pss private=$priv shared=$shr anonymous=$anon renderer=$r escala=$s janela=$sz" >&2
done

fmt() { read -r m lo hi < <(perf_stats "$@"); printf '%s (%s–%s)' "$m" "$lo" "$hi"; }
uniq_join() { printf '%s\n' "$@" | sort | uniq -c | sort -nr | awk '{c=$1; $1=""; sub(/^ /,""); printf "%s%s", (NR>1?", ":""), $0 (c<'"$runs"' ? " ×" c : "")}'; }

echo "## $label"
echo
echo "Monitores (escala por monitor; a janela abre em 0,0): $monitors"
echo
[ ${#extra_env[@]} -gt 0 ] && { echo "Variáveis de ambiente extras: ${extra_env[*]}"; echo; }
echo "$runs execução(ões); valores em KiB: mediana (mín–máx)."
echo
echo "| Rss | Pss | Private | Shared | Anonymous | renderer | escala | janela |"
echo "| --- | --- | --- | --- | --- | --- | --- | --- |"
echo "| $(fmt "${RSS[@]}") | $(fmt "${PSS[@]}") | $(fmt "${PRIV[@]}") | $(fmt "${SHR[@]}") | $(fmt "${ANON[@]}") | $(uniq_join "${RENDERERS[@]}") | $(uniq_join "${SCALES[@]}") | $(uniq_join "${SIZES[@]}") |"
echo

# Decomposition from the run whose RSS is the median (lower median for an even count).
mid=$(printf '%s\n' "${!RSS[@]}" | while read -r i; do echo "${RSS[$i]} $i"; done | sort -n | awk '{i[NR]=$2} END {print i[int((NR+1)/2)]}')
echo "Decomposição da execução $((mid + 1)) (a de RSS mediano), RSS por classe:"
echo
echo "| Classe | RSS KiB |"
echo "| --- | --- |"
awk -F'\t' '{t[$1] += $3} END {for (c in t) printf "| %s | %d |\n", c, t[c]}' "$work/smaps$((mid + 1))" | sort -t'|' -k3,3nr
echo
echo "Top 10 por RSS:"
echo
echo "| Classe | Mapeamento | RSS KiB | Mapeamentos |"
echo "| --- | --- | --- | --- |"
head -10 "$work/smaps$((mid + 1))" | awk -F'\t' '{printf "| %s | %s | %d | %d |\n", $1, $2, $3, $4}'
