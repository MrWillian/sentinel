FROM rust:1.95-bookworm
RUN rustup component add clippy rustfmt
# The released `sentinel` is a static musl binary; musl-tools compiles the C in `ring`.
RUN rustup target add x86_64-unknown-linux-musl
# dbus-daemon: tests/daemon_bin.rs runs a private session bus with a fake notification server.
# xvfb: the focus test of src/focus.rs runs a private X server.
# nodejs: tests/agent_opencode_plugin.rs runs the opencode plugin; nobody who installs Sentinel needs it.
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus libgtk-4-dev libadwaita-1-dev musl-tools nodejs xvfb \
    && rm -rf /var/lib/apt/lists/*
