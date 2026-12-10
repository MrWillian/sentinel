#!/bin/sh
# Installs Sentinel from a GitHub release: downloads the package, checks its SHA-256 and runs
# `sentinel install`. No Docker, Rust, git or sudo. Everything goes under $HOME.
#
#   wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh
#
#   SENTINEL_VERSION=v0.1.0   install that version instead of the latest one
#   SENTINEL_RELEASE_BASE=URL download from somewhere else (used by the tests)
#   SENTINEL_INSECURE_TEST=1  allow a plain-http base; the tests need it, a user never does
#
# Developing Sentinel? Use ./install.sh, which builds from the checkout.
set -eu

# Everything runs from `main`, called on the last line: a truncated download runs nothing.
main() {
  base=${SENTINEL_RELEASE_BASE:-https://github.com/MrWillian/sentinel/releases}
  version=${SENTINEL_VERSION:-}

  [ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] ||
    fail "sistema não suportado: $(uname -s) $(uname -m). Há pacote só para Linux x86_64."
  if command -v curl >/dev/null 2>&1; then
    downloader=curl
  elif command -v wget >/dev/null 2>&1; then
    downloader=wget
  else
    fail "falta curl ou wget"
  fi
  for program in tar gzip sha256sum mktemp; do
    command -v "$program" >/dev/null 2>&1 || fail "falta o programa $program"
  done

  if [ -n "$version" ]; then
    version=v${version#v}
    is_version "$version" || fail "SENTINEL_VERSION inválida: use vX.Y.Z"
    sums_url=$base/download/$version/SHA256SUMS
  else
    sums_url=$base/latest/download/SHA256SUMS
  fi

  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  trap 'exit 130' INT TERM HUP

  echo "Baixando a lista de checksums: $sums_url"
  fetch "$sums_url" "$work/SHA256SUMS"

  hash=
  tarball=
  while read -r sum name; do
    name=${name#\*}
    case $name in
      sentinel-v*-x86_64-linux.tar.gz) ;;
      *) continue ;;
    esac
    found=${name#sentinel-}
    found=${found%-x86_64-linux.tar.gz}
    is_version "$found" || continue
    [ -z "$version" ] || [ "$found" = "$version" ] || continue
    is_sha256 "$sum" || continue
    hash=$sum
    tarball=$name
    version=$found
    break
  done <"$work/SHA256SUMS"
  [ -n "$tarball" ] || fail "SHA256SUMS não tem a linha do pacote x86_64: $sums_url"

  url=$base/download/$version/$tarball
  echo "Versão: $version"
  echo "Release: $base/tag/$version"
  echo "Arquivo: $url"
  echo "SHA-256: $hash"
  echo "Destino: $HOME/.local/bin"

  echo "Baixando o pacote"
  fetch "$url" "$work/$tarball"

  echo "Conferindo o SHA-256"
  (cd "$work" && printf '%s  %s\n' "$hash" "$tarball" | sha256sum -c >/dev/null 2>&1) ||
    fail "SHA-256 não confere para $tarball; nada foi instalado"

  echo "Extraindo"
  mkdir "$work/pack"
  tar -xzf "$work/$tarball" -C "$work/pack"
  [ -f "$work/pack/sentinel" ] || fail "o pacote não tem o binário sentinel; nada foi instalado"

  echo "Instalando (sentinel install)"
  # stdin is closed: under `... | sh` it is the rest of this script.
  "$work/pack/sentinel" install </dev/null || exit $?
}

fail() {
  echo "erro: $*" >&2
  exit 1
}

# fetch URL FILE
fetch() {
  # Only https, TLS 1.2 or newer, also across redirects; the tests serve plain http.
  if [ "$downloader" = curl ]; then
    if [ "${SENTINEL_INSECURE_TEST:-}" = 1 ]; then
      curl -fsSL -o "$2" "$1" || fail "download falhou: $1"
    else
      curl -fsSL --proto '=https' --tlsv1.2 -o "$2" "$1" || fail "download falhou: $1"
    fi
  else
    if [ "${SENTINEL_INSECURE_TEST:-}" = 1 ]; then
      wget -q -O "$2" "$1" || fail "download falhou: $1"
    else
      wget -q --https-only -O "$2" "$1" || fail "download falhou: $1"
    fi
  fi
}

# vX.Y.Z with digits only.
is_version() {
  case $1 in
    v*[!0-9.]* | *..* | *.) return 1 ;;
    v[0-9]*.[0-9]*.[0-9]*)
      case $1 in
        *.*.*.*) return 1 ;;
      esac
      ;;
    *) return 1 ;;
  esac
}

is_sha256() {
  case $1 in
    *[!0-9a-f]*) return 1 ;;
  esac
  [ ${#1} -eq 64 ]
}

main "$@"
