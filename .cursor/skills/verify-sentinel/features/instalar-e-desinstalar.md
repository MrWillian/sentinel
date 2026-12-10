# Instalar e desinstalar

`sentinel install` copies the binary to `~/.local/bin/sentinel`, writes the
Sentinel hooks into `~/.claude/settings.json` (keeping everything already
there, after a timestamped backup), writes and enables the systemd user unit,
and warns instead of failing when something is off. `sentinel uninstall` puts
the settings back and removes what install added.

## Sub-features

- `install-binary` places the binary at `~/.local/bin/sentinel`, mode `0755`.
- `install-hooks` adds `PermissionRequest`, `Stop`, `Notification` and
  `UserPromptSubmit` handlers pointing at that absolute path.
- `install-preserve` keeps the user's other hooks, permissions and settings, and
  writes a timestamped backup first.
- `install-token` creates `~/.config/sentinel/token`, 32 random bytes as hex,
  mode `0600`.
- `install-unit` writes `~/.config/systemd/user/sentinel.service` and runs
  `systemctl --user daemon-reload`, `enable`, `restart`.
- `install-autostart` writes `~/.config/autostart/sentinel-widget.desktop` when
  the installed `sentinel-widget` is beside the *installed* binary; install
  places it there itself, from the one beside the running `sentinel`.
- `install-warn` warns about `~/.local/bin` missing from `PATH`, an old or
  unknown Claude Code, a failing `systemctl`, and the widget: `widget não
  carrega` when it exists but does not load on this host, `widget não
  encontrado, autostart não criado` when there is none, and `widget não
  atualizado` when a widget was already installed and the source had none
  beside the `sentinel` being installed.
- `install-reject` refuses an invalid `settings.json` without writing anything.
- `uninstall-restore` restores the pre-install settings (except allow rules the
  user accumulated), removes the unit, the autostart entry with its two hicolor
  icons (`scalable/apps/sentinel.svg` and `128x128/apps/sentinel.png`), and both
  binaries at `~/.local/bin/sentinel` and `~/.local/bin/sentinel-widget`.

## How to get to it (user POV)

- Run `./install.sh` in the checkout: it builds in Docker and runs
  `sentinel install`.
- Run `sentinel install` or `sentinel uninstall` directly.

## Driving it with control-sentinel

Preconditions:

- `control-sentinel doctor` reports `doctor: ok`.
- The instance `HOME` is `/tmp/sentinel-verify/<run-id>/home` and its `PATH`
  starts with the run's `bin/`, where `systemctl` is a shim that logs its
  arguments and exits `0`. Every path below is inside that `HOME`.

- **Install.** Run `control-sentinel cli -- install`. Exit `0`, stdout names the
  binary and the settings file, stderr carries the warnings
  (`não está no PATH`; `widget não encontrado, autostart não criado` only when
  there is no widget anywhere; `widget não atualizado` only when a widget was
  already installed and the source has no `sentinel-widget` beside it, in which
  case the installed one is kept). From a checkout that built both, install
  places the widget next to the installed binary itself.
- **Hooks are registered.** Run `control-sentinel settings | jq '.hooks | keys'`.
  It lists `Notification`, `PermissionRequest`, `Stop`, `UserPromptSubmit`, and
  each command is the absolute `<home>/.local/bin/sentinel hook`.
- **Binary and unit.** Take the instance home with
  `home=$(control-sentinel env | sed -n 's/^HOME_DIR=//p')` and run
  `ls -l "$home/.local/bin/sentinel" "$home/.config/systemd/user/sentinel.service"`.
  The binary is mode `0755`; the unit's `ExecStart` is that same absolute path
  plus ` daemon`.
- **systemd was driven.** Run `control-sentinel systemctl-log`. It holds
  `--user daemon-reload`, `--user enable sentinel.service` and
  `--user restart sentinel.service`, in that order.
- **Existing settings survive.** On a fresh instance, copy
  `tests/fixtures/settings_existing.json` to `$home/.claude/settings.json`
  before installing, then compare: the user's `PreToolUse`, `permissions` and
  `statusLine` are untouched, a
  `settings.json.sentinel-bak-<AAAAMMDD-HHMMSS>` sits beside the file, and a
  second `install` leaves one Sentinel handler per event.
- **Uninstall.** Run `control-sentinel cli -- uninstall`. Exit `0`, the Sentinel
  hooks are gone from `settings.json`, the unit file and the installed binary
  are removed, and `systemctl-log` gained `--user disable --now sentinel.service`.
- **Proof.** `down` copies `claude-settings.json` and `systemctl.log` into
  `.verify/<run-id>/`; capture the directory listings and the command output
  alongside them.

## Gotchas

- Never run `sentinel install` or `./install.sh` outside `control-sentinel`
  while verifying: it rewrites the real `~/.claude/settings.json` and restarts
  the user's own `sentinel.service`.
- `systemctl` is the one thing that is faked. The real `systemctl --user`
  path is only covered by running `./install.sh` on a real session, and that
  stays unverified here.
- `install` places `sentinel-widget` next to the installed binary itself, from
  the one beside the `sentinel` it is installing, so a checkout built with both
  drives `install-autostart` with no manual step. Two cases still warn instead:
  with no widget beside the source it says `widget não atualizado` and keeps the
  installed one; with no widget at all it says
  `widget não encontrado, autostart não criado`. When the widget exists but does
  not load on this host, it says `sentinel-widget não carrega` and removes the
  installed widget and the autostart.
- `claude --version` is read from the real `PATH`, so the version warning
  depends on the machine. Shim `claude` in the run's `bin/` to drive the
  old-version and unknown-version warnings.
- Uninstall deliberately keeps allow rules the user accumulated after install;
  a settings diff that shows them is correct.
- Install writes a token into the instance config dir. The daemon started by
  `up` already created one, so the token is not re-created — check the mode,
  not the content.
