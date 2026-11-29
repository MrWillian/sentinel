#!/bin/sh
set -eu
ROOT=$(cd "$(dirname "$0")" && pwd)
cd "$ROOT"
dev/cargo build --release
exec target/release/sentinel install
