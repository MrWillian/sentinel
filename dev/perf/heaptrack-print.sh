#!/usr/bin/env bash
# Prints a heaptrack file inside the noble-ht image (same libraries and binary paths as the run, so
# symbols resolve). It runs in the directory of the file: relative outputs (-F, -M) land there.
# usage: heaptrack-print.sh <widget-dir> <file.gz> [heaptrack_print args...]
#   e.g. heaptrack-print.sh target/noble/release target/perf/ht.gz -l 1 -n 8 -s 12 -F out.folded
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
bindir=$(readlink -f "$1"); file=$(readlink -f "$2"); shift 2
docker run --rm -u "$(id -u):$(id -g)" -v "$bindir":/perf-bin:ro -v "$(dirname "$file")":/data -w /data \
  -v /usr/share/fonts:/usr/share/fonts:ro -v /etc/fonts:/etc/fonts:ro \
  sentinel-perf:noble-ht heaptrack_print "/data/$(basename "$file")" "$@"
