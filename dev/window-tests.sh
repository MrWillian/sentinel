#!/bin/sh
# Runs the widget's window tests (`#[ignore]`) under Xvfb, in the image of dev/Dockerfile (AJM-16),
# and then dev/window-scenario.sh under Mutter, added to that image in a layer of its own (AD-075).
# Each test of `x11::tests` gets a process of its own: once GTK has started, its thread owns the
# default main context and `watch_state` fails on any other thread of the same process.
# Every process runs even after a failure; the exit code is 1 if any of them failed.
#   sh dev/window-tests.sh
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

if [ "${1:-}" != --inside ]; then
  # Builds the image when it is missing.
  dev/cargo --version >/dev/null
  IMAGE=$(sed -n 's/^IMAGE=//p' dev/cargo)
  [ -n "$IMAGE" ] || { echo "FALHOU dev/cargo não tem a linha IMAGE=, de onde sai a imagem" >&2; exit 1; }
  docker build -q -t "$IMAGE-wm" - >/dev/null <<EOF
FROM $IMAGE
RUN apt-get update && apt-get install -y --no-install-recommends dbus-x11 mutter x11-utils xdotool
EOF
  exec docker run --rm -u "$(id -u):$(id -g)" -v "$ROOT":/work -w /work \
    -v /etc/passwd:/etc/passwd:ro -v /etc/group:/etc/group:ro \
    -e CARGO_HOME=/work/.cargo "$IMAGE-wm" sh dev/window-tests.sh --inside
fi

# Xvfb writes the display number once it accepts connections. Without a display the x11 tests
# return early and pass, so no server means no run. (`xvfb-run` needs `xauth`, not in the image.)
# A number left by an earlier run would end the wait before this server is up.
rm -f /tmp/display
Xvfb -displayfd 3 -screen 0 1280x1024x24 3>/tmp/display >/tmp/xvfb.log 2>&1 &
XVFB=$!
while [ ! -s /tmp/display ]; do
  kill -0 "$XVFB" 2>/dev/null || { cat /tmp/xvfb.log >&2; echo "FALHOU o Xvfb não subiu" >&2; exit 1; }
  sleep 0.1
done
DISPLAY=:$(cat /tmp/display)
export DISPLAY

widget_test() {
  cargo test -p sentinel-widget --locked "$@"
}

status=0
widget_test -- --ignored --skip x11::tests:: || status=1

list=$(widget_test --lib -- --list)
x11_tests=$(echo "$list" | sed -n 's/^\(x11::tests::.*\): test$/\1/p')
[ -n "$x11_tests" ] || { echo "FALHOU nenhum teste em x11::tests" >&2; exit 1; }
for name in $x11_tests; do
  widget_test --lib -- --include-ignored --exact "$name" || status=1
done

# Last, since a window manager on this display would change what the tests above see.
cargo build -p sentinel-widget --locked &&
  sh dev/window-scenario.sh "${CARGO_TARGET_DIR:-target}/debug/sentinel-widget" || status=1
exit "$status"
