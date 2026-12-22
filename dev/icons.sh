#!/bin/sh
# Regenerates the icon files derived from docs/assets/icone-sentinel*.svg: the PNGs and the
# copies the binaries embed. Needs only Docker on the host.
#   dev/icons.sh          rewrites the derived files
#   dev/icons.sh --check  rewrites nothing and fails when a derived file is out of date (CI)
# widget/assets/sentinel-symbolic.svg is not generated: it is the mono drawing with the three
# stroked arcs turned into filled shapes, because GTK fills every path of a symbolic icon.
# --check proves it still draws the same as the mono file. The librsvg of the pinned image
# renders the PNGs; the committed PNG is the one that counts.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
MODE=${1:-write}
IMAGE=sentinel-icons:bookworm-2
docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -q -t "$IMAGE" - >&2 <<'DOCKERFILE'
FROM debian:12
RUN apt-get update && apt-get install -y --no-install-recommends librsvg2-bin imagemagick && rm -rf /var/lib/apt/lists/*
DOCKERFILE
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT
chmod 777 "$OUT"
docker run --rm -u "$(id -u):$(id -g)" -v "$ROOT":/work:ro -v "$OUT":/out -w /work "$IMAGE" sh -euc '
  mkdir -p /out/docs/assets /out/widget/assets
  cp docs/assets/icone-sentinel.svg /out/widget/assets/sentinel.svg
  cp docs/assets/icone-sentinel-pequeno.svg /out/widget/assets/sentinel-small.svg
  rsvg-convert -w 128 -h 128 docs/assets/icone-sentinel.svg -o /out/docs/assets/icone-sentinel-128.png
  cp /out/docs/assets/icone-sentinel-128.png /out/widget/assets/sentinel-128.png
  # The collapsed pill draws the icon at 32 px; 64 px keeps it sharp at scale 2.
  rsvg-convert -w 64 -h 64 docs/assets/icone-sentinel-pequeno.svg -o /out/widget/assets/sentinel-small-64.png
  # The symbolic file must paint what the mono file paints.
  rsvg-convert -w 256 -h 256 widget/assets/sentinel-symbolic.svg -o /tmp/sym.png
  rsvg-convert -w 256 -h 256 docs/assets/icone-sentinel-mono.svg -o /tmp/mono.png
  [ "$(compare -metric AE -fuzz 15% /tmp/sym.png /tmp/mono.png null: 2>&1)" = 0 ] ||
    { echo "sentinel-symbolic.svg não desenha o mesmo que icone-sentinel-mono.svg" >&2; exit 1; }
'
status=0
for f in docs/assets/icone-sentinel-128.png widget/assets/sentinel.svg widget/assets/sentinel-small.svg \
  widget/assets/sentinel-128.png widget/assets/sentinel-small-64.png; do
  if [ "$MODE" = --check ]; then
    cmp -s "$OUT/$f" "$ROOT/$f" || { echo "desatualizado: $f (rode dev/icons.sh)" >&2; status=1; }
  else
    cp "$OUT/$f" "$ROOT/$f"
  fi
done
exit $status
