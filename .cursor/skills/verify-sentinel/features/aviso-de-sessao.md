# Aviso de sessão

When a Claude Code session ends a turn (`Stop`) or starts waiting for the user
(`Notification`), Sentinel shows one status banner per session with the last
message and the buttons `Abrir sessão` and `Dispensar`. A newer event replaces
the session's banner instead of stacking a second one.

## Sub-features

- `aviso-stop` shows the end-of-turn banner with the assistant's last message.
- `aviso-waiting` shows the waiting banner for `idle_prompt`,
  `elicitation_dialog`, `elicitation_url_dialog` and `agent_needs_input`.
- `aviso-replace` replaces the session's visible banner on the next event
  (same notification id, `replaces_id` set).
- `aviso-open` `Abrir sessão` focuses the terminal on X11; on Wayland it hands
  the directory over instead (AD-003).
- `aviso-dismiss` `Dispensar` closes the banner and lets the next event show a
  fresh one.
- `aviso-quiet` `permission_prompt` notifications and unknown event types
  produce no banner.

## How to get to it (user POV)

- Claude Code finishes a turn: its `Stop` hook pipes JSON into `sentinel hook`.
- Claude Code waits for the user: its `Notification` hook does the same.
- The user presses `Abrir sessão` or `Dispensar` on the banner, or closes it.

## Driving it with control-sentinel

Preconditions:

- `control-sentinel doctor` reports `doctor: ok`.
- `/tmp/sentinel-verify-demo` exists if the journey covers `Abrir sessão`:
  `mkdir -p /tmp/sentinel-verify-demo`.

- **Turn ends.** Run
  `control-sentinel hook .cursor/skills/verify-sentinel/events/stop.json`. It
  returns immediately (the daemon answers `202` before notifying).
- **Banner appears.** Run `control-sentinel wait-notify 1 10`. The line has
  `"summary": "sentinel-verify-demo"`, the body
  `Terminei a refatoração do render e os testes passam.`, `"urgency": 1` and
  `"actions": [["open","Abrir sessão"],["dismiss","Dispensar"]]`.
- **A second event replaces it.** Run
  `control-sentinel hook .cursor/skills/verify-sentinel/events/notification-idle.json`
  and `control-sentinel notifications | tail -1`. The new line keeps the same
  `"id"`, sets `"replaces_id"` to it, and the body is
  `Claude está esperando sua resposta`.
- **Session state follows.** Run `control-sentinel api GET /v1/sessions`. The
  session's `state` is `esperando` and `last_event` is `Notification`.
- **User presses Abrir sessão.** Run `control-sentinel click <id> open`. On a
  Wayland session the observable result is a second notification with no
  buttons whose body is `Sessão em /tmp/sentinel-verify-demo`; on X11 the
  terminal window is raised instead and no such notification appears.
- **User presses Dispensar.** Fire `stop.json` again, then
  `control-sentinel click <new-id> dismiss`. `notifications` records the click
  and a `close_called` for the same id.
- **A later event shows a fresh banner.** Fire `stop.json` once more. The new
  `notify` line has `"replaces_id": 0` and a new id, proving the dismissed
  banner was forgotten.
- **Side effect.** `control-sentinel log` holds one line per event with
  `"event":"Stop"` / `"event":"Notification"` and no `decision`.
- **Proof.** `notifications.jsonl` and `events.jsonl` from the run's
  `.verify/<run-id>/`.

## Gotchas

- The notification's `Dispensar` only closes the banner. It does **not** set the
  session to `dispensada` — that is the widget's `Dispensar`, which calls
  `POST /v1/sessions/<id>/dismiss`. Check the right side effect for the entry
  point you drove.
- `Abrir sessão` is best-effort by decision (AD-003). On Wayland the window is
  never raised; a journey that expects focus must run on an X11 session and say
  so.
- `control-sentinel click <id> open` adds a notification of its own on Wayland,
  so the next `wait-notify` count includes it.
- A `Notification` event whose `notification_type` is `permission_prompt`
  produces nothing. An empty notification log there is correct behavior.
- `Stop` with no `last_assistant_message` falls back to the transcript file and,
  failing that, to the text `Turno encerrado`. The fixture's
  `transcript_path` does not exist, which is the fallback path.
- A connected widget or `control-sentinel stream` does not suppress status
  banners — only permission requests are held back.
