# Pedido de permissão

When Claude Code is about to ask for permission, Sentinel shows a desktop
notification naming the session, the tool and the command, with `Aprovar`,
`Negar` and — only when Claude suggested an allow rule — `Sempre permitir`. The
button the user presses becomes the answer Claude Code acts on; no answer within
the configured timeout means Claude Code asks in the terminal as usual.

## Sub-features

- `perm-show` shows one notification per request, with the session name as
  summary and `<tool>: <subject>` in the body.
- `perm-approve` turns `Aprovar` into `{"behavior":"allow"}`.
- `perm-deny` turns `Negar` into `{"behavior":"deny"}` with the message
  `Negado pelo usuário na notificação`.
- `perm-always` turns `Sempre permitir` into an allow plus `updatedPermissions`
  carrying the rule, destination `userSettings`.
- `perm-two-buttons` hides `Sempre permitir` when the suggestions hold no
  `addRules`/`allow` rule.
- `perm-timeout` answers nothing after `timeout_secs` and closes the
  notification.
- `perm-log` records every resolution in `events.jsonl`.

## How to get to it (user POV)

- Claude Code runs a tool that needs permission; its `PermissionRequest` hook
  pipes the request JSON into `sentinel hook`.
- The user presses a button on the notification the desktop shows.
- The same request is also visible in `sentinel status` and in the widget while
  it is pending.

## Driving it with control-sentinel

Preconditions:

- `control-sentinel doctor` reports `doctor: ok`.
- No widget and no other `GET /v1/stream` client is connected; while one is, the
  daemon deliberately stays quiet and no notification appears.
- `SENTINEL_TIMEOUT_SECS` is the instance's `timeout_secs` (default 20 s), so a
  timeout journey takes that long.

- **Claude asks.** Fire the request the way the hook does. Run
  `job=$(control-sentinel hook-start .cursor/skills/verify-sentinel/events/permission-bash.json aprovar)`.
  The command returns at once with the job id.
- **Notification appears.** Run `control-sentinel wait-notify 1 10`. The line
  has `"summary": "sentinel-verify-demo"`, `"body"` starting with
  `Bash: rm -rf build/`, `"urgency": 2` and
  `"actions": [["approve","Aprovar"],["deny","Negar"],["always","Sempre permitir"]]`.
- **The request is visible meanwhile.** Run `control-sentinel cli -- status`.
  It lists the session with `pendentes: 1` and `- Bash: rm -rf build/`.
- **User presses Aprovar.** Run `control-sentinel click 1 approve`. The reply is
  `string "ok"` and a `click` line is recorded.
- **Claude Code receives the answer.** Run `control-sentinel hook-wait aprovar 15`.
  Exit code `0` and stdout
  `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}`.
- **Side effect.** Run `control-sentinel log`. The line has
  `"decision":"allow"`, `"source":"notification"` and a `latency_ms` under the
  timeout. `control-sentinel notifications` shows `close_called` for the same id.
- **Negar.** Repeat with a new job and `control-sentinel click <id> deny`. Stdout
  is `{"behavior":"deny","message":"Negado pelo usuário na notificação"}` inside
  `hookSpecificOutput`.
- **Sempre permitir.** Repeat and `control-sentinel click <id> always`. Stdout
  carries `"updatedPermissions":[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"rm -rf build/"}],"behavior":"allow","destination":"userSettings"}]`.
- **No rule, two buttons.** Run
  `job=$(control-sentinel hook-start .cursor/skills/verify-sentinel/events/permission-no-rule.json semregra)`
  and `control-sentinel wait-notify <n> 10`. `actions` holds only `approve` and
  `deny`, and `control-sentinel click <id> always` answers
  `string "notification <id> has no action always"`.
- **Timeout.** Start a job, let it run without clicking, then
  `control-sentinel hook-wait <job> 40`. Exit `0`, empty stdout, and the log line
  has `"decision":null`, `"source":"timeout"`.
- **Proof.** Keep `notifications.jsonl` and `events.jsonl` (both copied into
  `.verify/<run-id>/` by `down`) plus the `hook-wait` output of each journey.

## Gotchas

- Start the hook with `hook-start`, not `hook`: `sentinel hook` blocks until the
  decision or the timeout, and a plain `$(control-sentinel hook ...)` would hold
  the whole shell.
- Notification ids are global to the run and increase with every notification,
  including status banners. Read the id from `wait-notify`, never assume `1`.
- `wait-notify <n>` counts *all* notify lines in the run, so pass the running
  total, not `1`, after the first one.
- A connected widget or `control-sentinel stream` suppresses the notification by
  design. If no notification appears, check for a stream client before blaming
  the daemon.
- `Sempre permitir` only shows when a suggestion is `addRules` with
  `behavior: allow`; a `setMode`-only suggestion is not enough.
- The decision is answered once. A second click on the same id does nothing and
  the daemon has already called `CloseNotification`.
- The hook never fails for Claude Code: a broken instance also yields exit `0`
  and empty stdout. Empty stdout alone does not prove a timeout — read the log
  line's `source`.
