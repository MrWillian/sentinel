---
name: verify-sentinel
description: Drive the real Sentinel desktop notifier (daemon, Claude Code hook, freedesktop notifications, CLI and the GTK4 widget) in an isolated instance and capture proof. Use when verifying a change to Sentinel, reproducing a report about notifications, permission decisions, the widget or `sentinel install`, or when a check needs evidence that the app behaves this way for a user.
---

# Verify Sentinel

Sentinel is a Linux desktop notifier for Claude Code: a user-space daemon on
`127.0.0.1`, a `sentinel hook` bridge that Claude Code pipes JSON into,
freedesktop notifications with buttons, a `sentinel status` CLI and the
`sentinel-widget` GTK4 window. The user's surface is the notification buttons
and the widget; the hook is what triggers everything.

`control-sentinel` runs one throwaway instance of all of that: a private D-Bus
session, a stand-in notification server that records what was shown and can
press its buttons, and a daemon on a free port with its own `HOME`. It never
touches the user's installed Sentinel, their `~/.claude/settings.json` or their
systemd units.

```sh
.cursor/skills/verify-sentinel/control-sentinel          # usage
```

Read [`features/README.md`](features/README.md) before driving anything. It is
the maintained map of what a user can do and how to prove each one.

## Launch

```sh
dev/cargo build --release -p sentinel -p sentinel-widget   # builds in Docker, ~1 min cold
.cursor/skills/verify-sentinel/control-sentinel up
```

`up` is ready when it prints `run:`, `port:` and `artifacts:`; it only returns
after `GET /v1/health` answered `200` with the instance's token, so the daemon
is usable, not merely started. It creates:

- `/tmp/sentinel-verify/<run-id>/` — `home/` (the instance's `HOME`,
  `XDG_CONFIG_HOME`, `XDG_STATE_HOME`), the private bus socket, the pid files
  and the notification log.
- `.verify/<run-id>/` in the repo — the evidence directory, printed as
  `artifacts:`. Nothing in `down` removes it.
- `bin/systemctl` on the instance `PATH` — a shim that logs its arguments and
  exits `0`, so `sentinel install` cannot restart the real user daemon.

Requirements: `docker` (for the build), `dbus-daemon`, `dbus-send`, `curl`,
`jq`, and `/usr/bin/python3` with `python3-dbus` and `python3-gi`. The widget
also needs `xwininfo` and `import` (ImageMagick) and a session with `DISPLAY`.

Tear down with `control-sentinel down`.

## Doctor

```sh
.cursor/skills/verify-sentinel/control-sentinel doctor
```

Read-only. It prints the run id, whether the bus, the notification stand-in and
the daemon are alive, that the daemon pid really is `target/release/sentinel`,
that the port is a `LISTEN` of this uid, `health` `200` with the token and `401`
without it, who owns `org.freedesktop.Notifications` on the private bus, the
token file mode, and the artifacts path. Run it first whenever anything looks
off; `doctor: FAIL` means stop and fix the instance, not the app.

## Drive

Every command below acts on the instance that `up` started (pointer:
`/tmp/sentinel-verify/current`, or set `SENTINEL_RUN`).

| What a user does | Command |
| --- | --- |
| Claude Code fires a hook | `control-sentinel hook events/stop.json` |
| …a hook that blocks on an answer | `job=$(control-sentinel hook-start events/permission-bash.json)` |
| …and what Claude Code receives back | `control-sentinel hook-wait "$job" 30` |
| waits for the notification to appear | `control-sentinel wait-notify 1 10` |
| presses a notification button | `control-sentinel click 1 approve` |
| closes the notification | `control-sentinel dismiss 1` |
| runs the CLI | `control-sentinel cli -- status` |
| opens the widget | `control-sentinel widget-start` |
| acts through the widget's own contract | `control-sentinel api POST /v1/requests/r-1/decision '{"action":"approve"}'` |

Stable handles: notification ids come from the `notify` lines, action keys are
`approve`, `deny`, `always` (permission) and `open`, `dismiss` (status);
request ids come from `GET /v1/sessions`. Hook payloads live in
[`events/`](events/) — `permission-bash.json` (suggests an allow rule, so the
third button appears), `permission-no-rule.json` (`setMode` only, two buttons),
`prompt-submit.json`, `stop.json`, `notification-idle.json`. Edit a copy rather
than the originals when a journey needs other text.

## Evidence

Everything goes to the artifacts directory (`control-sentinel artifacts`).
`down` copies `daemon.log`, `notifyd.log`, `widget.log`, `notifications.jsonl`,
`events.jsonl`, `claude-settings.json`, `systemctl.log` and `env.sh` into it.
Screenshots land there directly (`control-sentinel shot <name>`).

Proof standards for this app:

- Drive the user path: a permission decision is proved by `click`, never by
  `POST /v1/requests/<id>/decision` — that route is the *widget's* path and only
  proves the widget.
- Capture the action and the result: the `notify` line with its `actions`, the
  `click` line, **and** what `sentinel hook` wrote to stdout for Claude Code.
- Check the side effects: `control-sentinel log` (`events.jsonl`) must hold the
  resolution with `decision`, `source` and `latency_ms`; `always` must also
  appear as `updatedPermissions` in the hook stdout.
- The only stand-in is the notification server. It is a production boundary:
  the daemon talks to whatever owns `org.freedesktop.Notifications` on the
  session bus, and the stand-in emits the same `ActionInvoked` and
  `NotificationClosed` signals GNOME does. Nothing else is faked, except
  `systemctl`, which is logged instead of run.
- A widget *button press* is not scriptable here (see the feature file). Report
  it as unverified rather than substituting the HTTP route and calling it a
  widget proof.

## Cleanup

```sh
.cursor/skills/verify-sentinel/control-sentinel widget-stop   # if it was started
.cursor/skills/verify-sentinel/control-sentinel down
```

`down` kills only the pids this run recorded (widget, daemon, notification
stand-in, bus) — never by process name — archives the logs into
`.verify/<run-id>/` and removes `/tmp/sentinel-verify/<run-id>/`. The evidence
survives. Run `down` after a failed attempt too, so a broken try does not leave
a daemon on a port or a dbus-daemon behind. `/tmp/sentinel-verify/` and
`.verify/` are gitignored.

Two instances can run side by side: each `up` takes a free port, its own bus and
its own `HOME`. Only one is the "current" one, so drive a second instance by
exporting `SENTINEL_RUN=/tmp/sentinel-verify/<other-run-id>`.

## Helpers

- `control-sentinel` — everything above; `control-sentinel help` lists it.
- `notifyd.py <log.jsonl> <ready-file>` — the stand-in notification server. It
  is started by `up`; run it by hand only when debugging the bus.
- `events/*.json` — Claude Code hook payloads.

## Maintenance

Keep `features/` honest as the app changes: `/maintain-verification-skill`.
