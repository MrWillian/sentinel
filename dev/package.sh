#!/bin/sh
# Builds the release package in dist/ with the image of dev/Dockerfile (PROD-01 to PROD-04):
# dist/sentinel-vX.Y.Z-x86_64-linux.tar.gz and dist/SHA256SUMS. CI and local tests use this.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
MUSL=x86_64-unknown-linux-musl
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
TARBALL=sentinel-v$VERSION-x86_64-linux.tar.gz

fail() { echo "FALHOU $*" >&2; exit 1; }

# `sentinel` is static; the widget links the host's GTK, so it stays a glibc build.
dev/cargo build --release --locked -p sentinel --target "$MUSL"
dev/cargo build --release --locked -p sentinel-widget
echo "ok build locked na imagem de dev/Dockerfile"

rm -rf dist
mkdir -p dist/pack
cp "target/$MUSL/release/sentinel" target/release/sentinel-widget dist/pack/
tar -C dist/pack --owner=0 --group=0 --numeric-owner -czf "dist/$TARBALL" sentinel sentinel-widget
(cd dist && sha256sum "$TARBALL" > SHA256SUMS)
rm -rf dist/pack

# Everything below checks what was packed, not the build tree.
CHECK=$(mktemp -d)
trap 'rm -rf "$CHECK"' EXIT
tar -C "$CHECK" -xzf "dist/$TARBALL"
[ "$(tar -tzf "dist/$TARBALL" | sort | tr '\n' ' ')" = "sentinel sentinel-widget " ] ||
  fail "o tarball não tem exatamente os dois binários"
(cd dist && sha256sum -c --status SHA256SUMS) || fail "SHA256SUMS não confere"
[ "$("$CHECK/sentinel" --version)" = "sentinel $VERSION" ] || fail "versão do sentinel"
echo "ok tarball e SHA256SUMS"

IMAGE=$(sed -n 's/^IMAGE=//p' dev/cargo)
objdump_in_image() {
  docker run --rm -v "$CHECK":/pack:ro "$IMAGE" objdump "$@"
}
headers=$(objdump_in_image -p /pack/sentinel)
case $headers in
  *NEEDED* | *INTERP*) fail "sentinel não é estático" ;;
esac
echo "ok sentinel estatico"

glibc=$(objdump_in_image -T /pack/sentinel-widget | grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -Vu | tail -n 1)
[ -n "$glibc" ] || fail "não li a versão de glibc do widget"
[ "$(printf '%s\n2.34\n' "$glibc" | sort -V | tail -n 1)" = 2.34 ] || fail "widget exige glibc $glibc"
echo "ok widget exige glibc $glibc (piso 2.34)"
echo "pacote: dist/$TARBALL"
