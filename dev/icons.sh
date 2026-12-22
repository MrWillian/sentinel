#!/bin/sh
# Regenerates the icon files derived from docs/assets/icone-sentinel*.svg: the copies the
# binaries embed and the PNGs. Needs only Docker on the host.
# widget/assets/sentinel-symbolic.svg is not generated: it is the mono drawing with the three
# stroked arcs turned into filled shapes, because GTK fills every path of a symbolic icon.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
IMAGE=sentinel-icons:bookworm
docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -q -t "$IMAGE" - >&2 <<'DOCKERFILE'
FROM debian:12
RUN apt-get update && apt-get install -y --no-install-recommends librsvg2-bin && rm -rf /var/lib/apt/lists/*
DOCKERFILE
docker run --rm -u "$(id -u):$(id -g)" -v "$ROOT":/work -w /work "$IMAGE" sh -euc '
  cp docs/assets/icone-sentinel.svg widget/assets/sentinel.svg
  cp docs/assets/icone-sentinel-pequeno.svg widget/assets/sentinel-small.svg
  rsvg-convert -w 128 -h 128 docs/assets/icone-sentinel.svg -o docs/assets/icone-sentinel-128.png
  cp docs/assets/icone-sentinel-128.png widget/assets/sentinel-128.png
  # The collapsed pill draws the icon at 32 px; 64 px keeps it sharp at scale 2.
  rsvg-convert -w 64 -h 64 docs/assets/icone-sentinel-pequeno.svg -o widget/assets/sentinel-small-64.png
'
