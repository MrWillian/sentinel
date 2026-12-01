# Status no terminal

`sentinel status` prints the sessions the daemon knows about — name, directory,
last event and the pending permission requests — or says `daemon parado` and
exits `1` when it cannot reach a daemon of its own user.

## Sub-features

- `status-empty` prints `Nenhuma sessão ativa.` and exits `0` with no sessions.
- `status-list` prints one block per session with `diretório`, `último evento`
  and `pendentes`.
- `status-pending` prints one `- <tool>: <subject>` line per pending request,
  truncated the way the notification is.
- `status-down` prints `daemon parado` and exits `1` when no daemon listens.
- `status-other-uid` prints `porta <n> pertence a outro usuário` and exits `1`
  when the port belongs to somebody else, without sending the token.

## How to get to it (user POV)

- Run `sentinel status` in a terminal with `~/.local/bin` on `PATH`.

## Driving it with control-sentinel

Preconditions:

- `control-sentinel doctor` reports `doctor: ok`.
- `control-sentinel cli -- status` runs the same binary against the instance's
  config, token and port; the user's real daemon is never consulted.

- **No sessions yet.** Run `control-sentinel cli -- status`. Stdout is
  `Nenhuma sessão ativa.` and the exit code is `0`.
- **A session appears.** Run
  `control-sentinel hook .cursor/skills/verify-sentinel/events/prompt-submit.json`
  then `control-sentinel cli -- status`. The block names the session
  `sentinel-verify-demo`, `diretório: /tmp/sentinel-verify-demo`,
  `último evento: UserPromptSubmit`, `pendentes: 0`.
- **A pending request shows up.** Run
  `job=$(control-sentinel hook-start .cursor/skills/verify-sentinel/events/permission-bash.json st)`,
  then `control-sentinel cli -- status`. The same block now reads
  `último evento: PermissionRequest`, `pendentes: 1` and lists
  `- Bash: rm -rf build/`. Resolve the job before moving on:
  `control-sentinel click <id> approve` and `control-sentinel hook-wait "$job" 15`.
- **Daemon down.** Run `control-sentinel daemon-stop`, then
  `control-sentinel cli -- status`. Stdout is `daemon parado` and the exit code
  is `1`. Restore with `control-sentinel daemon-start`.
- **Proof.** Keep each command, its stdout and its exit code. Pair the pending
  listing with the matching `/v1/sessions` body from
  `control-sentinel api GET /v1/sessions` as the second view of the same state.

## Gotchas

- Read the exit code, not just the text: `daemon parado` with exit `0` would be
  a failure.
- The session name is the last segment of `cwd`, with a suffix when two sessions
  share a folder name, so expect `sentinel-verify-demo (veri)` once the second
  fixture session exists.
- Restarting the daemon (`daemon-stop` + `daemon-start`) empties the session
  list: state lives in memory only. Re-fire the hooks a journey needs.
- Sessions expire after `session_ttl_mins` (60 in this instance) without an
  event, so a long run can lose an idle session.
- `status-other-uid` cannot be driven here: it needs a `LISTEN` on the
  instance's port owned by a different uid. Report it as unverified rather than
  faking the port check.
