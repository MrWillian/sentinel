# Sentinel

Desktop notifier for [Claude Code](https://claude.ai/code) on Linux. One user-space binary: hooks, a systemd user daemon, and Freedesktop notifications.

## Install

Needs a Linux x86_64 session with `systemctl --user`, and `wget` or `curl`. No Docker, Rust, git or `sudo`: everything goes under your home directory.

```sh
wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh
```

or, with `curl`:

```sh
curl -fsSL https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh
```

The script prints the version, the release URL, the files it will download and their SHA-256 before downloading, checks the hash before unpacking anything, and then runs `sentinel install`. To read it first:

```sh
wget -qO install-release.sh https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh
less install-release.sh
sh install-release.sh
```

To install a specific version instead of the latest one:

```sh
wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | SENTINEL_VERSION=v0.1.0 sh
```

`sentinel install` then:

- copies `sentinel` and `sentinel-widget` to `~/.local/bin` (mode `0755`)
- writes the Claude Code hooks in `~/.claude/settings.json` to `"$HOME/.local/bin/sentinel" hook`
- writes `~/.config/systemd/user/sentinel.service` and runs `daemon-reload`, `enable`, `restart`
- creates the widget autostart and, in a graphical session, opens the widget (without one, it opens at your next login)

`sentinel` is a static binary and runs on any x86_64 Linux. The widget needs GTK 4.8 and libadwaita 1.2 (Ubuntu 24.04 and Debian 12 have them; Ubuntu 22.04 does not guarantee them, though the widget also loaded there). Without them the install still succeeds: it skips the widget and says what is missing.

If `~/.local/bin` is not on your `PATH`, install prints a warning. Hooks still work (they use the absolute path). To run the CLI yourself:

```sh
export PATH="$HOME/.local/bin:$PATH"
sentinel status
systemctl --user status sentinel.service
```

To see which version you have and whether there is a newer one:

```sh
sentinel version
```

This is the only command that asks GitHub (anonymously, 5 s at most; set `GITHUB_TOKEN` only to raise GitHub's rate limit). Sentinel never updates itself.

### Update

Run the install command again: it replaces the binaries, keeps your settings and restarts the daemon and the widget.

### Install from source (development)

Needs **Docker** (the build runs in `dev/cargo`). No Rust toolchain on the host.

```sh
git clone https://github.com/MrWillian/sentinel.git
cd sentinel
./install.sh
```

`./install.sh` can be run from any directory. It builds both binaries in the dev container and runs `sentinel install`, with the same effect as above. To update, `git pull` and run `./install.sh` again.

## Uninstall

```sh
sentinel uninstall
```

Removes the Sentinel hooks, the user unit, the widget and its autostart, and `~/.local/bin/sentinel` and `~/.local/bin/sentinel-widget`. It never deletes a `sentinel` binary outside that path (including one in `target/`). There is no `./install.sh --uninstall`.

## Development

Cargo runs in the dev container through `dev/cargo`. The workspace builds and tests both crates by default, so `dev/cargo test` also runs the widget tests; `-p sentinel` limits it to the daemon and CLI.

## License

[Apache-2.0](LICENSE).
