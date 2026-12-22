#!/bin/sh
# Checks that the test suite of the base commit (default ebe9101, main at the start of phase 2) is unchanged in HEAD (AGE-17).
# Usage: sh dev/frozen-suite.sh [base]; run it from anywhere inside the repository.
#
# Test region of a file: all of tests/** and of *_test.rs / *_tests.rs; in the other sources of
# src/** and widget/src/**, from the first #[cfg(test)] to the end. Each test or test helper `fn`
# of the base must exist in HEAD, in the same file, with the same body and attributes. The only
# lines that may be added inside one give a value to a new field of a struct literal. The lines
# outside any `fn` (consts, uses, structs) must all still be there, in order. New tests, new
# helpers and new files are accepted.
set -eu

BASE=${1:-ebe9101}
cd "$(git rev-parse --show-toplevel)"
git rev-parse --verify -q "$BASE^{commit}" >/dev/null || {
  echo "frozen-suite: commit base $BASE não encontrado" >&2
  exit 2
}

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

cat >"$TMP/compare.awk" <<'AWK'
# compare.awk base-region head-region: exits 1 and names each difference.
function indent(s) { match(s, /^ */); return RLENGTH }
function fn_name(s,    t) {
  t = s
  sub(/^ */, "", t)
  if (t !~ /^(pub(\([^)]*\))? +)?(const +)?(async +)?(unsafe +)?(extern +"[^"]*" +)?fn +[A-Za-z_]/) return ""
  sub(/^.*fn +/, "", t)
  match(t, /^[A-Za-z0-9_]+/)
  return substr(t, 1, RLENGTH)
}
# Splits the lines of one region into fn blocks (with their attributes) and the rest.
function split_region(line, n, name, body, outside,    i, j, k, first, ind, blocks, rest, used) {
  blocks = 0
  for (i = 1; i <= n; i++) {
    if (fn_name(line[i]) == "") continue
    ind = indent(line[i])
    first = i
    while (first > 1 && !(first - 1 in used) && line[first - 1] ~ /^ *(#\[|\/\/)/) first--
    if (line[i] ~ /[;}] *$/) {
      j = i
    } else {
      for (j = i + 1; j < n; j++)
        if (indent(line[j]) == ind && line[j] ~ /^ *}[;,)]* *$/) break
    }
    blocks++
    name[blocks] = fn_name(line[i])
    body[blocks] = ""
    for (k = first; k <= j; k++) { body[blocks] = body[blocks] line[k] "\n"; used[k] = 1 }
    i = j
  }
  rest = 0
  for (i = 1; i <= n; i++) if (!(i in used)) outside[++rest] = line[i]
  outside[0] = rest
  return blocks
}
function added_field(s) {
  return s ~ /^ *(agent|agent_pid|agent_starttime|can_decide|observe_only|observe_reason): [^;{}]*,$/
}
# 1 when `head` is `base` plus, at most, added struct fields.
function same(base, head,    b, h, nb, nh, i, j) {
  nb = split(base, b, "\n")
  nh = split(head, h, "\n")
  j = 1
  for (i = 1; i <= nh; i++) {
    if (j <= nb && h[i] == b[j]) j++
    else if (!added_field(h[i])) return 0
  }
  return j > nb
}
FNR == NR { base_line[++nbase] = $0; next }
{ head_line[++nhead] = $0 }
END {
  nb = split_region(base_line, nbase, bname, bbody, bout)
  nh = split_region(head_line, nhead, hname, hbody, hout)
  bad = 0
  # Exact matches first, so an added field never steals the block of another fn of the same name.
  for (i = 1; i <= nb; i++)
    for (j = 1; j <= nh; j++)
      if (!(j in taken) && !(i in done) && bname[i] == hname[j] && bbody[i] == hbody[j]) {
        taken[j] = 1; done[i] = 1
      }
  for (i = 1; i <= nb; i++) {
    if (i in done) continue
    named = 0
    for (j = 1; j <= nh; j++) {
      if (j in taken || bname[i] != hname[j]) continue
      named = 1
      if (same(bbody[i], hbody[j])) { taken[j] = 1; done[i] = 1; break }
    }
    if (!(i in done)) {
      print "  fn " bname[i] (named ? ": corpo alterado" : ": sumiu")
      bad = 1
    }
  }
  j = 1
  for (i = 1; i <= hout[0]; i++) {
    if (j <= bout[0] && hout[i] == bout[j]) { j++; continue }
    # An added line outside every fn must not be able to switch a test off.
    if (hout[i] ~ /^ *(\/\*|#!?\[ *(ignore|cfg))/ && hout[i] !~ /^ *#\[cfg\(test\)\] *$/) {
      print "  linha acrescentada: " hout[i]
      bad = 1
    }
  }
  if (j <= bout[0]) {
    print "  linha apagada ou alterada: " bout[j]
    bad = 1
  }
  exit bad
}
AWK

# The test region of one file read from stdin.
region() {
  case $1 in
    tests/* | */tests/* | *_test.rs | *_tests.rs) cat ;;
    *) awk '/^ *#\[cfg\(test\)\]/ { on = 1 } on' ;;
  esac
}

git ls-tree -r --name-only "$BASE" -- tests widget/tests src widget/src >"$TMP/files"
failed=0
while IFS= read -r file; do
  git show "$BASE:$file" | region "$file" >"$TMP/base"
  [ -s "$TMP/base" ] || continue
  if ! git cat-file -e "HEAD:$file" 2>/dev/null; then
    echo "$file: arquivo de teste sumiu"
    failed=1
    continue
  fi
  git show "HEAD:$file" | region "$file" >"$TMP/head"
  cmp -s "$TMP/base" "$TMP/head" && continue
  case $file in
    *.rs)
      if ! awk -f "$TMP/compare.awk" "$TMP/base" "$TMP/head" >"$TMP/out"; then
        echo "$file:"
        cat "$TMP/out"
        failed=1
      fi
      ;;
    *)
      echo "$file: fixture alterada"
      failed=1
      ;;
  esac
done <"$TMP/files"

[ "$failed" = 0 ] || {
  echo "frozen-suite: a suíte de $BASE mudou" >&2
  exit 1
}
echo "frozen-suite: a suíte de $BASE está intacta"
