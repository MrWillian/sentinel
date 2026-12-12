#!/usr/bin/env bash
# Growth run (LEVE-12): does the widget's memory grow with time, or with events?
# Same widget, daemon and sandbox as soak.sh, but the load is the one of real use (see
# growth_driver.py) and the sample is every few minutes into a CSV.
#
#   --mode idle  4 live sessions (long names), then no new events: the time-only control.
#   --mode real  the same 4 sessions with a cycle every --round s: prompt, a permission request
#                approved (2 of 3) or denied, a notification, a Stop with a long message, and a
#                collapse/expand of the window every --collapse-every s (real XTest clicks).
#
# usage: dev/perf/growth.sh <widget> --mode idle|real --minutes N [--interval 5] [--csv path]
#                           [--round 30] [--collapse-every 180] [--sentinel bin] [--wrap "cmd ..."]
# --text varied: new names and texts in many scripts at every cycle (growth_driver.py).
# --text corpus: a closed set of 300 such texts repeated in a loop. --speed F: waits inside a cycle / F.
# --notifier: dunst on the private session bus, so the daemon's notifications take the real
#   D-Bus path (org.freedesktop.Notifications); the image needs dunst (noble-ht has it).
# --pause-every N --pause-secs S: the widget is stopped (SIGSTOP, not killed) for S s every N s, so
#   the daemon shows the permission requests as notifications (no widget answering `seen`).
# --smaps: every sample also appends the groups of mappings (smaps-groups.py) to <csv>.smaps.csv.
# --wrap runs the widget under a prefix command, e.g. --wrap "heaptrack -o /repo/target/perf/ht";
# the pid sampled is then the widget's, found by its executable. Run it inside the container
# (dev/perf/container.sh --growth ...): the widget opens a window on $DISPLAY.
# Sessions live 1440 min (session_ttl_mins), so nothing is pruned during the run.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
# shellcheck source=lib.sh
. "$HERE/lib.sh"

widget="" mode="" minutes="" interval=5 csv="" round=30 collapse=180 sentinel="" wrap=""
text=fixed speed=1 notifier="" pause_every=0 pause_secs=240 smaps=""
while [ $# -gt 0 ]; do
  case $1 in
    --mode) mode=$2; shift 2 ;;
    --minutes) minutes=$2; shift 2 ;;
    --interval) interval=$2; shift 2 ;;
    --csv) csv=$2; shift 2 ;;
    --round) round=$2; shift 2 ;;
    --collapse-every) collapse=$2; shift 2 ;;
    --sentinel) sentinel=$2; shift 2 ;;
    --wrap) wrap=$2; shift 2 ;;
    --text) text=$2; shift 2 ;;
    --speed) speed=$2; shift 2 ;;
    --notifier) notifier=1; shift ;;
    --pause-every) pause_every=$2; shift 2 ;;
    --pause-secs) pause_secs=$2; shift 2 ;;
    --smaps) smaps=1; shift ;;
    -h | --help) sed -n 2,17p "$0"; exit 0 ;;
    -*) echo "opção desconhecida: $1" >&2; exit 2 ;;
    *) widget=$1; shift ;;
  esac
done
[ -x "$widget" ] && [ -n "$minutes" ] && { [ "$mode" = idle ] || [ "$mode" = real ]; } ||
  { echo "uso: growth.sh <widget> --mode idle|real --minutes N [--interval 5]" >&2; exit 2; }
[ -n "${DISPLAY:-}" ] || { echo "DISPLAY vazio: sem servidor X (use dev/perf/container.sh --growth)" >&2; exit 2; }
sentinel=${sentinel:-$(dirname "$widget")/sentinel}
csv=${csv:-$ROOT/target/perf/growth-$mode-$(date +%Y%m%d-%H%M%S).csv}
mkdir -p "$(dirname "$csv")"

work=$(mktemp -d)
daemon_pid="" launch_pid="" widget_pid="" driver_pid="" notifier_pid=""
cleanup() {
  [ -n "$driver_pid" ] && kill "$driver_pid" 2>/dev/null || true
  [ -n "$widget_pid" ] && kill -CONT "$widget_pid" 2>/dev/null || true
  [ -n "$notifier_pid" ] && kill "$notifier_pid" 2>/dev/null || true
  [ -n "$widget_pid" ] && kill "$widget_pid" 2>/dev/null || true
  # With --wrap the launcher (heaptrack) must write its data after the widget ends.
  [ -n "$launch_pid" ] && wait "$launch_pid" 2>/dev/null || true
  [ -n "$daemon_pid" ] && kill "$daemon_pid" 2>/dev/null || true
  jobs -p | xargs -r kill 2>/dev/null || true
  wait 2>/dev/null || true
  perf_bus_stop
  rm -rf "$work"
}
trap cleanup EXIT

port=$(perf_free_port)
perf_sandbox "$work/sb" "$port"
printf '{"port": %s, "timeout_secs": 120, "session_ttl_mins": 1440}\n' "$port" >"$work/sb/config/sentinel/config.json"
perf_bus_start "$work/bus"
xdg=(XDG_CONFIG_HOME="$work/sb/config" XDG_STATE_HOME="$work/sb/state" "${PERF_BUS_ENV[@]}")
base="http://127.0.0.1:$port"

if [ -n "$notifier" ]; then
  command -v dunst >/dev/null || { echo "dunst ausente na imagem (use PERF_IMAGE=noble-ht)" >&2; exit 2; }
  env "${xdg[@]}" dunst >"$work/dunst.log" 2>&1 &
  notifier_pid=$!
  sleep 1
  kill -0 "$notifier_pid" 2>/dev/null || { echo "dunst não subiu" >&2; cat "$work/dunst.log" >&2; exit 1; }
  # Proof the real D-Bus path has a server: the name is owned on the private bus.
  env "${xdg[@]}" gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.GetNameOwner org.freedesktop.Notifications >/dev/null ||
    { echo "org.freedesktop.Notifications sem dono no barramento" >&2; exit 1; }
fi
env "${xdg[@]}" "$sentinel" daemon >"$work/daemon.log" 2>&1 &
daemon_pid=$!
tokenfile=$work/sb/config/sentinel/token
for _ in $(seq 50); do
  [ -s "$tokenfile" ] && curl -fs -o /dev/null -H "Authorization: Bearer $(cat "$tokenfile")" "$base/v1/health" && break
  sleep 0.2
done
[ -s "$tokenfile" ] || { echo "daemon não subiu" >&2; cat "$work/daemon.log" >&2; exit 1; }

# shellcheck disable=SC2086
env "${xdg[@]}" $wrap "$widget" >"$work/widget.out" 2>"$work/widget.err" &
launch_pid=$!
widget_pid=$launch_pid
if [ -n "$wrap" ]; then # the widget is the child that runs the widget binary
  widget_pid=""
  for _ in $(seq 100); do
    for p in $(pgrep -x "$(basename "$widget")" 2>/dev/null); do
      [ "$(readlink -f "/proc/$p/exe")" = "$(readlink -f "$widget")" ] && widget_pid=$p
    done
    [ -n "$widget_pid" ] && break
    sleep 0.2
  done
  [ -n "$widget_pid" ] || { echo "widget não achado sob --wrap" >&2; cat "$work/widget.err" >&2; exit 1; }
fi
perf_wait_mapped "$widget_pid" 60 || { echo "o widget não mapeou a janela em 60 s" >&2; cat "$work/widget.err" >&2; exit 1; }
sleep 3
dpid=$daemon_pid

# The driver gets the same environment as the daemon and widget (port, token, bus).
env "${xdg[@]}" python3 -I "$HERE/growth_driver.py" --mode "$mode" --sentinel "$sentinel" --base "$base" \
  --token-file "$tokenfile" --widget-pid "$widget_pid" --round "$round" --collapse-every "$collapse" \
  --stats-file "$work/stats.json" --text "$text" --speed "$speed" --pause-every "$pause_every" --pause-secs "$pause_secs" >"$work/driver.out" 2>&1 &
driver_pid=$!

count_sessions() {
  curl -fs -H "Authorization: Bearer $(cat "$tokenfile")" "$base/v1/sessions" |
    python3 -c 'import json,sys; print(len(json.load(sys.stdin)["sessions"]))' 2>/dev/null || echo -1
}
dstat() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get(sys.argv[2], 0))' "$work/stats.json" "$1" 2>/dev/null || echo 0; }
echo "minuto,rss_kib,anonymous_kib,swap_kib,anon_swap_kib,pss_kib,private_kib,sessoes,eventos,pedidos,aprovados,negados,trocas_recolher,daemon_rss_kib,daemon_anon_kib,mem_available_kib,swap_free_kib" >"$csv"
sample() { # elapsed seconds
  kill -0 "$widget_pid" 2>/dev/null || { echo "o widget morreu durante a corrida" >&2; tail -5 "$work/widget.err" >&2; exit 1; }
  read -r rss pss priv _ anon < <(perf_mem "$widget_pid")
  swap=$(awk '/^Swap:/ {s=$2} END {print s+0}' "/proc/$widget_pid/smaps_rollup")
  read -r drss _ _ _ danon < <(perf_mem "$dpid")
  read -r avail swapfree < <(awk '/^MemAvailable:/ {a=$2} /^SwapFree:/ {f=$2} END {print a+0, f+0}' /proc/meminfo)
  awk -v t="$1" -v r="$rss" -v a="$anon" -v s="$swap" -v p="$pss" -v u="$priv" -v n="$(count_sessions)" \
    -v e="$(dstat events)" -v pe="$(dstat permissions)" -v ap="$(dstat approved)" -v de="$(dstat denied)" -v tg="$(dstat toggles)" \
    -v dr="$drss" -v da="$danon" -v m="$avail" -v f="$swapfree" \
    'BEGIN {printf "%.2f,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d\n", t / 60, r, a, s, a + s, p, u, n, e, pe, ap, de, tg, dr, da, m, f}' >>"$csv"
  if [ -n "$smaps" ]; then
    python3 -I "$HERE/smaps-groups.py" --pid "$widget_pid" --once --port "$port" --token-file "$tokenfile" --out "$csv.smaps.csv" >/dev/null || true
  fi
}

total=$(awk -v m="$minutes" 'BEGIN {printf "%d", m * 60}')
step=$(awk -v m="$interval" 'BEGIN {printf "%d", m * 60}')
start=$(date +%s) next=0
# The first sample waits for the 4 sessions to exist, so minute 0 already has them.
while [ "$(count_sessions)" -lt 4 ] && [ $(($(date +%s) - start)) -lt 60 ]; do sleep 1; done
start=$(date +%s)
while :; do
  t=$(($(date +%s) - start))
  if [ "$t" -ge "$next" ]; then sample "$t"; next=$((next + step)); fi
  [ "$t" -ge "$total" ] && break
  kill -0 "$driver_pid" 2>/dev/null || [ "$mode" = idle ] || { echo "o driver morreu" >&2; cat "$work/driver.out" >&2; exit 1; }
  sleep 5
done
echo "modo: $mode; widget: $widget; wrap: ${wrap:-nenhum}"
echo "renderer (linha do log): $(sed -n 's/^sentinel-widget: renderer=//p' "$work/widget.err" | head -1)"
[ -n "$notifier" ] && echo "notificações: dunst no barramento privado; histórico do dunst: $(env "${xdg[@]}" dunstctl count history 2>/dev/null || echo n/d)"
echo "stats do driver: $(cat "$work/stats.json" 2>/dev/null || echo n/d)"
echo "csv: $csv"
"$HERE/growth-report.sh" "$csv"
