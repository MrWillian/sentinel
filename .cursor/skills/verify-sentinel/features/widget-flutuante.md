# Widget flutuante

`sentinel-widget` is a ~310 px GTK4 window listing every Claude Code session
with its state and time in that state. A pending request appears in its session
row with `Aprovar`, `Negar` and, when the daemon says `can_always`, `Sempre
permitir`. `Recolher` turns the window into the pill `N pendentes · M rodando`.
While the widget is connected, permission requests do not become desktop
notifications.

## Sub-features

- `widget-list` renders the sessions from `GET /v1/sessions` with the labels
  `Pede permissão`, `Esperando você`, `Rodando` and `Terminou`.
- `widget-stream` keeps the list live from `GET /v1/stream` (`snapshot`, then
  `session` and `request` events).
- `widget-quiet` suppresses the permission notification while a stream client is
  connected, and the daemon notifies again when the last one leaves.
- `widget-decide` turns `Aprovar` / `Negar` / `Sempre permitir` into
  `POST /v1/requests/<id>/decision`.
- `widget-race` shows `Já resolvido` for 2 s when the notification won, and the
  loser's call answers `409`.
- `widget-collapse` remembers position and collapsed mode in `widget.json`.
- `widget-session-actions` `Abrir sessão` calls
  `POST /v1/sessions/<id>/open`, `Dispensar` calls
  `POST /v1/sessions/<id>/dismiss` and moves the session to `dispensada`.
- `widget-down` shows `Daemon parado` when the port is not ours, the token is
  refused or the stream drops.

## How to get to it (user POV)

- The autostart entry `~/.config/autostart/sentinel-widget.desktop` opens it at
  login.
- Run `sentinel-widget` in the graphical session.
- With the window focused and a request selected: Enter approves, Esc denies,
  the arrow keys change the selected request.

## Driving it with control-sentinel

Preconditions:

- `control-sentinel doctor` reports `doctor: ok`.
- A graphical session with `DISPLAY` set; the widget asks for `GDK_BACKEND=x11`
  and runs through XWayland on Wayland.
- `xwininfo` and `import` (ImageMagick) are installed.

- **Open it expanded.** Run `control-sentinel widget-state 120 120 false` then
  `control-sentinel widget-start`. The command returns only after a mapped
  window named `Sentinel` exists and prints its geometry (`310x420`).
- **It lists the sessions.** Run
  `control-sentinel hook .cursor/skills/verify-sentinel/events/prompt-submit.json`
  and `control-sentinel shot widget-sessoes`. The screenshot shows the session
  row; `control-sentinel api GET /v1/sessions` is the second view of the same
  state.
- **A pending request reaches the window.** Run
  `job=$(control-sentinel hook-start .cursor/skills/verify-sentinel/events/permission-bash.json widgetpedido)`
  then `control-sentinel shot widget-pedido`. The screenshot shows
  `Pede permissão`, the body `Bash: rm -rf build/` and the three buttons
  `Aprovar`, `Negar`, `Sempre permitir`.
- **Nothing was shown on the desktop.** Run `control-sentinel notifications`.
  No `notify` line was added while the widget was connected — that is
  `widget-quiet`.
- **Decide through the widget's contract.** Read the id with
  `control-sentinel api GET /v1/sessions | tail -1 | jq -r '.sessions[].pending[0].id'`
  and run
  `control-sentinel api POST /v1/requests/<id>/decision '{"action":"approve"}'`.
  The answer is `HTTP 200` with `{"ok":true}`, and
  `control-sentinel hook-wait "$job" 15` prints the `allow` decision Claude Code
  receives. This proves the route the widget's button calls, **not** the button
  itself (see Gotchas).
- **The loser gets 409.** With a fresh pending request, resolve it once, then
  repeat the same `POST`. The second answer is `HTTP 409`.
- **Session actions.** Run
  `control-sentinel api POST /v1/sessions/verify-s1/dismiss` — `HTTP 200`, and
  `GET /v1/sessions` reports the session as `dispensada` unless it is `rodando`.
  `control-sentinel api POST /v1/sessions/verify-s1/open` answers `HTTP 202`; an
  unknown id answers `404`.
- **Stream without the window.** Run `control-sentinel stream 5` and read the
  file it prints: the first event is `snapshot`, then `session` and `request`
  events as hooks fire.
- **Daemon parado.** With the widget open, run `control-sentinel daemon-stop`,
  `control-sentinel shot widget-daemon-parado`, then
  `control-sentinel daemon-start`. The screenshot shows `Daemon parado`.
- **Cleanup.** Run `control-sentinel widget-stop` before `control-sentinel down`.
- **Proof.** The screenshots in `.verify/<run-id>/`, each paired with the
  `GET /v1/sessions` body captured at the same moment.

## Gotchas

- Pressing a widget button is not scriptable on this machine: there is no
  `xdotool` and the Wayland session gives no synthetic input; the AT-SPI route
  was already found unreliable for this window (see `.specs/features/notificador-mvp/verification.md`, C64).
  Drive the HTTP route for the decision logic and report the GUI press as
  unverified. Never report it as verified through the route.
- The window can take up to a minute to map on a cold XWayland start, which is
  why `widget-start` waits that long. Do not shorten it.
- `widget-start` must come after `widget-state`: the placement file is read at
  startup, and a widget that already saved `collapsed: true` reopens as the
  pill and the screenshot will be 310x96.
- The widget is a stream client, so permission notifications stay hidden while
  it runs. A journey about notifications must stop it first.
- `shot` captures the window named exactly `Sentinel`; the 1x1
  `sentinel-widget` window in the tree is the X11 group leader, not the UI.
- A release widget uses ~158 MB RSS against an 80 MB target (measured
  2026-11-29). Treat memory as a known failing measurement, not a new finding.
- `Dispensar` on a `rodando` session answers `200` and changes nothing by
  design; only `esperando` and `terminou` become `dispensada`.
