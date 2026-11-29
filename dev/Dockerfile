FROM rust:1.95-bookworm
RUN rustup component add clippy rustfmt
# dbus-daemon: tests/daemon_bin.rs runs a private session bus with a fake notification server.
RUN apt-get update && apt-get install -y --no-install-recommends \
    dbus libgtk-4-dev libadwaita-1-dev \
    && rm -rf /var/lib/apt/lists/*
