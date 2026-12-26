#!/usr/bin/env bash
# Idle memory of a GTK binary: opens it, waits for the window to map plus a settle time,
# then reads RSS (ps), smaps_rollup (Pss, Private, Shared, Anonymous) and smaps (top 10
# by RSS, classified), the renderer and the scale factor. Repeats N times and prints the
# median and the min–max as markdown.
#
# usage: dev/perf/measure.sh <binary> [--runs 5] [--renderer <name>] [--label <x>] [--settle 30]
#                            [--size WxH] [--env VAR=VAL]... [--sessions 3 [--sentinel <bin>]]
#                            [--finished 3 [--sentinel <bin>]]
# --sessions N starts a daemon on the temporary XDG dirs of each run and, once the window is up
# (a request nobody can show is released at once), opens N fake sessions (permission request,
# waiting, running, in turn); the table records how many
# the daemon held. Nothing is ever approved: the requests die with the daemon.
# The first three sessions are Claude Code's. From the fourth on they cycle through Claude
# (Terminou, long message), opencode (running, permission, Terminou, waiting) and Cursor
# (running, Terminou), so N=10 is 4 claude, 4 opencode and 2 cursor (AGENF-03).
# Claude sessions carry an Orca origin and a fake Orca CLI answers each worktree's displayName,
# so the second line draws `workspace <name>`; opencode and Cursor have no origin (AD-067).
# --finished N adds N sessions in `Terminou` whose last message is several paragraphs long, so the
# card draws its two-line excerpt (AJU-02, AJU-09). It starts the daemon too, so it needs
# --sentinel like --sessions.
# --renderer sets GSK_RENDERER (cairo; gl on GTK < 4.14, ngl on GTK >= 4.14); the table records
# it as forçado beside the renderer the run reports or the mapped libraries imply.
# --env VAR=VAL (repeatable) adds an environment variable to the measured binary and the table
# prints it above the table; for example GDK_DEBUG=gl-disable.
# --size sets SENTINEL_MINIMAL_SIZE for examples/minimal; the janela column always records the
# geometry the window really mapped with.
# The binary opens a real window on $DISPLAY: use dev/perf/container.sh for a virtual one.
# Only release binaries belong here (WPF-14).
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=lib.sh
. "$HERE/lib.sh"

bin="" runs=5 renderer="" label="" settle=30 size="" extra_env=() sessions=0 finished=0 sentinel=""
while [ $# -gt 0 ]; do
  case $1 in
    --runs) runs=$2; shift 2 ;;
    --renderer) renderer=$2; shift 2 ;;
    --label) label=$2; shift 2 ;;
    --settle) settle=$2; shift 2 ;;
    --size) size=$2; shift 2 ;;
    --env) extra_env+=("$2"); shift 2 ;;
    --sessions) sessions=$2; shift 2 ;;
    --finished) finished=$2; shift 2 ;;
    --sentinel) sentinel=$2; shift 2 ;;
    -h | --help) sed -n 2,/^set/p "$0" | sed '$d'; exit 0 ;;
    -*) echo "opção desconhecida: $1" >&2; exit 2 ;;
    *) bin=$1; shift ;;
  esac
done
[ -n "$bin" ] && [ -x "$bin" ] || { echo "uso: measure.sh <binário> [--runs N] [--renderer R] [--label X] [--settle S] [--size WxH]" >&2; exit 2; }
[ -n "${DISPLAY:-}" ] || { echo "DISPLAY vazio: sem servidor X (use dev/perf/container.sh)" >&2; exit 2; }
label=${label:-$(basename "$bin")}
exe=$(basename "$bin")
sentinel=${sentinel:-$(dirname "$bin")/sentinel}
[ "$sessions" -eq 0 ] && [ "$finished" -eq 0 ] || [ -x "$sentinel" ] || { echo "binário sentinel não achado em $sentinel (--sentinel)" >&2; exit 2; }
fixtures=$HERE/../../tests/fixtures

work=$(mktemp -d)
# Fake Orca CLI: every worktree id resolves to a workspace name (ORI-07).
orca_dir=$work/orca
mkdir -p "$orca_dir" "$work/bin"
cat >"$orca_dir/orca" <<'SH'
#!/bin/sh
id=
for arg in "$@"; do
  case $arg in id:*) id=${arg#id:} ;; esac
done
[ -n "$id" ] || exit 1
printf '{"ok":true,"result":{"worktree":{"displayName":"origem-%s"}}}\n' "$id"
SH
chmod 755 "$orca_dir/orca"
# Runs a hook under a parent process named `claude` and keeps that parent
# alive, so origin_from_chain reads the fake Orca environment from it (AD-048).
# A TERM to the wrapper kills the hook child too, instead of leaving it behind.
# The child gets fd 3 as stdin because dash gives /dev/null to a background `&`.
cat >"$work/bin/claude" <<'SH'
#!/bin/sh
shift
exec 3<&0
"$@" <&3 &
child=$!
trap 'kill "$child" 2>/dev/null || true; wait "$child" 2>/dev/null || true; exit 143' TERM INT
wait "$child"
status=$?
exit $status
SH
chmod 755 "$work/bin/claude"
pid="" daemon_pid=""
# Hooks and requests left in the background: a permission request blocks until it ends.
bg_pids=()
stop_sessions() {
  [ ${#bg_pids[@]} -gt 0 ] && kill "${bg_pids[@]}" 2>/dev/null || true
  [ ${#bg_pids[@]} -gt 0 ] && wait "${bg_pids[@]}" 2>/dev/null || true
  bg_pids=()
  [ -n "$daemon_pid" ] && kill "$daemon_pid" 2>/dev/null || true
  [ -n "$daemon_pid" ] && wait "$daemon_pid" 2>/dev/null || true
  daemon_pid=""
}
# start_daemon <sandbox> <port> <env...>: the daemon of the sandbox.
start_daemon() {
  local sb=$1 port=$2 i
  shift 2
  printf '{"port": %s, "timeout_secs": 600}\n' "$port" >"$sb/config/sentinel/config.json"
  env "$@" "$sentinel" daemon >"$sb/daemon.log" 2>&1 &
  daemon_pid=$!
  for i in $(seq 50); do
    [ -s "$sb/config/sentinel/token" ] && curl -fs -o /dev/null -H "Authorization: Bearer $(cat "$sb/config/sentinel/token")" "http://127.0.0.1:$port/v1/health" && break
    sleep 0.2
  done
}
# Long enough for the card to fill both of its reserved lines and cut the excerpt in the
# middle of it (AJU-02), not a one-line snippet.
long_message="Revisei os tres modulos e ajustei o que estava divergente. O cache agora respeita o TTL configurado, e o teste de integracao cobre o caso de falha do banco. O guia de instalacao foi atualizado com os comandos novos, e os links quebrados foram corrigidos. Falta apenas validar o comportamento em producao depois do deploy."
# open_sessions <sandbox> <env...>: $sessions fake sessions on that daemon.
open_sessions() {
  local sb=$1 i src id
  shift
  for ((i = 1; i <= sessions; i++)); do
    id=medida-$i
    if [ "$i" -gt 3 ]; then
      case $(((i - 4) % 7)) in
        0) claude_finished "$sb" "$id" "$@" ;;
        1) opencode_event "$sb" "$id" session.execution.started "" "$@" ;;
        2) opencode_event "$sb" "$id" permission.asked "" "$@" ;;
        3) opencode_event "$sb" "$id" session.execution.succeeded "$long_message" "$@" ;;
        4) cursor_event "$sb" "$id" beforeSubmitPrompt "$@" ;;
        5) cursor_event "$sb" "$id" beforeSubmitPrompt "$@"; cursor_event "$sb" "$id" stop "$@" ;;
        6) opencode_event "$sb" "$id" form.created "" "$@" ;;
      esac
      sleep 0.5
      continue
    fi
    case $(((i - 1) % 3)) in
      0) src=$fixtures/permission_request.json ;;
      1) src=$sb/idle.json; sed 's/"notification_type": *"[^"]*"/"notification_type": "idle_prompt"/' "$fixtures/notification.json" >"$src" ;;
      2) src=$sb/prompt.json; printf '{"session_id": "x", "cwd": "/x", "hook_event_name": "UserPromptSubmit", "prompt": "medida"}\n' >"$src" ;;
    esac
    # The permission hook blocks until the request ends, so every hook runs in the background.
    sed -e "s/\"session_id\": *\"[^\"]*\"/\"session_id\": \"$id\"/" -e "s#\"cwd\": *\"[^\"]*\"#\"cwd\": \"/home/user/$id\"#" "$src" |
      env "$@" ORCA_WORKTREE_ID="$id" ORCA_PANE_KEY="ab-1:2f" "$work/bin/claude" "$id" "$sentinel" hook >/dev/null 2>&1 &
    bg_pids+=($!)
    sleep 0.5
  done
}
# claude_finished <sandbox> <id> <env...>: one Claude session in Terminou.
claude_finished() {
  local sb=$1 id=$2
  shift 2
  printf '{"session_id": "%s", "transcript_path": "/home/user/.claude/projects/%s/t.jsonl", "cwd": "/home/user/%s", "permission_mode": "default", "hook_event_name": "Stop", "stop_hook_active": true, "last_assistant_message": "%s", "background_tasks": [], "session_crons": []}\n' \
    "$id" "$id" "$id" "$long_message" >"$sb/stop-$id.json"
  env "$@" ORCA_WORKTREE_ID="$id" ORCA_PANE_KEY="ab-1:2f" "$work/bin/claude" "$id" "$sentinel" hook <"$sb/stop-$id.json" >/dev/null 2>&1 || true
}
# opencode_event <sandbox> <id> <type> <text> <env...>: the plugin's envelope, from the
# fixture of the real payload. A permission request blocks, so it stays in the background.
opencode_event() {
  local sb=$1 id=$2 type=$3 text=$4 body
  body=$sb/opencode-$id-$type.json
  python3 - "$fixtures/agents/opencode/2.6.5/$type.json" "$id" "$text" >"$body" <<'PY'
import json, sys
fixture, id, text = sys.argv[1:]
event = json.load(open(fixture))
event["id"] = f"evt_{id}_{event['type']}"
data = event["data"]
if "form" in data:
    data["form"]["sessionID"] = id
else:
    data["sessionID"] = id
if event["type"] == "permission.asked":
    data["id"] = f"per_{id}"
print(json.dumps({"event": event, "directory": f"/home/user/{id}", "text": text}))
PY
  curl -s -o /dev/null -H "Authorization: Bearer $(cat "$sb/config/sentinel/token")" \
    -H 'Content-Type: application/json' --data-binary @"$body" \
    "http://127.0.0.1:$(sed -n 's/.*"port": *\([0-9]*\).*/\1/p' "$sb/config/sentinel/config.json")/v1/agents/opencode/event" &
  bg_pids+=($!)
}
# cursor_event <sandbox> <id> <beforeSubmitPrompt|stop> <env...>: the Cursor hook.
cursor_event() {
  local sb=$1 id=$2 event=$3
  shift 3
  sed -e "s/\"\(session_id\|conversation_id\)\": *\"[^\"]*\"/\"\1\": \"$id\"/" \
    -e "s/\"generation_id\": *\"[^\"]*\"/\"generation_id\": \"gen-$id\"/" \
    -e "s#\"/tmp/p\"#\"/home/user/$id\"#" "$fixtures/agents/cursor/2026.12.23-045d656/$event.json" |
    env "$@" "$sentinel" hook --agent cursor >/dev/null 2>&1 || true
}
# open_finished <sandbox> <env...>: $finished sessions in Terminou, each with a long last message.
open_finished() {
  local sb=$1 i id
  shift
  for ((i = 1; i <= finished; i++)); do
    id="fim-$i"
    printf '{"session_id": "%s", "transcript_path": "/home/user/.claude/projects/%s/t.jsonl", "cwd": "/home/user/%s", "permission_mode": "default", "hook_event_name": "Stop", "stop_hook_active": true, "last_assistant_message": "%s", "background_tasks": [], "session_crons": []}\n' \
      "$id" "$id" "$id" "$long_message" >"$sb/stop-$i.json"
    env "$@" "$sentinel" hook <"$sb/stop-$i.json" >/dev/null 2>&1 || true
    sleep 0.4
  done
}

count_sessions() { # sandbox port
  curl -fs -H "Authorization: Bearer $(cat "$1/config/sentinel/token")" "http://127.0.0.1:$2/v1/sessions" |
    python3 -c 'import collections,json,sys
s=json.load(sys.stdin)["sessions"]
def by(k):
    c=collections.Counter(x[k] for x in s)
    return ",".join(f"{v}={c[v]}" for v in sorted(c))
ws = sum(1 for x in s if x.get("workspace"))
print(len(s), sum(len(x["pending"]) for x in s), by("agent") + ";" + by("state") + f";workspace={ws}")'
}
cleanup() {
  [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  stop_sessions
  perf_bus_stop
  rm -rf "$work"
}
trap cleanup EXIT
monitors=$(perf_monitors)
perf_bus_start "$work/bus"

declare -a RSS PSS PRIV SHR ANON SWAP ANONSWAP RENDERERS SCALES SIZES HELD
for ((n = 1; n <= runs; n++)); do
  port=$(perf_free_port)
  perf_sandbox "$work/sb$n" "$port"
  env_args=(XDG_CONFIG_HOME="$work/sb$n/config" XDG_STATE_HOME="$work/sb$n/state" ORCA_CLI_BIN_DIR="$orca_dir" "${PERF_BUS_ENV[@]}")
  [ -n "$renderer" ] && env_args+=(GSK_RENDERER="$renderer")
  [ -n "$size" ] && env_args+=(SENTINEL_MINIMAL_SIZE="$size")
  [ ${#extra_env[@]} -gt 0 ] && env_args+=("${extra_env[@]}")
  [ "$sessions" -eq 0 ] && [ "$finished" -eq 0 ] || start_daemon "$work/sb$n" "$port" "${env_args[@]}"
  env "${env_args[@]}" "$bin" >"$work/out$n" 2>"$work/err$n" &
  pid=$!
  perf_wait_mapped "$pid" 30 || { echo "run $n: a janela não mapeou em 30 s" >&2; cat "$work/err$n" >&2; exit 1; }
  if [ "$sessions" -gt 0 ] || [ "$finished" -gt 0 ]; then
    sleep 3 # the widget connects to the daemon
    [ "$sessions" -eq 0 ] || open_sessions "$work/sb$n" "${env_args[@]}"
    [ "$finished" -eq 0 ] || open_finished "$work/sb$n" "${env_args[@]}"
  fi
  sleep "$settle"
  kill -0 "$pid" 2>/dev/null || { echo "run $n: o processo morreu" >&2; cat "$work/err$n" >&2; exit 1; }
  read -r rss pss priv shr anon < <(perf_mem "$pid")
  # The limit of AD-032 is Anonymous + Swap: a loaded host swaps the container's pages out.
  swap=$(awk '/^Swap:/ {print $2}' "/proc/$pid/smaps_rollup")
  perf_smaps "$pid" "$exe" >"$work/smaps$n"
  # Renderer: the binary's own report, else inferred from the mapped libraries. A forced renderer
  # (--renderer, GSK_RENDERER) is always recorded beside it, so the inference can be checked
  # against a forced run of the same binary.
  # The widget's own line (`sentinel-widget: renderer=… modo=…`) counts as its report.
  r=$(sed -n -e 's/^renderer=//p' -e 's/^sentinel-widget: renderer=//p' "$work/err$n" | head -1)
  if [ -z "$r" ]; then
    if grep -qE 'libvulkan|vulkan' "/proc/$pid/maps"; then r="vulkan (inferido)"
    elif grep -qE 'libEGL|libGL|/dri/' "/proc/$pid/maps"; then r="gl (inferido)"
    else r="cairo (inferido)"; fi
  fi
  [ -n "$renderer" ] && r="$r [forçado: GSK_RENDERER=$renderer]"
  s=$(sed -n 's/^scale=//p' "$work/err$n" | head -1)
  if [ -z "$s" ]; then
    if [ -n "${GDK_SCALE:-}" ]; then s="$GDK_SCALE (GDK_SCALE)"
    else s=$(printf "%s\n" "$monitors" | sed -n 's/.*@0,0=\([0-9.]*\).*/\1 (GNOME, monitor em 0,0)/p'); s=${s:-n/d}; fi
  fi
  # Mapped window size, as X reports it (device pixels): the render surfaces scale with it.
  read -r _ sz < <(perf_find_window "$pid" || echo "- n/d")
  if [ "$sessions" -gt 0 ] || [ "$finished" -gt 0 ]; then
    read -r held pending agents < <(count_sessions "$work/sb$n" "$port")
    HELD+=("$held sessões ($agents), $pending pedido(s) pendente(s)")
  fi
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  pid=""
  stop_sessions
  RSS+=("$rss"); PSS+=("$pss"); PRIV+=("$priv"); SHR+=("$shr"); ANON+=("$anon"); SWAP+=("$swap"); ANONSWAP+=("$((anon + swap))")
  RENDERERS+=("$r"); SCALES+=("$s"); SIZES+=("$sz")
  echo "run $n/$runs: rss=$rss pss=$pss private=$priv shared=$shr anonymous=$anon swap=$swap renderer=$r escala=$s janela=$sz" >&2
done

fmt() { read -r m lo hi < <(perf_stats "$@"); printf '%s (%s–%s)' "$m" "$lo" "$hi"; }
uniq_join() { printf '%s\n' "$@" | sort | uniq -c | sort -nr | awk '{c=$1; $1=""; sub(/^ /,""); printf "%s%s", (NR>1?", ":""), $0 (c<'"$runs"' ? " ×" c : "")}'; }

echo "## $label"
echo
echo "Monitores (escala por monitor; a janela abre em 0,0): $monitors"
echo
[ ${#extra_env[@]} -gt 0 ] && { echo "Variáveis de ambiente extras: ${extra_env[*]}"; echo; }
if [ "$sessions" -gt 0 ] || [ "$finished" -gt 0 ]; then
  echo "Sessões no daemon do sandbox na hora da leitura: $(printf '%s\n' "${HELD[@]}" | sort -u | paste -sd';')"
  echo
fi
echo "$runs execução(ões); valores em KiB: mediana (mín–máx)."
echo
echo "| Rss | Pss | Private | Shared | Anonymous | Swap | Anonymous + Swap | renderer | escala | janela |"
echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
echo "| $(fmt "${RSS[@]}") | $(fmt "${PSS[@]}") | $(fmt "${PRIV[@]}") | $(fmt "${SHR[@]}") | $(fmt "${ANON[@]}") | $(fmt "${SWAP[@]}") | $(fmt "${ANONSWAP[@]}") | $(uniq_join "${RENDERERS[@]}") | $(uniq_join "${SCALES[@]}") | $(uniq_join "${SIZES[@]}") |"
echo

# Decomposition from the run whose RSS is the median (lower median for an even count).
mid=$(printf '%s\n' "${!RSS[@]}" | while read -r i; do echo "${RSS[$i]} $i"; done | sort -n | awk '{i[NR]=$2} END {print i[int((NR+1)/2)]}')
echo "Decomposição da execução $((mid + 1)) (a de RSS mediano), RSS por classe:"
echo
echo "| Classe | RSS KiB |"
echo "| --- | --- |"
awk -F'\t' '{t[$1] += $3} END {for (c in t) printf "| %s | %d |\n", c, t[c]}' "$work/smaps$((mid + 1))" | sort -t'|' -k3,3nr
echo
echo "Top 10 por RSS:"
echo
echo "| Classe | Mapeamento | RSS KiB | Mapeamentos |"
echo "| --- | --- | --- | --- |"
head -10 "$work/smaps$((mid + 1))" | awk -F'\t' '{printf "| %s | %s | %d | %d |\n", $1, $2, $3, $4}'
