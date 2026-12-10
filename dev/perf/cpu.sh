#!/usr/bin/env bash
# CPU of the widget: percent of one core, from utime+stime of /proc/<pid>/stat. It starts a daemon
# on temporary XDG dirs, opens the widget connected to it with no session, and measures it idle;
# then it collapses and expands the widget with real clicks (XTest) and measures that.
#
# usage: dev/perf/cpu.sh <widget> [--idle 300] [--animation 60] [--collapse-at 271,33]
# --collapse-at is the collapse button of the 340x620 window, in window pixels (scale 1).
# The pointer of $DISPLAY moves: do not run it while someone is using the screen.
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=lib.sh
. "$HERE/lib.sh"

widget="" idle=300 anim=60 at=271,33
while [ $# -gt 0 ]; do
  case $1 in
    --idle) idle=$2; shift 2 ;;
    --animation) anim=$2; shift 2 ;;
    --collapse-at) at=$2; shift 2 ;;
    -*) echo "opção desconhecida: $1" >&2; exit 2 ;;
    *) widget=$1; shift ;;
  esac
done
[ -x "$widget" ] || { echo "uso: cpu.sh <widget>" >&2; exit 2; }
sentinel=$(dirname "$widget")/sentinel

work=$(mktemp -d)
daemon_pid="" pid=""
cleanup() {
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  [ -n "$daemon_pid" ] && kill "$daemon_pid" 2>/dev/null || true
  wait 2>/dev/null || true
  perf_bus_stop
  rm -rf "$work"
}
trap cleanup EXIT
port=$(perf_free_port)
perf_sandbox "$work/sb" "$port"
perf_bus_start "$work/bus"
xdg=(XDG_CONFIG_HOME="$work/sb/config" XDG_STATE_HOME="$work/sb/state" "${PERF_BUS_ENV[@]}")
env "${xdg[@]}" "$sentinel" daemon >"$work/daemon.log" 2>&1 &
daemon_pid=$!
sleep 1
env "${xdg[@]}" "$widget" >"$work/out" 2>"$work/err" &
pid=$!
perf_wait_mapped "$pid" 30 || { echo "a janela não mapeou" >&2; cat "$work/err" >&2; exit 1; }
sleep 30 # settle, as measure.sh does
grep '^sentinel-widget:' "$work/err"

ticks() { awk '{sub(/^.*\) /, ""); print $12 + $13}' "/proc/$pid/stat"; }
hz=$(getconf CLK_TCK)
report() { # label ticks-before ticks-after seconds
  awk -v l="$1" -v a="$2" -v b="$3" -v s="$4" -v hz="$hz" 'BEGIN {printf "%s: %.2f%% de um núcleo (%.2f s de CPU em %.1f s)\n", l, (b - a) / hz / s * 100, (b - a) / hz, s}'
}
now() { date +%s.%N; }

t0=$(now) c0=$(ticks)
sleep "$idle"
c1=$(ticks) t1=$(now)
report "ocioso" "$c0" "$c1" "$(awk -v a="$t0" -v b="$t1" 'BEGIN {print b - a}')"

[ "$anim" -gt 0 ] || exit 0
# click <window-x> <window-y>: left click inside the widget's window.
click() {
  local id
  read -r id _ < <(perf_find_window "$pid")
  read -r wx wy < <(xwininfo -id "$id" | awk '/Absolute upper-left X/ {x=$NF} /Absolute upper-left Y/ {y=$NF} END {print x, y}')
  python3 - "$((wx + $1))" "$((wy + $2))" <<'PY'
import ctypes, sys, time
x11, xtst = ctypes.CDLL("libX11.so.6"), ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
d = ctypes.c_void_p(x11.XOpenDisplay(None))
xtst.XTestFakeMotionEvent(d, -1, int(sys.argv[1]), int(sys.argv[2]), 0)
x11.XSync(d, 0); time.sleep(0.05)
for press in (1, 0):
    xtst.XTestFakeButtonEvent(d, 1, press, 0)
    x11.XSync(d, 0); time.sleep(0.05)
x11.XCloseDisplay(d)
PY
}
size() { perf_find_window "$pid" | awk '{print $2}'; }
toggles=0 missed=0
t0=$(now) c0=$(ticks) end=$(($(date +%s) + anim))
while [ "$(date +%s)" -lt "$end" ]; do
  before=$(size)
  case $before in
    34[0-9]x6[0-9][0-9]) click "${at%,*}" "${at#*,}" ;;
    *) click "$((${before%x*} / 2))" "$((${before#*x} / 2))" ;;
  esac
  sleep 1.5
  if [ "$(size)" = "$before" ]; then missed=$((missed + 1)); else toggles=$((toggles + 1)); fi
done
c1=$(ticks) t1=$(now)
report "animação (recolher e expandir)" "$c0" "$c1" "$(awk -v a="$t0" -v b="$t1" 'BEGIN {print b - a}')"
echo "trocas de tamanho: $toggles; cliques sem efeito: $missed"
