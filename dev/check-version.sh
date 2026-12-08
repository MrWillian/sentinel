#!/bin/sh
# Fails unless the tag vX.Y.Z equals the package version in both manifests (PROD-05).
#   dev/check-version.sh v0.1.0
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TAG=${1:-}
printf '%s\n' "$TAG" | grep -qx 'v[0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*' || {
  echo "tag inválida: '$TAG' (esperado vX.Y.Z)" >&2
  exit 1
}
status=0
for manifest in Cargo.toml widget/Cargo.toml; do
  # The first `version = "..."` line is the one of [package].
  version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/$manifest" | head -n 1)
  if [ "v$version" != "$TAG" ]; then
    echo "$manifest tem a versão $version, diferente da tag $TAG" >&2
    status=1
  fi
done
exit $status
