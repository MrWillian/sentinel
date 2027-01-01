# Sentinel

Desktop notifier for [Claude Code](https://claude.ai/code), [opencode](https://opencode.ai) v2 and the [Cursor CLI](https://cursor.com/cli) on Linux. One user-space binary: hooks, a systemd user daemon, and Freedesktop notifications.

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

To check the checksum by hand, download the tarball and `SHA256SUMS` of the release page and compare:

```sh
wget https://github.com/MrWillian/sentinel/releases/download/v0.1.0/sentinel-v0.1.0-x86_64-linux.tar.gz
wget https://github.com/MrWillian/sentinel/releases/download/v0.1.0/SHA256SUMS
sha256sum -c --ignore-missing SHA256SUMS
```

To install a specific version instead of the latest one:

```sh
wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | SENTINEL_VERSION=v0.1.0 sh
```

`sentinel install` then:

- copies `sentinel` and `sentinel-widget` to `~/.local/bin` (mode `0755`)
- writes the Claude Code hooks in `~/.claude/settings.json` to `"$HOME/.local/bin/sentinel" hook`
- integrates the other [agents](#agents) it finds, without asking
- writes `~/.config/systemd/user/sentinel.service` and runs `daemon-reload`, `enable`, `restart`
- creates the widget autostart and, in a graphical session, opens the widget (without one, it opens at your next login)

`sentinel` is a static binary and runs on any x86_64 Linux. The widget is a GTK 4 program: GTK 4.8 and libadwaita 1.2 are the minimum supported (Ubuntu 24.04 and Debian 12 have them). The installer checks that the widget loads on your machine and decides: where it does not, it installs `sentinel` without the widget and says what is missing. Below 4.8 / 1.2 the widget may still load, but that is not supported.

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

`sentinel version` and `sentinel update` are the only commands that talk to the network, and only when you type them. Sentinel never updates itself and never checks in the background. `sentinel version` asks GitHub anonymously, 5 s at most (set `GITHUB_TOKEN` only to raise GitHub's rate limit).

### Update

```sh
sentinel update
```

Downloads the latest release, checks its SHA-256 before unpacking anything and runs the package's own `sentinel install`: it replaces the binaries and refreshes the hooks, unit and autostart, keeping your settings. It restarts only what was running: a stopped daemon stays stopped, a disabled one stays disabled, and the widget is reopened only if it was open. Nothing is asked and `sudo` is never used.

```sh
sentinel update --check            # only says whether a newer release exists; changes nothing
sentinel update --version v0.3.0   # installs that release, older ones included (rollback)
```

`--check` and `--version` cannot be used together. Releases before `v0.4.0` have no `sentinel update`: going back to one of them prints the `wget` command above to update again. The `wget` command is also how you make the first install.

When rolling back to a version before 0.5.0, `sentinel update --version` removes the Cursor and opencode integrations that the destination does not know before running the old installer; the old version's `sentinel uninstall` does not know them either, so it does not need to be run beforehand.

`SENTINEL_RELEASE_BASE` points the download somewhere else and `SENTINEL_INSECURE_TEST=1` allows a plain-http base; both exist for the tests, and you never need them.

### Install from source (development)

Needs **Docker** (the build runs in `dev/cargo`). No Rust toolchain on the host.

```sh
git clone https://github.com/MrWillian/sentinel.git
cd sentinel
./install.sh
```

`./install.sh` can be run from any directory. It builds both binaries in the dev container and runs `sentinel install`, with the same effect as above. To update, `git pull` and run `./install.sh` again.

## Agents

| | Claude Code | opencode v2 | Cursor CLI |
| --- | --- | --- | --- |
| Running and finished | yes | yes | yes |
| Waiting for your answer | yes | yes, on a question form | no |
| Permission requests: approve, deny, always allow | yes | yes | no |
| Reopen the session | `claude --resume <id>` | `opencode -s <id>` | `agent --resume <id>` |
| What `sentinel install` adds | hooks in `~/.claude/settings.json` | the plugin `~/.config/opencode/plugins/sentinel.js` | `beforeSubmitPrompt` and `stop` entries in `~/.cursor/hooks.json` |
| Integrated when | always | `~/.config/opencode` exists, or `opencode` or `opencode2` is on `PATH` | `~/.cursor` exists, or `cursor-agent` or `agent` is on `PATH` |

**The Cursor CLI is observe-only.** Cursor does not tell Sentinel when it asks for permission, so its card says `Só observação neste agente`, has no approve or deny button and never shows as waiting. You answer in the Cursor terminal. Sentinel never sends Cursor a decision. The Cursor editor is not supported.

opencode v1 is not supported.

When an agent update sends events Sentinel cannot read, the widget and `sentinel status` say so for that agent.

### Choosing agents

```sh
sentinel install --agent cursor          # integrate it even if it was not detected
sentinel install --skip-agent opencode   # leave it out, and remove what Sentinel had added
```

Both flags can be repeated and take `claude`, `opencode` or `cursor`. Claude Code cannot be skipped. The choice is saved: later runs of `sentinel install` and `sentinel update` apply it again without flags. Passing `--agent` for a skipped agent brings it back.

Your own entries stay as they are: third-party hooks in `~/.cursor/hooks.json` keep their content and order, and other opencode plugins are not touched. A `sentinel.js` that is your symlink is never changed, and one that is not Sentinel's is backed up before the plugin is written. An agent file that is not valid JSON is left alone, with a warning, and the other agents are still integrated.

## Permission requests

When the text to read in a request is 200 characters or less, the notification has "Aprovar", "Negar" and, when there is a short rule to store, "Sempre permitir". Above 200 characters, for any tool (a shell command, tool arguments, the files and patches of an opencode edit), the notification shows it cut and has only "Negar", while the widget card shows the whole text up to 4,000 characters. Above 4,000 characters the request can only be approved in the terminal, and the widget and the stream show an excerpt. "Negar" works at any size. A Claude Code `Write` or `Edit` is the exception: it keeps showing an excerpt of the new content and keeps its buttons. An opencode edit or write that arrives without its content cannot be approved from Sentinel.

## "Abrir"

"Abrir" takes you to the session according to where it started:

- A session started in [Orca](https://onorca.dev) goes to its workspace in Orca. If that fails, a notice says why and shows the directory, which is also copied to the clipboard.
- Otherwise, on X11, the terminal window of the session is brought to the front. Failing that, an Orca worktree that contains the session is activated.
- If the agent process has already ended, a new `gnome-terminal` opens with the session resumed.
- An opencode session outside Orca tries an Orca worktree that contains its directory and otherwise shows the directory and the resume command.

Known limits outside Orca:

- Inside tmux, or a GNU screen session reattached with `screen -r`, the terminal is not brought to the front. With no Orca worktree to activate, you get the notice "O Claude ainda está rodando fora do Orca e o Sentinel não consegue focar essa janela".
- On Wayland no window is focused.
- With several `gnome-terminal` windows the wrong one may come forward.
- A directory with a control character in its name is not copied to the clipboard.

## Widget

`sentinel-widget` lists each session as a card. Every card starts with the agent's symbol: a ring for Claude Code, a triangle for Cursor CLI, brackets for opencode and a hexagon for an unknown agent. With two or more agents in the list, or an unknown agent, the agent name also appears in text.

Approvals are guarded against accidents:

- "Aprovar" and "Sempre permitir" wait 500 ms after a request card appears, moves or changes height. A click on them counts only if it is released on the same button of the same request, with the card still and the list not scrolled in between. "Negar" does not wait.
- Clicking a card selects it, and the selected card is marked by colour and shadow. Enter approves and Esc denies it, each only when the card offers that button. The collapsed widget ignores both keys.
- Nothing is focused when the widget opens. After the list updates, focus returns to the same button; if that button no longer exists, nothing is focused or selected.
- Enter approves only when the card's "Aprovar" button is wholly visible; otherwise it scrolls to the button, restarts the 500 ms and decides nothing. The same applies to Enter or space on a focused "Aprovar" or "Sempre permitir" button.
- Only a new press of Enter or space approves: auto-repeat and a key held down never do. The keyboard also waits 500 ms after the widget gains focus.
- On Wayland, or whenever Sentinel cannot check the keyboard, the first Enter or space after the widget gains focus is ignored, as a safety measure; press it again.

The second line shows where the session runs and how long it has been in its current state, as `<place> · <time>`: `workspace <name>` when the session runs in an Orca worktree, otherwise `projeto <directory name>`, with the time as `agora`, `2 min`, `1 h` or `1 h 5 min`. Long names are cut with `…`, and the time is never cut. A `Terminou` card keeps the symbol and shows the name and actions above the second line, in a two-line card; a permission request shows the symbol in the amber strip and the place under the session name. The collapsed pill keeps the app icon and has no agent symbol.

## Uninstall

```sh
sentinel uninstall
```

Removes the Claude Code hooks, the Sentinel entries in `~/.cursor/hooks.json`, the opencode plugin, the saved agent choice, the user unit, the widget and its autostart, and `~/.local/bin/sentinel` and `~/.local/bin/sentinel-widget`. It never deletes a `sentinel` binary outside that path (including one in `target/`). There is no `./install.sh --uninstall`.

## Website

The page lives in `site/` (Astro; Portuguese at `/`, English at `/en/`). It needs Node 22.23.4 or newer.

```sh
cd site
npm ci
SITE_RELEASE_FIXTURE=tests/fixtures/release.json npm run build   # without it, the build asks the GitHub API for the latest release
npm run preview
```

Tests and captures are described in [`site/README.md`](site/README.md). `.github/workflows/site.yml` checks every pull request; `site-gate` is the job that reports the result.

**Publishing** is off until the repository owner turns it on:

1. Settings → Pages → Source: **GitHub Actions**.
2. Settings → Secrets and variables → Actions → Variables: create `SITE_PUBLISH` with the value `true`.
3. `gh workflow run site.yml --ref main`. After that, a push to `main` that changes `site/` and every new release publish the page.

**Turning it off:** delete the `SITE_PUBLISH` variable (nothing new is published), then Settings → Pages → Unpublish site (the page goes offline).

**Owner step:** to stop a broken page from being merged, require the `site-gate` check on `main` (Settings → Branches, or Rules).

## Development

Architecture diagrams (in Portuguese) are in [docs/arquitetura/](docs/arquitetura/README.md).

Cargo runs in the dev container through `dev/cargo`. The workspace builds and tests both crates by default, so `dev/cargo test` also runs the widget tests; `-p sentinel` limits it to the daemon and CLI. The dev image includes `node` only to test the opencode plugin; you do not need it to install or run Sentinel.

## License

[Apache-2.0](LICENSE).
