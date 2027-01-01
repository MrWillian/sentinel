#!/bin/sh
# Checks that the test suite of the base commit (default f5a276e) is unchanged in HEAD (AGE-17).
# Usage: sh dev/frozen-suite.sh [base]; run it from anywhere inside the repository.
#
# Test region of a file: all of tests/** and of *_test.rs / *_tests.rs; in the other sources of
# src/** and widget/src/**, from the first #[cfg(test)] to the end. Each test or test helper `fn`
# of the base must exist in HEAD, in the same file, with the same body and attributes. The only
# lines that may be added inside one give a value to a new field of a struct literal. The lines
# outside any `fn` (consts, uses, structs) must all still be there, in order. New tests, new
# helpers and new files are accepted.
set -eu

BASE=${1:-f5a276e}
# Closed path:fn list whose tests may follow this reference commit instead of BASE,
# only when the HEAD body is exactly the reference body (AGE-17).
EXCEPTION_REF=ebe9101
EXCEPTIONS="
tests/install.rs:new
tests/install.rs:install_writes_icon_and_desktop_icon_line
tests/install.rs:install_without_widget_removes_the_icons
tests/install.rs:unloadable_widget_is_skipped_and_install_succeeds
tests/install.rs:uninstall_removes_both_binaries_and_restores_settings
"
# Tests whose exact text may follow a listed old line -> new line swap: the
# focus notice of AD-067 (ABR-45), the settings test whose event list follows
# AD-074 (StopFailure) and the update warning assertion that now proves no
# warning when the rollback restore succeeds.
NOTICE_EXCEPTIONS="
src/focus.rs:missing_terminal_and_missing_cwd_fall_back_to_the_notice
src/focus.rs:fallback_copies_dir_or_shows_session_path
src/focus.rs:a_session_without_a_known_claude_only_shows_the_notice
src/installer/settings.rs:permission_hook_timeout_is_timeout_plus_10
tests/update_cli.rs:update_failed_install_that_changed_a_binary_says_so
"
# The two update_cli tests whose dropped-listener port could be reused by
# another test: only the exact closed TcpListener block -> refusing_base() call
# swap, in this file and these two functions.
FLAKE_EXCEPTIONS="
tests/update_cli.rs:check_without_network_exits_1
tests/update_cli.rs:update_no_connection_says_sem_rede
"
# The four render tests that asserted the cut body ended at the ellipsis: only
# the exact swap adding the long-command notice of AD-072, in this file and
# these four functions.
LONG_EXCEPTIONS="
src/render.rs:permission_cuts_long_subject_to_120_head_ellipsis_79_tail
src/render.rs:permission_body_escapes_markup_after_cut
src/render.rs:permission_counts_new_escapes_in_cut
src/render.rs:permission_cut_never_splits_new_escape
"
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
  # The Cursor `stop` dedup (2026-12-24): only `None`, only in these literals.
  if (s ~ /^ *generation_id: None,$/) return file == "src/eventlog.rs" || file == "src/render.rs"
  # AD-068 (2026-12-25): the origem-sessao fields, only `None`, only in the
  # test files the feature touches.
  if (s ~ /^ *workspace: None,$/) return file == "src/daemon/stream.rs" || file == "widget/src/model.rs" || file == "widget/src/ui.rs"
  if (s ~ /^ *(symbol|place): None,$/) return file == "widget/src/view.rs"
  # AD-074 (2026-12-26): StopFailure hook entry in tests/install.rs.
  if (file == "tests/install.rs" && s == "        \"StopFailure\": [{ \"hooks\": [{ \"type\": \"command\", \"command\": command.as_str() }] }],") return 1
  # The "Sempre permitir" rule got its own field: `None` in the old literals, and
  # the one old test of the button hint now sets it.
  if (s ~ /^ *always_rule: None,$/) return file == "src/daemon/stream.rs" || file == "widget/src/model.rs" || file == "widget/src/ui.rs" || file == "widget/src/view.rs"
  if (s == "        triple.always_rule = Some(\"npm test\".into());") return file == "widget/src/model.rs"
  return s ~ /^ *(agent|agent_pid|agent_starttime|can_decide|can_approve|observe_only|observe_reason|origin): [^;{}]*,$/
}
function is_exception(fn,    n, parts, i) {
  if (exceptions == "") return 0
  n = split(exceptions, parts, " ")
  for (i = 1; i <= n; i++) if (parts[i] == fn) return 1
  return 0
}
function is_notice_exception(fn,    n, parts, i) {
  if (notice_exceptions == "") return 0
  n = split(notice_exceptions, parts, " ")
  for (i = 1; i <= n; i++) if (parts[i] == fn) return 1
  return 0
}
function is_flake_exception(fn,    n, parts, i) {
  if (flake_exceptions == "") return 0
  n = split(flake_exceptions, parts, " ")
  for (i = 1; i <= n; i++) if (parts[i] == fn) return 1
  return 0
}
function is_long_exception(fn,    n, parts, i) {
  if (long_exceptions == "") return 0
  n = split(long_exceptions, parts, " ")
  for (i = 1; i <= n; i++) if (parts[i] == fn) return 1
  return 0
}
# 1 when head[i..i+4] is the exact cut assertion of AD-072.
function long_cut_assert(head, i, nh) {
  return i + 4 <= nh &&
    head[i] == "        assert!(" &&
    head[i + 1] == "            n.body.ends_with(&format!(\"{cut}\\n{CUT_NOTICE}\"))," &&
    head[i + 2] == "            \"{}\"," &&
    head[i + 3] == "            n.body" &&
    head[i + 4] == "        );"
}
# 1 when head[i..i+5] is the exact y-tail assertion of AD-072.
function long_tail_assert(head, i, nh) {
  return i + 5 <= nh &&
    head[i] == "        assert!(" &&
    head[i + 1] == "            n.body" &&
    head[i + 2] == "                .ends_with(&format!(\"{}\\n{CUT_NOTICE}\", \"y\".repeat(79)))," &&
    head[i + 3] == "            \"{}\"," &&
    head[i + 4] == "            n.body" &&
    head[i + 5] == "        );"
}
# 1 when head[i..i+7] is the exact escaped-markup assertion of AD-072.
function long_markup_assert(head, i, nh) {
  return i + 7 <= nh &&
    head[i] == "                format!(" &&
    head[i + 1] == "                    \"Bash: {}{escaped}…{}\\n{CUT_NOTICE}\"," &&
    head[i + 2] == "                    \"c\".repeat(119)," &&
    head[i + 3] == "                    \"d\".repeat(79)" &&
    head[i + 4] == "                )," &&
    head[i + 5] == "                \"{}\"," &&
    head[i + 6] == "                n.body" &&
    head[i + 7] == "            );"
}
# Number of head lines that replace base[j] at head[i] under AD-067 (ABR-45)
# or AD-074, or 0 when the pair is not one of the approved swaps.
function notice_match(base, head, j, i, nb, nh) {
  if (base[j] == "            for event in [\"Notification\", \"Stop\", \"UserPromptSubmit\"] {" &&
      head[i] == "            for event in [\"Notification\", \"Stop\", \"StopFailure\", \"UserPromptSubmit\"] {") return 1
  if (base[j] == "            format!(\"Sessão em {}\", session.display())") {
    if (head[i] == "            format!(\"Não sei se o Claude ainda está rodando, então não retomo a sessão. {}\", session.display())") return 1
    if (i + 3 <= nh &&
        head[i] == "            format!(" &&
        head[i + 1] == "                \"Não sei se o Claude ainda está rodando, então não retomo a sessão. {}\"," &&
        head[i + 2] == "                session.display()" &&
        head[i + 3] == "            )") return 4
  }
  if (base[j] == "            \"Não foi possível abrir a sessão; diretório copiado: /p/alpha &amp; co\"" &&
      head[i] == "            \"Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co\"") return 1
  if (base[j] == "                \"Sessão em /p/alpha &amp; co\"," &&
      head[i] == "                \"Não achei o gnome-terminal para retomar a sessão. /p/alpha &amp; co\",") return 1
  return 0
}
# 1 when head[i..i+4] is the exact update warning assertion swap at base[j..j+4].
function warning_swap_match(base, head, j, i) {
  return base[j] == "        out.err.contains(\"aviso: os binários em \")" &&
    base[j + 1] == "            && out.err.contains(\"mudaram durante a instalação que falhou\")," &&
    base[j + 2] == "        \"{}\"," &&
    base[j + 3] == "        out.err" &&
    base[j + 4] == "    );" &&
    head[i] == "        !out.err.contains(\"aviso: os binários em \")" &&
    head[i + 1] == "            && !out.err.contains(\"mudaram durante a instalação que falhou\")," &&
    head[i + 2] == "        \"{}\"," &&
    head[i + 3] == "        out.err" &&
    head[i + 4] == "    );"
}
# Widget fallback tests (QA PR 109, 2026-12-26): only these exact line swaps,
# per file, are accepted: the two short waits become 5 s, and the tests that
# keep a widget quiet confirm the request through `quiet_daemon` before the
# daemon's 3 s ack window can expire under load.
function widget_fallback_match(base, head,    expected) {
  if (file != "tests/widget_fallback.rs") return 0
  expected = base
  gsub(/Duration::from_secs\(2\)/, "Duration::from_secs(5)", expected)
  gsub(/Duration::from_millis\(500\)/, "Duration::from_secs(5)", expected)
  if (base ~ /^ *let d = Daemon::start\(("quiet-|&format!\("(seen|left)-stop-)/)
    gsub(/let d = Daemon::start\(/, "let (d, _acker) = quiet_daemon(", expected)
  return expected != base && head == expected
}
# QA PR 109 follow-up: the daemon restart test now retries a port stolen before
# the child binds, and its timeouts are longer under load. Only these exact
# lines, in that one test, are accepted.
function hook_cli_match(base, head, fn) {
  if (file != "tests/hook_cli.rs" || fn != "daemon_restart_releases_waiting_hook_without_decision") return 0
  if (base == "    let port = reserved.port();")
    return head == "    let mut port = reserved.port();"
  if (base == "    let mut daemon = spawn_daemon(&paths, &bus.address);")
    return head == "    let mut daemon = spawn_daemon_reserved(&paths, &bus.address, &mut port, 30).await;"
  if (base == "        assert!(t.elapsed() < Duration::from_secs(5), \"daemon not ready\");")
    return head == "        assert!(t.elapsed() < Duration::from_secs(10), \"daemon not ready\");"
  if (base == "        assert!(t.elapsed() < Duration::from_secs(5), \"no Notify\");")
    return head == "        assert!(t.elapsed() < Duration::from_secs(10), \"no Notify\");"
  if (base == "    let mut restarted = spawn_daemon(&paths, &bus.address);")
    return head == "    let mut restarted = spawn_daemon_reserved(&paths, &bus.address, &mut port, 30).await;"
  if (base == "    let run = finish(hook, Duration::from_secs(1)).await;")
    return head == "    let run = finish(hook, Duration::from_secs(5)).await;"
  return 0
}
# QA PR 114 follow-up: the newer-installed test gets its own temp directory
# instead of sharing "newer" with the fixture test.
function update_newer_match(base, head, fn) {
  if (file != "tests/update_cli.rs" || fn != "update_installed_newer_than_latest_does_nothing") return 0
  if (base == "    let paths = home(\"newer\");")
    return head == "    let paths = home(\"installed-newer\");"
  return 0
}
# QA PR 118 follow-up: the widget test spawns a freshly copied executable;
# retry only transient ETXTBSY on that exact spawn line.
function install_match(base, head, fn) {
  if (file != "tests/install.rs" || fn != "uninstall_stops_only_the_installed_widget") return 0
  if (base == "        Command::new(path).arg(\"60\").spawn().unwrap()")
    return head == "        spawn_retrying(Command::new(path).arg(\"60\")).unwrap()"
  return 0
}
# The capture scenes use generic session names: only these three line swaps, in
# the one test of widget/src/capture.rs that looks for the names.
function capture_names_match(base, head, fn,    pad) {
  if (file != "widget/src/capture.rs" || fn != "v3_fixtures_exist_with_the_capture_sizes") return 0
  pad = "            "
  if (base == pad "\"dev-mobile\",") return head == pad "\"checkout-api\","
  if (base == pad "\"danio\",") return head == pad "\"web-app\","
  if (base == pad "\"english-teacher\",") return head == pad "\"docs-site\","
  return 0
}
# The update_cli, install and capture exceptions accept only their exact swaps, no
# added lines (not even a struct field like `agent: None,`).
function exact_only(fn, allow_flake) {
  if (allow_flake || fn == "update_installed_newer_than_latest_does_nothing") return 1
  if (file == "widget/src/capture.rs" && fn == "v3_fixtures_exist_with_the_capture_sizes") return 1
  return file == "tests/install.rs" && fn == "uninstall_stops_only_the_installed_widget"
}
# Number of base lines replaced at base[j] under the update_cli flake
# exception, or 0 when the pair is not the exact swap.
function refusing_base_match(base, head, j, i, nb, nh) {
  if (i > nh || head[i] != "    let (closed, _held) = refusing_base();") return 0
  if (j + 3 > nb) return 0
  if (base[j] != "    let closed = {") return 0
  if (base[j + 1] != "        let l = TcpListener::bind(\"127.0.0.1:0\").unwrap();") return 0
  if (base[j + 2] != "        format!(\"http://{}\", l.local_addr().unwrap())") return 0
  if (base[j + 3] != "    };") return 0
  return 4
}
# 1 when `head` is `base` plus, at most, added struct fields and, in the
# listed tests, the exact ABR-45 text swap, the update warning swap, one exact
# widget-fallback swap, the exact hook_cli restart swaps, the update_cli/install
# flake swaps or the exact long-command notice swap of AD-072.
function same(base, head, allow_notice, allow_flake, allow_long, fn,    b, h, nb, nh, i, j, n) {
  nb = split(base, b, "\n")
  nh = split(head, h, "\n")
  i = 1
  j = 1
  while (i <= nh) {
    if (j <= nb && h[i] == b[j]) {
      j++
      i++
      continue
    }
    if (allow_notice && j + 4 <= nb && i + 4 <= nh && warning_swap_match(b, h, j, i)) {
      j += 5
      i += 5
      continue
    }
    if (allow_notice && j <= nb) {
      n = notice_match(b, h, j, i, nb, nh)
      if (n > 0) {
        j++
        i += n
        continue
      }
    }
    if (j <= nb && widget_fallback_match(b[j], h[i])) {
      j++
      i++
      continue
    }
    if (j <= nb && hook_cli_match(b[j], h[i], fn)) {
      j++
      i++
      continue
    }
    if (j <= nb && update_newer_match(b[j], h[i], fn)) {
      j++
      i++
      continue
    }
    if (j <= nb && capture_names_match(b[j], h[i], fn)) {
      j++
      i++
      continue
    }
    if (j <= nb && install_match(b[j], h[i], fn)) {
      j++
      i++
      continue
    }
    if (exact_only(fn, allow_flake)) {
      if (j <= nb) {
        n = refusing_base_match(b, h, j, i, nb, nh)
        if (n > 0) {
          j += n
          i++
          continue
        }
      }
      return 0
    }
    if (allow_long) {
      if (j <= nb && b[j] == "        assert!(n.body.ends_with(&cut), \"{}\", n.body);" &&
          long_cut_assert(h, i, nh)) {
        j++
        i += 5
        continue
      }
      if (j <= nb && b[j] == "        assert!(n.body.ends_with(&\"y\".repeat(79)), \"{}\", n.body);" &&
          long_tail_assert(h, i, nh)) {
        j++
        i += 6
        continue
      }
      if (j + 3 <= nb &&
          b[j] == "                format!(\"Bash: {}{escaped}…{}\", \"c\".repeat(119), \"d\".repeat(79))," &&
          b[j + 1] == "                \"{}\"," &&
          b[j + 2] == "                n.body" &&
          b[j + 3] == "            );" &&
          long_markup_assert(h, i, nh)) {
        j += 4
        i += 8
        continue
      }
    }
    if (!added_field(h[i])) return 0
    i++
  }
  return j > nb
}
FILENAME == ARGV[1] { base_line[++nbase] = $0; next }
FILENAME == ARGV[2] { head_line[++nhead] = $0; next }
{ ref_line[++nref] = $0 }
END {
  nb = split_region(base_line, nbase, bname, bbody, bout)
  nh = split_region(head_line, nhead, hname, hbody, hout)
  nr = split_region(ref_line, nref, rname, rbody, rout)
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
      if (same(bbody[i], hbody[j], is_notice_exception(bname[i]), is_flake_exception(bname[i]), is_long_exception(bname[i]), bname[i])) { taken[j] = 1; done[i] = 1; break }
    }
    if (!(i in done) && is_exception(bname[i])) {
      for (j = 1; j <= nh; j++) {
        if (j in taken || bname[i] != hname[j]) continue
        for (k = 1; k <= nr; k++)
          if (rname[k] == bname[i] && rbody[k] == hbody[j]) {
            taken[j] = 1; done[i] = 1; break
          }
        if (i in done) break
      }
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
  allowed=""
  for entry in $EXCEPTIONS; do
    efile=${entry%%:*}
    efn=${entry#*:}
    if [ "$efile" = "$file" ]; then
      allowed="$allowed $efn"
    fi
  done
  notice_allowed=""
  for entry in $NOTICE_EXCEPTIONS; do
    efile=${entry%%:*}
    efn=${entry#*:}
    if [ "$efile" = "$file" ]; then
      notice_allowed="$notice_allowed $efn"
    fi
  done
  flake_allowed=""
  for entry in $FLAKE_EXCEPTIONS; do
    efile=${entry%%:*}
    efn=${entry#*:}
    if [ "$efile" = "$file" ]; then
      flake_allowed="$flake_allowed $efn"
    fi
  done
  long_allowed=""
  for entry in $LONG_EXCEPTIONS; do
    efile=${entry%%:*}
    efn=${entry#*:}
    if [ "$efile" = "$file" ]; then
      long_allowed="$long_allowed $efn"
    fi
  done
  : >"$TMP/ref"
  if [ -n "$allowed" ]; then
    git rev-parse --verify -q "$EXCEPTION_REF^{commit}" >/dev/null || {
      echo "frozen-suite: commit de referência $EXCEPTION_REF não encontrado" >&2
      exit 2
    }
    git show "$EXCEPTION_REF:$file" | region "$file" >"$TMP/ref"
  fi
  case $file in
    *.rs)
      if ! awk -v file="$file" -v exceptions="$allowed" -v notice_exceptions="$notice_allowed" -v flake_exceptions="$flake_allowed" -v long_exceptions="$long_allowed" -f "$TMP/compare.awk" "$TMP/base" "$TMP/head" "$TMP/ref" >"$TMP/out"; then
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
