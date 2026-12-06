#!/usr/bin/env bash
# Runs measure.sh inside a container with no GPU: a virtual X server (Xvfb) and software
# rendering, limited to 2 CPUs and 4 GB. Prints the same table as measure.sh, so the numbers
# say what the widget costs on the no-GPU path, not on the owner's desktop.
#
# usage: dev/perf/container.sh <binary> [measure.sh args...]   e.g. --runs 1
# Only the binary's directory is mounted (read-only), so binaries built in other worktrees work.
# A binary killed by the 4 GB limit is reported as such (WPF-21); a window that does not open
# in Xvfb prints the binary's stderr (WPF-20).
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
[ $# -ge 1 ] && [ -x "$1" ] || { echo "uso: container.sh <binário> [args do measure.sh]" >&2; exit 2; }
bin=$(readlink -f "$1"); shift
base=sentinel-dev:1.95-gtk
image=sentinel-perf:1.95-gtk
if ! docker image inspect "$base" >/dev/null 2>&1; then
  docker build -q -t "$base" -f "$ROOT/dev/Dockerfile" "$ROOT/dev" >&2
fi
if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build -q -t "$image" -f "$HERE/Dockerfile" "$HERE" >&2
fi

name=sentinel-perf-$$
rc=0
# passwd/group (read-only): dbus-daemon needs a name for the calling uid, as in dev/cargo.
docker run --name "$name" --cpus 2 --memory 4g -u "$(id -u):$(id -g)" \
  -v /etc/passwd:/etc/passwd:ro -v /etc/group:/etc/group:ro \
  -v "$HERE":/perf:ro -v "$(dirname "$bin")":/perf-bin:ro \
  -e HOME=/tmp/home "$image" bash -c '
    mkdir -p /tmp/home
    Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
    for _ in $(seq 50); do [ -e /tmp/.X11-unix/X99 ] && break; sleep 0.1; done
    DISPLAY=:99 /perf/measure.sh "/perf-bin/$(basename "$1")" "${@:2}"
  ' -- "$bin" "$@" 2> >(grep -v '^Fontconfig error' >&2) || rc=$?
oom=$(docker inspect -f '{{.State.OOMKilled}}' "$name" 2>/dev/null || echo false)
docker rm "$name" >/dev/null 2>&1 || true
if [ "$oom" = true ]; then
  echo "bloqueio: o contêiner foi morto pelo limite de 4 GB (OOM)" >&2
  exit 137
fi
exit $rc
