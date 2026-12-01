# Sentinel verification map

This directory is the maintained source for verifying Sentinel's user-facing
behavior. Read this index before driving the app, then follow the matching
feature file as the recipe.

## Baseline preconditions

- Build once: `dev/cargo build --release -p sentinel -p sentinel-widget`.
- Start the instance with `control-sentinel up`. It owns a free port, a private
  D-Bus session, a stand-in notification server and its own `HOME`.
- Run `control-sentinel doctor` and require `doctor: ok` before driving.
- The instance starts with no sessions and no `~/.claude/settings.json`. A
  journey that needs a session creates it by firing a hook event.
- Never drive an instance this run did not start, and never run `sentinel
  daemon`, `sentinel install` or `sentinel-widget` outside `control-sentinel`:
  those reach the user's real token, settings, systemd unit and port 7777.

## Driving conventions

- Start every recipe from a fresh `up` unless its preconditions say otherwise.
- Treat every command as literal. Quoted button labels, action keys and JSON
  shapes are what the app actually uses.
- A hook that blocks for an answer (`PermissionRequest`) runs through
  `hook-start` / `hook-wait`; a fire-and-forget hook (`Stop`, `Notification`,
  `UserPromptSubmit`) runs through `hook`.
- Address notifications by the id in their `notify` line and buttons by their
  action key, never by position.
- Sessions are keyed by `session_id` in the hook payload, so reuse
  `verify-s1`/`verify-s2` to keep a journey on one session.
- Paths in the fixtures point at `/tmp/sentinel-verify-demo`; it does not need
  to exist unless the journey is about `Abrir sessão`.

## Proof and skip reporting

- Capture the user action and the result: the `notify` line (with `actions`),
  the `click` line, and what `sentinel hook` wrote to stdout for Claude Code.
- Capture the side effect: the matching line in `events.jsonl`
  (`control-sentinel log`) with `decision`, `source` and `latency_ms`.
- UI proof for the widget is a screenshot from `control-sentinel shot <name>`
  plus the `GET /v1/sessions` body that the window is rendering.
- CLI proof is the command, its stdout and its exit code.
- Record the feature file and the entry point used with every artifact. All of
  them live in the run's `.verify/<run-id>/` directory.
- A path that cannot be driven here (a widget button press) is reported as
  unverified, with the reason. Do not substitute the HTTP route for it and call
  the widget verified.

## Feature entry contract

Each feature file opens with an H1 and one paragraph of user-visible behavior,
then exactly four H2 sections: `Sub-features`, `How to get to it (user POV)`,
`Driving it with control-sentinel`, `Gotchas`.

## Features

- [Pedido de permissão](./pedido-de-permissao.md) — the notification with
  Aprovar / Negar / Sempre permitir and the answer Claude Code receives.
- [Aviso de sessão](./aviso-de-sessao.md) — the Stop and Notification banners
  with Abrir sessão / Dispensar.
- [Status no terminal](./status-no-terminal.md) — `sentinel status`.
- [Widget flutuante](./widget-flutuante.md) — the GTK4 window, its stream and
  its decisions.
- [Instalar e desinstalar](./instalar-e-desinstalar.md) — `sentinel install`
  and `sentinel uninstall`.
