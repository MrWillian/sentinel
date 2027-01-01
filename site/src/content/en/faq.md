## Does it work on Mac or Windows?

Today, Linux only.

## Which agents does it work with?

With Claude Code and opencode v2 you approve and deny from Sentinel. With the Cursor CLI, Sentinel only follows your sessions: it shows when they run and finish, but does not approve or deny.

## How does the Open button work?

In Orca, it opens the session's workspace. Outside Orca, on X11, it brings the terminal to the front, except for sessions inside tmux or a reattached GNU screen. On Wayland, Sentinel cannot bring the window to the front. If the session already closed, it opens {cmd.gnomeTerminal} with it resumed. With opencode outside Orca, it shows the folder and the command to resume.

## Do I need an account or to pay?

No. It is free and open source.

## Does it work on my distribution?

We tested Ubuntu 24.04 and Debian 12. Others may work, but have not been tested.

## How do I uninstall it?

Run {cmd.uninstall}. It keeps your settings and backups.
