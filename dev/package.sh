#!/bin/sh
# Builds the release package in dist/ with the image of dev/Dockerfile (PROD-01 to PROD-04):
# dist/sentinel-vX.Y.Z-x86_64-linux.tar.gz and dist/SHA256SUMS. CI and local tests use this.
#   dev/package.sh --selftest   checks the two binary checks themselves, without building
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
MUSL=x86_64-unknown-linux-musl
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
TARBALL=sentinel-v$VERSION-x86_64-linux.tar.gz

fail() { echo "FALHOU $*" >&2; exit 1; }

# `objdump -p` of a static binary names no library and no loader.
is_static() {
  # An `objdump` that printed nothing proves nothing.
  [ -n "$1" ] || return 1
  case $1 in
    *NEEDED* | *INTERP*) return 1 ;;
  esac
}

# Prints the newest glibc the `objdump -T` output on stdin asks for; fails above 2.34 or if none.
glibc_floor() {
  newest=$(grep -o 'GLIBC_[0-9.]*' | cut -d_ -f2 | sort -Vu | tail -n 1)
  echo "$newest"
  [ -n "$newest" ] && [ "$(printf '%s\n2.34\n' "$newest" | sort -V | tail -n 1)" = 2.34 ]
}

if [ "${1:-}" = --selftest ]; then
  is_static '  LOAD off 0x0' || fail "estático recusado"
  ! is_static '' || fail "saída vazia aceita"
  ! is_static '  NEEDED               libc.so.6' || fail "NEEDED aceito"
  ! is_static '  INTERP off 0x318' || fail "INTERP aceito"
  [ "$(printf 'GLIBC_2.4\nGLIBC_2.34\nGLIBC_2.2.5\n' | glibc_floor)" = 2.34 ] || fail "2.34 recusado"
  ! printf 'GLIBC_2.34\nGLIBC_2.35\n' | glibc_floor >/dev/null || fail "2.35 aceito"
  ! printf 'GLIBC_2.100\n' | glibc_floor >/dev/null || fail "2.100 aceito"
  ! printf 'sem simbolos\n' | glibc_floor >/dev/null || fail "lista vazia aceita"
  echo "ok selftest das conferências do pacote"
  exit 0
fi
# The name of the tarball and the tag check read the same version, in both manifests.
dev/check-version.sh "v$VERSION"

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
is_static "$(objdump_in_image -p /pack/sentinel)" || fail "sentinel não é estático"
echo "ok sentinel estatico"

glibc=$(objdump_in_image -T /pack/sentinel-widget | glibc_floor) ||
  fail "widget exige glibc '$glibc', acima de 2.34 ou não lida"
echo "ok widget exige glibc $glibc (piso 2.34)"
echo "pacote: dist/$TARBALL"
