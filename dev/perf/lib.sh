#!/usr/bin/env bash
# Helpers shared by measure.sh and soak.sh. Sourced, never run.
# Everything reads /proc: no extra tool is required except xdotool (optional) to see the window map.

# Prints "rss_kib pss_kib private_kib shared_kib anon_kib" of a pid (smaps_rollup + ps).
perf_mem() {
  local pid=$1 rss
  rss=$(ps -o rss= -p "$pid" | tr -d ' ')
  awk -v rss="${rss:-0}" '
    /^Pss:/ {pss=$2}
    /^Private_(Clean|Dirty):/ {priv+=$2}
    /^Shared_(Clean|Dirty):/ {shr+=$2}
    /^Anonymous:/ {anon=$2}
    END {printf "%d %d %d %d %d\n", rss, pss, priv, shr, anon}
  ' "/proc/$pid/smaps_rollup"
}

# perf_smaps <pid> <exe-basename>: lines "class<TAB>name<TAB>rss_kib<TAB>mappings", biggest first.
# Classes: heap, anonimo, GTK, Mesa/driver, binario, outro.
perf_smaps() {
  awk -v exe="$2" '
    function cls(path) {
      if (path == "[heap]") return "heap"
      if (path == "") return "anonimo"
      if (path ~ /^\[/) return "outro"
      n = path; sub(/.*\//, "", n)
      if (n == exe) return "binario"
      if (path ~ /nvidia|mesa|\/dri\/|llvmpipe|libLLVM|libGL|libEGL|libgallium|libvulkan|libdrm|swrast|libgbm|libwayland-egl|libxcb-dri|libglapi/) return "Mesa/driver"
      if (n ~ /^(libgtk|libadwaita|libgdk|libgsk|libglib|libgobject|libgio|libgmodule|libpango|libcairo|libharfbuzz|libgraphene|libepoxy|libfontconfig|libfreetype|libfribidi|libX11|libxcb|libXi|libXext|libXrender|libXcursor|libXfixes|libXrandr|libXinerama|libXdamage|libXcomposite|libpixman|libpng|libjpeg|libtiff|libgdk_pixbuf|libcairo|librsvg|libatk|libat-spi|libdbus|libdconf|libjson|libsoup|libappstream|libxml2|libicu|libstdc|libz|libffi|libpcre|libmount|libselinux|libsystemd|libcap|libexpat)/) return "GTK"
      return "outro"
    }
    /^[0-9a-f]+-[0-9a-f]+ / {
      path = ""; if (NF >= 6) { path = $6; for (i = 7; i <= NF; i++) path = path " " $i }
      sub(/ \(deleted\)$/, "", path)
      cur = path; next
    }
    /^Rss:/ {
      c = cls(cur); name = (cur == "" ? "[anon]" : cur)
      key = c "\t" name; rss[key] += $2; cnt[key]++
    }
    END { for (k in rss) printf "%s\t%d\t%d\n", k, rss[k], cnt[k] }
  ' "/proc/$1/smaps" | sort -t$'\t' -k3,3nr
}

# perf_find_window <pid>: prints "<id> <W>x<H>" of the first viewable X window of the pid, or
# nothing. Uses xdotool when present, else xwininfo + xprop (_NET_WM_PID), which every X session
# with x11-utils has (XWayland included).
perf_find_window() {
  local pid=$1 id g
  if command -v xdotool >/dev/null 2>&1; then
    for id in $(xdotool search --onlyvisible --pid "$pid" 2>/dev/null); do
      g=$(xdotool getwindowgeometry "$id" 2>/dev/null | sed -n 's/.*Geometry: //p')
      echo "$id ${g:-n/d}"
      return 0
    done
    return 1
  fi
  command -v xwininfo >/dev/null 2>&1 && command -v xprop >/dev/null 2>&1 || return 1
  for id in $(xwininfo -root -tree 2>/dev/null | grep -oE '^ +0x[0-9a-f]+' | tr -d ' '); do
    [ "$(xprop -id "$id" _NET_WM_PID 2>/dev/null | sed -n 's/.*= *//p')" = "$pid" ] || continue
    xwininfo -id "$id" 2>/dev/null | grep -q 'Map State: IsViewable' || continue
    g=$(xwininfo -id "$id" 2>/dev/null | awk '/^  Width:/ {w=$2} /^  Height:/ {h=$2} END {if (w) print w "x" h}')
    echo "$id ${g:-n/d}"
    return 0
  done
  return 1
}

# perf_wait_mapped <pid> <timeout-secs>: waits for a visible X window of the pid. Without any
# way to see windows it waits a fixed 5 s and says so on stderr.
perf_wait_mapped() {
  local pid=$1 limit=$2 i
  if ! command -v xdotool >/dev/null 2>&1 && ! { command -v xwininfo >/dev/null 2>&1 && command -v xprop >/dev/null 2>&1; }; then
    echo "aviso: sem xdotool nem xwininfo/xprop; assumindo a janela mapeada após 5 s" >&2
    sleep 5
    return 0
  fi
  for ((i = 0; i < limit * 5; i++)); do
    kill -0 "$pid" 2>/dev/null || return 1
    [ -n "$(perf_find_window "$pid")" ] && return 0
    sleep 0.2
  done
  return 1
}

# perf_monitors: the scale of each monitor as GNOME reports it ("DP-1=1.0 HDMI-1=1.0"), plus
# Xft.dpi; "n/d" outside GNOME. Compared between samples to see a scale or monitor change.
perf_monitors() {
  local m dpi
  m=$(gdbus call --session --dest org.gnome.Mutter.DisplayConfig --object-path /org/gnome/Mutter/DisplayConfig \
    --method org.gnome.Mutter.DisplayConfig.GetCurrentState 2>/dev/null | python3 -c '
import re, sys
t = sys.stdin.read()
out = [f"{m.group(6)}@{m.group(1)},{m.group(2)}={m.group(3)}" for m in re.finditer(
    r"\((-?\d+), (-?\d+), ([\d.]+), (?:uint32 )?(\d+), (true|false), \[\(\x27([^\x27]+)\x27", t)]
print(" ".join(sorted(out)))' 2>/dev/null)
  dpi=$(xrdb -query 2>/dev/null | sed -n 's/^Xft.dpi:[[:space:]]*//p')
  echo "${m:-n/d} Xft.dpi=${dpi:-n/d}"
}

# perf_free_port: a TCP port nothing listens on.
perf_free_port() {
  python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'
}

# perf_sandbox <dir> <port>: XDG dirs for a widget or daemon that never touch the owner's files.
# Only gtk-4.0 and fontconfig (theme and fonts) are copied from the real config dir, and they
# are copies, so nothing the process writes reaches the real config.
perf_sandbox() {
  local dir=$1 port=$2 real d
  mkdir -p "$dir/config/sentinel" "$dir/state"
  printf '{"port": %s}\n' "$port" >"$dir/config/sentinel/config.json"
  real=${XDG_CONFIG_HOME:-$HOME/.config}
  for d in gtk-4.0 fontconfig; do
    [ -d "$real/$d" ] && cp -rL "$real/$d" "$dir/config/$d" 2>/dev/null || true
  done
}

# perf_stats <values...>: prints "median min max" (integers).
perf_stats() {
  printf '%s\n' "$@" | sort -n | awk '
    {v[NR] = $1}
    END {
      m = (NR % 2) ? v[(NR + 1) / 2] : (v[NR / 2] + v[NR / 2 + 1]) / 2
      printf "%d %d %d\n", m, v[1], v[NR]
    }'
}

# perf_bus_start <dir>: a private session bus, so a measured widget never meets the owner's
# bus (the same application id would hand the launch to an already open widget, and the
# daemon would raise real notifications). Sets PERF_BUS_ENV (env assignments for `env`) and
# PERF_BUS_PID. Without dbus-daemon the bus is cut off instead (what GTK sees in the container).
perf_bus_start() {
  local dir=$1 out
  mkdir -p "$dir/run"
  PERF_BUS_PID=""
  if command -v dbus-daemon >/dev/null 2>&1 &&
    out=$(dbus-daemon --session --fork --print-address=1 --print-pid=1 --address="unix:tmpdir=$dir" 2>/dev/null); then
    PERF_BUS_PID=$(printf '%s\n' "$out" | sed -n 2p)
    PERF_BUS_ENV=(DBUS_SESSION_BUS_ADDRESS="$(printf '%s\n' "$out" | sed -n 1p)" XDG_RUNTIME_DIR="$dir/run")
  else
    echo "aviso: dbus-daemon ausente; o processo roda sem barramento de sessão" >&2
    PERF_BUS_ENV=(DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent XDG_RUNTIME_DIR="$dir/run")
  fi
}

perf_bus_stop() {
  [ -n "${PERF_BUS_PID:-}" ] && kill "$PERF_BUS_PID" 2>/dev/null || true
}
