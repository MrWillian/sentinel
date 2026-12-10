# Sentinel

Desktop notifier for [Claude Code](https://claude.ai/code) on Linux. One user-space binary: hooks, a systemd user daemon, and Freedesktop notifications.

## Install

Needs **Docker** (the build runs in `dev/cargo`) and a Linux session with `systemctl --user`. No Rust toolchain on the host.

```sh
git clone https://github.com/MrWillian/sentinel.git
cd sentinel
./install.sh
```

`./install.sh` can be run from any directory. It builds `target/release/sentinel` in the dev container and runs `sentinel install`, which:

- copies the binary to `~/.local/bin/sentinel` (mode `0755`)
- writes the Claude Code hooks in `~/.claude/settings.json` to `"$HOME/.local/bin/sentinel" hook`
- writes `~/.config/systemd/user/sentinel.service` and runs `daemon-reload`, `enable`, `restart`

The first run builds the `sentinel-dev:1.95-dbus` image if it is missing. A successful install prints `Binário: /home/<you>/.local/bin/sentinel`.

If `~/.local/bin` is not on your `PATH`, install prints a warning. Hooks still work (they use the absolute path). To run the CLI yourself:

```sh
export PATH="$HOME/.local/bin:$PATH"
sentinel status
systemctl --user status sentinel.service
```

### Update

```sh
git pull
./install.sh
```

That rebuilds, replaces `~/.local/bin/sentinel`, and restarts the user unit.

## Uninstall

```sh
sentinel uninstall
```

Removes the Sentinel hooks, the user unit, and `~/.local/bin/sentinel`. It never deletes a `sentinel` binary outside that path (including one in `target/`). There is no `./install.sh --uninstall`.

## Development

Cargo runs in the dev container through `dev/cargo`. The workspace builds and tests both crates by default, so `dev/cargo test` also runs the widget tests; `-p sentinel` limits it to the daemon and CLI.

## License

[Apache-2.0](LICENSE).
