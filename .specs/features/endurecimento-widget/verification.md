# Endurecimento do widget — binaries and walks

Measured on 2026-11-30, after `dev/cargo build --release --workspace`, on this machine. Host `ldd` and `readelf -d` against `target/release/sentinel` and `target/release/sentinel-widget`.

Phase 6 (`.specs/features/widget-flutuante/verification.md`) recorded one fact: `ldd target/release/sentinel` does not list `libgtk` or `libadwaita`. It did not register a library list for `sentinel-widget`.

## sentinel

`readelf -d` NEEDED:

- `libgcc_s.so.1`
- `libm.so.6`
- `libc.so.6`
- `ld-linux-x86-64.so.2`

`ldd` lists those and `linux-vdso.so.1`. It does not list `libgtk-4` or `libadwaita`. Difference from the phase 6 note: none.

`! ldd target/release/sentinel | grep -q libgtk-4` exited 0.

## sentinel-widget

Registered list for WSEC-22. These are the DT_NEEDED entries of `target/release/sentinel-widget`. The binary links these and no others:

- `libadwaita-1.so.0`
- `libgtk-4.so.1`
- `libgio-2.0.so.0`
- `libgobject-2.0.so.0`
- `libglib-2.0.so.0`
- `libgcc_s.so.1`
- `libc.so.6`
- `ld-linux-x86-64.so.2`

`ldd` also prints the transitive dependencies of those libraries (GTK, Cairo, X11, and the rest). Those lines are not extra NEEDED entries of `sentinel-widget`.

## Walks

Not done. Both need this machine's screen, and the `nc` walk also needs another uid. They stay open, the same items as T10 and C3.

- Daemon stopped, `nc -l 127.0.0.1 7777` from another user, click Negar: the widget shows `Daemon parado` and `nc` receives nothing. Not run.
- Widget open, a real request arrives, `kill -STOP` on the widget: the notification appears within 4 s. Not run.
