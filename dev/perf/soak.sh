#!/usr/bin/env bash
# Soak: does the widget's memory grow? Starts a daemon on temporary XDG dirs and a free port,
# opens the widget, and cycles 3 fake sessions through Pede permissão, Esperando você, Rodando
# and Terminou with `sentinel hook` and the fixtures of tests/fixtures. Permission requests end
# by deny (POST /decision) or by timeout, never by an aprovação. Samples the widget's RSS and
# PSS, Private, Anonymous, Swap and SwapPss (smaps_rollup), plus the host's MemAvailable and
# SwapFree, every interval into a CSV and prints peak, slope (KiB/h) and the verdict.
#
# usage: dev/perf/soak.sh <widget> --minutes N --interval M [--malloc-arena-max 2]
#                         [--sentinel <bin>] [--csv <path>] [--tick 4] [--rotate 5] [--peak-max KiB]
# --interval and --minutes are in minutes (fractions allowed); --tick is the seconds between
# the events of the cycle (4 ticks = one cycle through the 4 states). Three sessions stay alive;
# every --rotate cycles one of them is replaced by a new id, and the temporary config sets
# session_ttl_mins to 5, so the daemon prunes the dead ones many times in 2 h. The widget opens a real window on $DISPLAY: use container.sh for a
# virtual one. Verdict (WPF-10): `estável` when the mean of the last 3 samples is within 5% of
# the mean of the first 3, else `cresce`; decided on Anonymous + Swap (the memory the process allocates,
# wherever the kernel keeps it), with the RSS verdict beside it; the slope is printed for Anonymous + Swap,
# Anonymous, RSS, Private and PSS. With --peak-max the peak of Anonymous + Swap must also fit in it,
# else the verdict is `acima do pico`.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
# shellcheck source=lib.sh
. "$HERE/lib.sh"

widget="" minutes="" interval="" arena="" sentinel="" csv="" tick=4 rotate=5 peakmax=0
while [ $# -gt 0 ]; do
  case $1 in
    --minutes) minutes=$2; shift 2 ;;
    --interval) interval=$2; shift 2 ;;
    --malloc-arena-max) arena=$2; shift 2 ;;
    --sentinel) sentinel=$2; shift 2 ;;
    --csv) csv=$2; shift 2 ;;
    --tick) tick=$2; shift 2 ;;
    --rotate) rotate=$2; shift 2 ;;
    --peak-max) peakmax=$2; shift 2 ;;
    -h | --help) sed -n 2,21p "$0"; exit 0 ;;
    -*) echo "opção desconhecida: $1" >&2; exit 2 ;;
    *) widget=$1; shift ;;
  esac
done
[ -n "$widget" ] && [ -x "$widget" ] && [ -n "$minutes" ] && [ -n "$interval" ] ||
  { echo "uso: soak.sh <widget> --minutes N --interval M [--malloc-arena-max 2]" >&2; exit 2; }
[ -n "${DISPLAY:-}" ] || { echo "DISPLAY vazio: sem servidor X (use dev/perf/container.sh)" >&2; exit 2; }
sentinel=${sentinel:-$(dirname "$widget")/sentinel}
[ -x "$sentinel" ] || { echo "binário sentinel não achado em $sentinel (--sentinel)" >&2; exit 2; }
csv=${csv:-$ROOT/target/perf/soak-$(basename "$widget")-$(date +%Y%m%d-%H%M%S).csv}
mkdir -p "$(dirname "$csv")"

work=$(mktemp -d)
daemon_pid="" widget_pid=""
cleanup() {
  [ -n "$widget_pid" ] && kill "$widget_pid" 2>/dev/null || true
  [ -n "$daemon_pid" ] && kill "$daemon_pid" 2>/dev/null || true
  jobs -p | xargs -r kill 2>/dev/null || true
  wait 2>/dev/null || true
  perf_bus_stop
  rm -rf "$work"
}
trap cleanup EXIT

port=$(perf_free_port)
perf_sandbox "$work/sb" "$port"
# 15 s timeout: the requests left alone end by timeout inside the run. 5 min TTL: idle sessions are pruned.
printf '{"port": %s, "timeout_secs": 15, "session_ttl_mins": 5}\n' "$port" >"$work/sb/config/sentinel/config.json"
perf_bus_start "$work/bus"
xdg=(XDG_CONFIG_HOME="$work/sb/config" XDG_STATE_HOME="$work/sb/state" "${PERF_BUS_ENV[@]}")
base="http://127.0.0.1:$port"

env "${xdg[@]}" "$sentinel" daemon >"$work/daemon.log" 2>&1 &
daemon_pid=$!
for _ in $(seq 50); do
  [ -s "$work/sb/config/sentinel/token" ] && curl -fs -o /dev/null -H "Authorization: Bearer $(cat "$work/sb/config/sentinel/token")" "$base/v1/health" && break
  sleep 0.2
done
token=$(cat "$work/sb/config/sentinel/token" 2>/dev/null) || { echo "daemon não subiu" >&2; cat "$work/daemon.log" >&2; exit 1; }
auth="Authorization: Bearer $token"

widget_env=("${xdg[@]}")
[ -n "$arena" ] && widget_env+=(MALLOC_ARENA_MAX="$arena")
env "${widget_env[@]}" "$widget" >"$work/widget.out" 2>"$work/widget.err" &
widget_pid=$!
perf_wait_mapped "$widget_pid" 30 || { echo "o widget não mapeou a janela em 30 s" >&2; cat "$work/widget.err" >&2; exit 1; }
sleep 3

fix_perm=$ROOT/tests/fixtures/permission_request.json
fix_stop=$ROOT/tests/fixtures/stop.json
fix_note=$ROOT/tests/fixtures/notification.json
# hook <fixture-or-json> <session> : posts one fake hook event through the real `sentinel hook`.
hook() {
  local sess=$1 src=$2
  sed -e "s/\"session_id\": *\"[^\"]*\"/\"session_id\": \"$sess\"/" \
    -e "s#\"cwd\": *\"[^\"]*\"#\"cwd\": \"/home/user/$sess\"#" "$src" |
    env "${xdg[@]}" "$sentinel" hook >/dev/null 2>&1 || true
}
note_idle=$work/idle.json
sed 's/"notification_type": *"[^"]*"/"notification_type": "idle_prompt"/' "$fix_note" >"$note_idle"
prompt=$work/prompt.json
printf '{"session_id": "x", "cwd": "/x", "hook_event_name": "UserPromptSubmit", "prompt": "soak"}\n' >"$prompt"

pending_ids() { # session
  curl -fs -H "$auth" "$base/v1/sessions" |
    python3 -c 'import json,sys
for s in json.load(sys.stdin)["sessions"]:
    if s["id"] == sys.argv[1]:
        print(*[p["id"] for p in s["pending"]], sep="\n")' "$1" 2>/dev/null || true
}
denied=0 timed=0 events=0 reqn=0
# permission <session> <mode>: mode deny answers the request with deny; timeout leaves it alone.
permission() {
  local sess=$1 mode=$2 before id i
  before=$(pending_ids "$sess")
  hook "$sess" "$fix_perm" &
  [ "$mode" = deny ] || return 0
  for i in $(seq 25); do
    id=$(comm -13 <(printf '%s\n' "$before" | sort) <(pending_ids "$sess" | sort) | head -1)
    if [ -n "$id" ]; then
      curl -fs -o /dev/null -X POST -H "$auth" -H 'Content-Type: application/json' \
        -d '{"action":"deny"}' "$base/v1/requests/$id/decision" || true
      return 0
    fi
    sleep 0.2
  done
}

# Sessions the daemon holds right now, from /v1/sessions: with the short TTL the count stays
# near 3 only if the daemon prunes the replaced ids.
count_sessions() {
  curl -fs -H "$auth" "$base/v1/sessions" | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["sessions"]))' 2>/dev/null || echo -1
}
echo "minuto,rss_kib,pss_kib,private_kib,anonymous_kib,sessoes,swap_kib,swappss_kib,mem_available_kib,swap_free_kib" >"$csv"
# Window closed or scale/monitor changed during the run: checked at every sample.
mon0=$(perf_monitors) win_lost="" mon_changed=""
sample() { # elapsed-seconds
  [ -n "$(perf_find_window "$widget_pid")" ] || win_lost=${win_lost:-"minuto $(awk -v t="$1" 'BEGIN {printf "%.1f", t / 60}')"}
  [ "$(perf_monitors)" = "$mon0" ] || mon_changed=${mon_changed:-"minuto $(awk -v t="$1" 'BEGIN {printf "%.1f", t / 60}')"}
  kill -0 "$widget_pid" 2>/dev/null || { echo "o widget morreu durante o soak" >&2; tail -5 "$work/widget.err" >&2; exit 1; }
  read -r _ pss priv _ anon < <(perf_mem "$widget_pid")
  read -r rss swap swappss < <(awk '/^Rss:/ {r=$2} /^Swap:/ {s=$2} /^SwapPss:/ {p=$2} END {print r+0, s+0, p+0}' "/proc/$widget_pid/smaps_rollup")
  # /proc/meminfo is not namespaced: inside a container these are the host's numbers.
  read -r avail swapfree < <(awk '/^MemAvailable:/ {a=$2} /^SwapFree:/ {f=$2} END {print a+0, f+0}' /proc/meminfo)
  awk -v t="$1" -v r="$rss" -v p="$pss" -v u="$priv" -v a="$anon" -v n="$(count_sessions)" -v s="$swap" -v sp="$swappss" -v m="$avail" -v f="$swapfree" 'BEGIN {printf "%.2f,%d,%d,%d,%d,%d,%d,%d,%d,%d\n", t / 60, r, p, u, a, n, s, sp, m, f}' >>"$csv"
}

total=$(awk -v m="$minutes" 'BEGIN {printf "%d", m * 60}')
step=$(awk -v m="$interval" 'BEGIN {printf "%d", m * 60}')
[ "$step" -ge 1 ] || step=1
start=$(date +%s)
next_sample=0 t=0
sess_start="" sess_mid=""
ids=(soak-1 soak-2 soak-3) created=3
while :; do
  t=$(($(date +%s) - start))
  # The first sample waits for the first round of hooks, so the session count at minute 0 is 3, not 0.
  if [ "$t" -ge "$next_sample" ] && [ "$events" -ge 1 ]; then
    sample "$t"
    next_sample=$((next_sample + step))
  fi
  [ "$t" -ge "$total" ] && break
  [ -z "$sess_start" ] && [ "$events" -ge 1 ] && sess_start=$(count_sessions)
  [ -z "$sess_mid" ] && [ $((t * 2)) -ge "$total" ] && sess_mid=$(count_sessions)
  # One tick: every session moves one phase on; the three sit in different phases at each tick.
  if [ "$events" -gt 0 ] && [ $((events % (4 * rotate))) -eq 0 ]; then
    created=$((created + 1))
    ids[$(((events / (4 * rotate)) % 3))]="soak-$created"
  fi
  for idx in 0 1 2; do
    sess=${ids[$idx]}
    case $(((events + idx) % 4)) in
      0)
        reqn=$((reqn + 1))
        if [ $((reqn % 3)) -eq 0 ]; then permission "$sess" timeout & timed=$((timed + 1)); else permission "$sess" deny & denied=$((denied + 1)); fi
        ;;
      1) hook "$sess" "$note_idle" ;;
      2) hook "$sess" "$prompt" ;;
      3) hook "$sess" "$fix_stop" ;;
    esac
  done
  events=$((events + 1))
  sleep "$tick"
done

sess_end=$(count_sessions)
echo "monitores: $mon0"
echo "janela fechada durante a corrida: ${win_lost:-não}; escala/monitor mudou: ${mon_changed:-não}"
echo "widget: $widget"
echo "arena: ${arena:-padrão}"
renderer=$(sed -n 's/^sentinel-widget: renderer=//p' "$work/widget.err" | head -1)
echo "renderer (linha do log): ${renderer:-n/d}"
echo "sessões criadas no total: $created (3 vivas por vez, uma trocada a cada $rotate ciclos)"
echo "sessões no daemon (início/meio/fim): ${sess_start:-n/d}/${sess_mid:-n/d}/$sess_end (TTL de 5 min; sem poda o fim seria $created)"
echo "ticks: $events (3 sessões cada); pedidos: $denied negados, $timed deixados ao timeout; aprovados: 0"
echo "csv: $csv"
# What the daemon itself logged for the permission requests (decision/source), as proof.
python3 - "$work/sb/state/sentinel/events.jsonl" <<'PY' || true
import collections, json, sys
c = collections.Counter()
for line in open(sys.argv[1]):
    e = json.loads(line)
    if e.get("tool"):
        c[f'{e.get("decision")}/{e.get("source")}'] += 1
print("log do daemon (decisão/origem):", dict(c) or "vazio")
PY
awk -F, -v peakmax="$peakmax" '
  NR > 1 {
    n++; t[n] = $1; r[n] = $2; p[n] = $3; u[n] = $4; an[n] = $5; v[n] = $5 + $7
    if (v[n] > vpeak) {vpeak = v[n]; vpeakt = t[n]}
    if ($7 > speak) {speak = $7; speakt = t[n]}
    if (an[n] > peak) {peak = an[n]; peakt = t[n]}
    if (r[n] > rpeak) {rpeak = r[n]; rpeakt = t[n]}
  }
  function slope(y,   i, sx, sy, sxx, sxy, h) {
    for (i = 1; i <= n; i++) {h = t[i] / 60; sx += h; sy += y[i]; sxx += h * h; sxy += h * y[i]}
    return (n * sxx - sx * sx) == 0 ? 0 : (n * sxy - sx * sy) / (n * sxx - sx * sx)
  }
  function delta(y,   i, k, a, b) {
    k = (n < 3) ? n : 3
    for (i = 1; i <= k; i++) {a += y[i]; b += y[n - k + i]}
    A = a / k; B = b / k
    return (B - A) / A * 100
  }
  END {
    k = (n < 3) ? n : 3
    da = delta(an); aa = A; ab = B
    dr = delta(r); ra = A; rb = B
    dv = delta(v); va = A; vb = B
    printf "amostras: %d\n", n
    printf "pico: %d KiB Anonymous (minuto %.1f); %d KiB RSS (minuto %.1f)\n", peak, peakt, rpeak, rpeakt
    printf "pico Anonymous+Swap: %d KiB (minuto %.1f); pico de Swap: %d KiB (minuto %.1f)\n", vpeak, vpeakt, speak, speakt
    printf "Anonymous+Swap, média das %d primeiras: %.0f KiB; das %d últimas: %.0f KiB; diferença %+.1f%%\n", k, va, k, vb, dv
    printf "Anonymous, média das %d primeiras: %.0f KiB; das %d últimas: %.0f KiB; diferença %+.1f%%\n", k, aa, k, ab, da
    printf "RSS, média das %d primeiras: %.0f KiB; das %d últimas: %.0f KiB; diferença %+.1f%%\n", k, ra, k, rb, dr
    printf "inclinação: %+.0f KiB/h (Anonymous+Swap), %+.0f KiB/h (Anonymous), %+.0f KiB/h (RSS), %+.0f KiB/h (Private), %+.0f KiB/h (PSS)\n", slope(v), slope(an), slope(r), slope(u), slope(p)
    if (peakmax > 0) printf "pico dentro de %d KiB: %s\n", peakmax, (vpeak <= peakmax) ? "sim" : "não"
    printf "veredito: %s (Anonymous+Swap)\n", (dv > 5) ? "cresce" : (peakmax > 0 && vpeak > peakmax) ? "acima do pico" : "estável"
    printf "veredito RSS: %s\n", (dr <= 5) ? "estável" : "cresce"
    if (n < 6) print "aviso: menos de 6 amostras; as primeiras e as últimas se sobrepõem, o veredito é só indicativo"
  }' "$csv"
