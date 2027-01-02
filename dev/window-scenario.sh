#!/bin/sh
# Drives the widget with a synthetic pointer under Mutter (AD-075): the pill drags with the
# pin on, the position survives SIGKILL, an expanding window stays in the work area and the
# pill returns to where it was. Run by dev/window-tests.sh, on its Xvfb (1280x1024).
#   sh dev/window-scenario.sh <sentinel-widget binary>
set -u
BIN=$1

TMP=$(mktemp -d)
export HOME="$TMP/home" XDG_RUNTIME_DIR="$TMP/run" GDK_BACKEND=x11 NO_AT_BRIDGE=1
STATE="$HOME/.local/state/sentinel"
mkdir -p "$STATE" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
eval "$(dbus-launch --sh-syntax)"
WM= PANEL= PID= WID= failures=0
trap 'kill $PID $PANEL $WM $DBUS_SESSION_BUS_PID 2>/dev/null; rm -rf "$TMP"' EXIT

mutter --x11 --replace >"$TMP/mutter.log" 2>&1 &
WM=$!
sleep 3
# A panel of 32 px on top and 48 px below, so the work area is smaller than the screen.
xmessage -geometry 100x20+600+0 panel >/dev/null 2>&1 &
PANEL=$!
sleep 1
xprop -id "$(xdotool search --name xmessage | tail -1)" -f _NET_WM_STRUT 32c \
  -set _NET_WM_STRUT "0, 0, 32, 48"
sleep 1
AREA_W=1280 AREA_TOP=32 AREA_BOTTOM=976
xprop -root _NET_WORKAREA | grep -q "= 0, 32, 1280, 944," ||
  { echo "FALHOU área útil inesperada: $(xprop -root _NET_WORKAREA)" >&2; exit 1; }

ok() { echo "ok $1"; }
bad() { echo "FALHOU $1" >&2; failures=$((failures + 1)); }
check() { # name, actual, expected
  if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: $2, esperado $3"; fi
}
geometry() { # sets x y w h
  eval "$(xwininfo -id "$WID" | awk '
    /Absolute upper-left X/ {print "x=" $NF} /Absolute upper-left Y/ {print "y=" $NF}
    /Width:/ {print "w=" $NF} /Height:/ {print "h=" $NF}')"
}
start() { # x y collapsed pinned
  echo "{\"x\":$1,\"y\":$2,\"collapsed\":$3,\"pinned\":$4}" >"$STATE/widget.json"
  rm -f "$STATE/widget-size.json"
  reopen
}
reopen() {
  "$BIN" >"$TMP/widget.out" 2>&1 &
  PID=$!
  WID=
  tries=0
  while [ -z "$WID" ] && [ "$tries" -lt 50 ]; do
    sleep 0.2
    WID=$(xdotool search --onlyvisible --name '^Sentinel$' 2>/dev/null | tail -1)
    tries=$((tries + 1))
  done
  [ -n "$WID" ] || { cat "$TMP/widget.out" >&2; echo "FALHOU o widget não abriu" >&2; exit 1; }
  sleep 2
}
stop() { # signal
  kill "-$1" "$PID"
  wait "$PID" 2>/dev/null
  sleep 1
}
click() { # dx dy button, from the window's corner, on a point that is on the screen
  geometry
  cx=$((x + $1)) cy=$((y + $2))
  [ "$cx" -gt 1277 ] && cx=1277
  [ "$cy" -gt 1021 ] && cy=1021
  xdotool mousemove "$cx" "$cy"
  sleep 0.3
  xdotool click "${3:-1}"
  sleep 1.5
}
drag() { # dx dy to_x to_y
  geometry
  sx=$((x + $1)) sy=$((y + $2))
  xdotool mousemove "$sx" "$sy"
  sleep 0.3
  xdotool mousedown 1
  sleep 0.2
  for i in 1 2 3 4 5 6 7 8 9 10; do
    xdotool mousemove $((sx + ($3 - sx) * i / 10)) $((sy + ($4 - sy) * i / 10))
    sleep 0.04
  done
  sleep 0.2
  xdotool mouseup 1
  sleep 1
}
saved() { cat "$STATE/widget.json"; }
above() { xprop -id "$WID" _NET_WM_STATE | grep -q ABOVE && echo yes || echo no; }
mode() { geometry; if [ "$w" -ge 340 ]; then echo expanded; else echo pill; fi; }
inside() {
  geometry
  if [ "$x" -ge 0 ] && [ "$y" -ge "$AREA_TOP" ] && [ $((x + w)) -le "$AREA_W" ] &&
    [ $((y + h)) -le "$AREA_BOTTOM" ]; then echo yes; else echo "no ($x,$y ${w}x$h)"; fi
}
# The collapse button of the 340 px header.
collapse() { click 278 30; }

# Drag with the pin on: it moves, does not expand, stays on top and survives SIGKILL.
start 500 400 true true
drag 20 17 220 217
check "arraste move a pílula fixada" "$(geometry; echo "$x,$y")" 200,200
check "arraste não expande" "$(mode)" pill
check "sempre por cima depois do arraste" "$(above)" yes
stop KILL
check "posição gravada sem fechar" "$(saved)" '{"x":200,"y":200,"collapsed":true,"pinned":true}'
reopen
check "posição volta depois de SIGKILL" "$(geometry; echo "$x,$y")" 200,200
click 20 17 3
check "botão direito não expande" "$(mode)" pill
xdotool key Escape
sleep 0.5
click 20 17
check "um clique expande" "$(mode)" expanded
stop TERM

# Reopening where the manager opens the window anyway: one position, never written again.
start 0 32 true true
written=$(stat -c %y "$STATE/widget.json")
sleep 2
check "já no lugar: não se move" "$(geometry; echo "$x,$y")" 0,32
check "já no lugar: não regrava" "$(stat -c %y "$STATE/widget.json")" "$written"
stop TERM

# Each corner, three cycles, pin on and off: the expanded window is whole inside the work area and
# the pill returns to one point. Mutter does not let a client put its window partly off the screen,
# so a pill the drag left that way returns flush to the same corner and stays there (AD-075).
# "interior" fits as a pill but not expanded: it returns to its exact point.
for pinned in true false; do
  for corner in "0 0 superior-esquerdo" "1279 0 superior-direito" \
    "0 1023 inferior-esquerdo" "1279 1023 inferior-direito" "1020 877 interior"; do
    # shellcheck disable=SC2086
    set -- $corner
    name="$3, alfinete=$pinned"
    start 500 400 true "$pinned"
    drag 20 17 "$1" "$2"
    geometry
    # Where the pill returns: its own point, pulled whole into the work area.
    rx=$x ry=$y
    [ "$rx" -gt $((AREA_W - w)) ] && rx=$((AREA_W - w))
    [ "$ry" -gt $((AREA_BOTTOM - h)) ] && ry=$((AREA_BOTTOM - h))
    [ "$ry" -lt "$AREA_TOP" ] && ry=$AREA_TOP
    from="$rx,$ry"
    [ "$3" != interior ] || check "$name: estava inteira visível" "$x,$y" "$from"
    for cycle in 1 2 3; do
      click 20 17
      check "$name, ciclo $cycle: expande" "$(mode)" expanded
      check "$name, ciclo $cycle: dentro da área útil" "$(inside)" yes
      geometry
      check "$name, ciclo $cycle: expandida gravada onde está" "$(saved)" \
        "{\"x\":$x,\"y\":$y,\"collapsed\":false,\"pinned\":$pinned}"
      collapse
      check "$name, ciclo $cycle: recolhe" "$(mode)" pill
      check "$name, ciclo $cycle: volta ao ponto" "$(geometry; echo "$x,$y")" "$from"
      check "$name, ciclo $cycle: gravado no ponto" "$(saved)" \
        "{\"x\":${from%,*},\"y\":${from#*,},\"collapsed\":true,\"pinned\":$pinned}"
    done
    stop TERM
  done
done

# Moved while expanded: the pill stays with the window.
start 500 400 true false
drag 20 17 1279 1023
click 20 17
drag 100 20 400 220
geometry
moved="$x,$y"
collapse
check "movida expandida: não volta" "$(geometry; echo "$x,$y")" "$moved"
stop TERM

# Resized while expanded: the same.
start 500 400 true false
drag 20 17 1279 1023
click 20 17
geometry
at="$x,$y" height=$h
drag 170 $((h - 3)) $((x + 170)) $((y + h - 103))
geometry
[ "$h" -lt "$height" ] || bad "a borda não redimensionou ($h)"
collapse
check "redimensionada expandida: não volta" "$(geometry; echo "$x,$y")" "$at"
stop TERM

[ "$failures" = 0 ] || { echo "window-scenario: $failures falha(s)" >&2; exit 1; }
echo "window-scenario: tudo passou"
