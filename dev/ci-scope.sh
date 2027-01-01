#!/usr/bin/env bash
# Decides whether a pull request needs the Rust build of ci.yml. Prints `code=false` only when
# every changed path is on the list below; no base, an empty diff or a diff that fails print
# `code=true`, so nothing is skipped on a doubt.
#   dev/ci-scope.sh BASE        compares BASE...HEAD of the repository in the current directory
#   dev/ci-scope.sh --selftest  checks the decision in temporary repositories
set -u

# 0 when no test, script or build reads the path. Anything not listed needs the build.
skippable() {
  case $1 in
    # tests/install.rs embeds these files and dev/icons.sh --check regenerates from them.
    docs/assets/*) return 1 ;;
    # README.md and LICENSE are read by tests, so they are not here. dev/audit-publicacao.sh
    # also reads docs/ and .specs/, but only when run by hand: CI never runs it on the tree.
    docs/* | .specs/* | site/* | RELEASING.md) return 0 ;;
  esac
  return 1
}

needs_code() {
  local base=$1 list path seen=false code=false
  [ -n "$base" ] || return 0
  list=$(mktemp) || return 0
  # Renames off, so a moved file lists where it left and where it landed; NUL separated and
  # unquoted, so any name matches.
  if git -c core.quotepath=off diff --name-only --no-renames -z "$base...HEAD" -- >"$list"; then
    while IFS= read -r -d '' path; do
      seen=true
      skippable "$path" || code=true
    done <"$list"
  fi
  rm -f "$list"
  [ "$seen" = false ] || [ "$code" = true ]
}

decide() {
  if needs_code "$1"; then echo code=true; else echo code=false; fi
}

selftest() {
  local script failures=0 tmp
  script=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
  tmp=$(mktemp -d) || exit 1
  # shellcheck disable=SC2064
  trap "rm -rf '$tmp'" EXIT
  cd "$tmp" || exit 1
  export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
  export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@localhost
  export GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@localhost
  git init -q . || exit 1
  mkdir -p src docs/assets
  echo code >src/lib.rs
  echo icon >docs/assets/icone.svg
  git add -A && git commit -q -m base || exit 1
  local base
  base=$(git rev-parse HEAD)

  expect() { # name expected base
    local got
    got=$(bash "$script" "$3" 2>/dev/null)
    if [ "$got" = "code=$2" ]; then
      echo "ok $1"
    else
      echo "FALHOU $1: esperado code=$2, veio '$got'"
      failures=$((failures + 1))
    fi
  }
  # A branch off the base that adds or changes the given files.
  change() { # name expected file...
    local name=$1 expected=$2 file
    shift 2
    git checkout -q -f --detach "$base" || exit 1
    for file in "$@"; do
      mkdir -p "$(dirname "$file")"
      echo changed >>"$file"
    done
    git add -A && git commit -q -m "$name" || exit 1
    expect "$name" "$expected" "$base"
  }

  change "so docs" false docs/guia.md "docs/PRD com espaço.md" RELEASING.md
  change "so .specs" false .specs/STATE.md .specs/features/x/spec.md
  change "so site" false site/src/pages/index.astro site/package.json
  change "docs, .specs e site juntos" false docs/a.md .specs/b.md site/c.txt
  change "mistura com codigo" true docs/a.md src/lib.rs
  change "mistura com workflow" true .specs/b.md .github/workflows/ci.yml
  change "README lido pelos testes" true README.md
  change "LICENSE lida pelos testes" true LICENSE
  change "icone em docs/assets" true docs/assets/icone.svg
  change "md dentro de src" true src/notas.md
  change "caminho desconhecido" true novo/arquivo.md

  git checkout -q -f --detach "$base" || exit 1
  git mv src/lib.rs docs/lib.rs && git commit -q -m rename || exit 1
  expect "codigo movido para docs" true "$base"

  git checkout -q -f --detach "$base" || exit 1
  echo x >docs/a.md
  git add -A && git commit -q -m doc || exit 1
  expect "sem base" true ""
  expect "base de zeros (primeiro push)" true 0000000000000000000000000000000000000000
  expect "diff que falha" true nao-existe
  expect "diff vazio" true HEAD
  # A base with no common history has no merge base: `git diff A...B` fails.
  local orphan
  orphan=$(git commit-tree -m orphan "$(git mktree </dev/null)") || exit 1
  expect "base sem ancestral comum" true "$orphan"

  [ "$failures" = 0 ] || exit 1
}

if [ "${1:-}" = --selftest ]; then
  selftest
else
  decide "${1:-}"
fi
