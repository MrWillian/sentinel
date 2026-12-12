#!/usr/bin/env bash
# Runs measure.sh inside a container with no GPU: a virtual X server (Xvfb) and software
# rendering, limited to 2 CPUs and 4 GB. Prints the measure.sh table twice, with the default
# renderer (GL over llvmpipe, which maps libLLVM) and with GSK_RENDERER=cairo; with --renderer
# in the args it runs only that one. The numbers are the no-GPU path: the llvmpipe GL path is
# a case of its own and does not represent a desktop or a laptop with an integrated GPU.
#
# usage: dev/perf/container.sh <binary> [measure.sh args...]       e.g. --runs 1
#        dev/perf/container.sh --soak <widget> [soak.sh args...]     e.g. --minutes 120 --interval 5
#        dev/perf/container.sh --growth <widget> --mode idle|real --minutes 120   growth.sh (LEVE-12)
#        PERF_IMAGE=noble dev/perf/container.sh --build            release binaries in target/noble
# PERF_IMAGE picks the libraries: `bookworm` (default, GTK 4.8.3) or `noble` (Dockerfile.noble,
# the owner's GTK 4.14.5 and libadwaita 1.5). In noble the table is printed once, with whatever
# renderer the binary picks: the widget chooses its own, and its log line says which.
# Only the binary's directory is mounted (read-only), so binaries built in other worktrees work.
# tests/fixtures is mounted for the fake sessions, and --soak mounts target/perf too, where the
# CSV is written; `sentinel` is taken from the binary's directory.
# PERF_MEMORY is the container's memory limit (default 4g); `none` runs without one.
# A binary killed by the 4 GB limit is reported as such (WPF-21); a window that does not open
# in Xvfb prints the binary's stderr (WPF-20).
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
flavor=${PERF_IMAGE:-bookworm}
case $flavor in
  bookworm)
    base=sentinel-dev:1.95-gtk
    image=sentinel-perf:1.95-gtk
    if ! docker image inspect "$base" >/dev/null 2>&1; then
      docker build -q -t "$base" -f "$ROOT/dev/Dockerfile" "$ROOT/dev" >&2
    fi
    if ! docker image inspect "$image" >/dev/null 2>&1; then
      docker build -q -t "$image" -f "$HERE/Dockerfile" "$HERE" >&2
    fi
    ;;
  noble)
    image=sentinel-perf:noble
    if ! docker image inspect "$image" >/dev/null 2>&1; then
      docker build -q -t "$image" -f "$HERE/Dockerfile.noble" "$HERE" >&2
    fi
    ;;
  noble-ht)
    # noble plus heaptrack (Dockerfile.heaptrack): the same libraries, for --growth --wrap "heaptrack ...".
    if ! docker image inspect sentinel-perf:noble >/dev/null 2>&1; then
      docker build -q -t sentinel-perf:noble -f "$HERE/Dockerfile.noble" "$HERE" >&2
    fi
    image=sentinel-perf:noble-ht
    if ! docker image inspect "$image" >/dev/null 2>&1; then
      docker build -q -t "$image" -f "$HERE/Dockerfile.heaptrack" "$HERE" >&2
    fi
    ;;
  *) echo "PERF_IMAGE desconhecida: $flavor (bookworm, noble ou noble-ht)" >&2; exit 2 ;;
esac

if [ "${1:-}" = --build ]; then
  [ "$flavor" = noble ] || { echo "--build é da imagem noble; a bookworm usa dev/cargo" >&2; exit 2; }
  exec docker run --rm -u "$(id -u):$(id -g)" -v "$ROOT":/work -w /work \
    -e CARGO_HOME=/work/.cargo -e CARGO_TARGET_DIR=/work/target/noble "$image" \
    cargo build --release -p sentinel -p sentinel-widget
fi

# noble also gets the fonts of the host, read-only: how many fontconfig knows weighs on the
# widget's memory, and the numbers are compared with the desktop's.
mounts=()
if [ "$flavor" != bookworm ]; then
  for dir in /usr/share/fonts /etc/fonts /var/cache/fontconfig; do
    [ -d "$dir" ] && mounts+=(-v "$dir":"$dir":ro)
  done
fi

mode=measure
if [ "${1:-}" = --soak ]; then mode=soak; shift; fi
if [ "${1:-}" = --growth ]; then mode=growth; shift; fi
[ $# -ge 1 ] && [ -x "$1" ] || { echo "uso: container.sh [--soak] <binário> [args do script]" >&2; exit 2; }
bin=$(readlink -f "$1"); shift
mounts+=(-v "$(dirname "$bin")":/perf-bin:ro -v "$HERE":/repo/dev/perf:ro
  -v "$ROOT/tests/fixtures":/repo/tests/fixtures:ro)
if [ "$mode" = soak ] || [ "$mode" = growth ]; then
  mkdir -p "$ROOT/target/perf" # else docker creates it owned by root
  mounts+=(-v "$ROOT/target/perf":/repo/target/perf)
fi

limit=(--memory "${PERF_MEMORY:-4g}")
[ "${PERF_MEMORY:-}" = none ] && limit=()
name=sentinel-perf-$$
rc=0
# passwd/group (read-only): dbus-daemon needs a name for the calling uid, as in dev/cargo.
docker run --name "$name" --cpus 2 "${limit[@]}" -u "$(id -u):$(id -g)" \
  -v /etc/passwd:/etc/passwd:ro -v /etc/group:/etc/group:ro \
  "${mounts[@]}" \
  -e HOME=/tmp/home -e MODE="$mode" -e FLAVOR="$flavor" "$image" bash -c '
    mkdir -p /tmp/home
    if [ "$FLAVOR" != bookworm ]; then
      # perf_sandbox copies gtk-4.0 into the sandbox of every run: the font and themes of the desktop.
      mkdir -p /tmp/home/.config/gtk-4.0
      printf "[Settings]\ngtk-font-name=Ubuntu Sans 11\ngtk-icon-theme-name=Yaru-bark-dark\n" > /tmp/home/.config/gtk-4.0/settings.ini
    fi
    Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
    for _ in $(seq 50); do [ -e /tmp/.X11-unix/X99 ] && break; sleep 0.1; done
    b="/perf-bin/$(basename "$1")"; shift
    export DISPLAY=:99
    perf=/repo/dev/perf
    if [ "$MODE" = soak ]; then
      "$perf/soak.sh" "$b" "$@"
    elif [ "$MODE" = growth ]; then
      "$perf/growth.sh" "$b" "$@"
    else
      case "$FLAVOR $* " in
        noble* | *" --renderer "*) "$perf/measure.sh" "$b" "$@" ;;
        *)
          echo "### Contêiner sem GPU: renderer padrão"; echo
          "$perf/measure.sh" "$b" "$@"
          echo; echo "### Contêiner sem GPU: GSK_RENDERER=cairo"; echo
          "$perf/measure.sh" "$b" "$@" --renderer cairo ;;
      esac
    fi
    echo
    echo "Ressalva: medido em contêiner sem GPU. O caminho GL por llvmpipe (libLLVM) é à parte e"
    echo "não representa desktop nem notebook com GPU integrada."
  ' -- "$bin" "$@" 2> >(grep -v '^Fontconfig error' >&2) || rc=$?
oom=$(docker inspect -f '{{.State.OOMKilled}}' "$name" 2>/dev/null || echo false)
docker rm "$name" >/dev/null 2>&1 || true
if [ "$oom" = true ]; then
  echo "bloqueio: o contêiner foi morto pelo limite de 4 GB (OOM)" >&2
  exit 137
fi
exit $rc
