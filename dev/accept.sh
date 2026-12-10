#!/bin/sh
# Installs the package of dist/ on clean containers with the one command a user types, against a
# release served locally. Needs only Docker on the host; builds dist/ first when it is missing.
# Each case prints `ok <case>`; the first failure prints the case's log and stops.
#
# The release is served from a container on a private network, never with --network host: the
# test daemon would meet a real one on 127.0.0.1:7777.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
# A dist/ left from an earlier build of the same version is tested as is: run dev/package.sh
# first (CI does) after changing the code.
[ -f dist/SHA256SUMS ] || dev/package.sh

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
NEXT=${VERSION%.*}.$((${VERSION##*.} + 1))
NET=sentinel-accept-$$
SERVER=sentinel-release-$$
WORK=$(mktemp -d)
cleanup() {
  docker rm -f "$SERVER" "sentinel-full-$$" >/dev/null 2>&1 || true
  docker network rm "$NET" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# The layout of GitHub releases. NEXT is the same build under a newer name, to update to.
for version in "$VERSION" "$NEXT"; do
  dir=$WORK/site/releases/download/v$version
  mkdir -p "$dir"
  cp "dist/sentinel-v$VERSION-x86_64-linux.tar.gz" "$dir/sentinel-v$version-x86_64-linux.tar.gz"
  (cd "$dir" && sha256sum "sentinel-v$version-x86_64-linux.tar.gz" >SHA256SUMS)
done
latest() {
  mkdir -p "$WORK/site/releases/latest/download"
  cp "$WORK/site/releases/download/v$1/SHA256SUMS" "$WORK/site/releases/latest/download/"
}
latest "$VERSION"
cp install-release.sh "$WORK/site/"
chmod -R a+rX "$WORK"

# image NAME BASE PACKAGES...: a clean desktop stand-in. `systemctl` only records its calls,
# since a container has no user manager.
image() {
  name=$1
  base=$2
  shift 2
  docker build -q -t "sentinel-accept:$name" - >/dev/null <<EOF
FROM $base
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends $* && rm -rf /var/lib/apt/lists/*
RUN useradd -m ana && printf '#!/bin/sh\necho "\$*" >> /tmp/systemctl.log\n' > /usr/local/bin/systemctl && chmod 755 /usr/local/bin/systemctl
USER ana
EOF
}
DESKTOP="wget ca-certificates dbus"
GTK="libgtk-4-1 libadwaita-1-0 xvfb xauth"
image noble ubuntu:24.04 $DESKTOP $GTK
image bookworm debian:12 $DESKTOP $GTK
image bookworm-nogtk debian:12 $DESKTOP
image jammy ubuntu:22.04 $DESKTOP $GTK

docker network create "$NET" >/dev/null
docker run -d --name "$SERVER" --network "$NET" --network-alias release \
  -v "$WORK/site":/srv:ro busybox:1.36 httpd -f -p 8000 -h /srv >/dev/null

# What runs inside the containers.
cat >"$WORK/lib.sh" <<'EOF'
set -eu
export PATH="/usr/local/bin:$PATH"
BIN=$HOME/.local/bin
die() { echo "FALHOU: $*"; exit 1; }

# The one command, as the README gives it.
install_release() {
  for tool in docker cargo rustc git sudo; do
    ! command -v "$tool" >/dev/null 2>&1 || die "a máquina não é limpa: tem $tool"
  done
  started=$(date +%s)
  wget -qO- http://release:8000/install-release.sh |
    SENTINEL_INSECURE_TEST=1 SENTINEL_RELEASE_BASE=http://release:8000/releases sh >/tmp/install.log 2>&1 ||
    { cat /tmp/install.log; die "o instalador saiu com erro"; }
  took=$(($(date +%s) - started))
  cat /tmp/install.log
  [ "$took" -lt 60 ] || die "levou ${took}s"
  echo "tempo do comando: ${took}s"
}

# await_widget [OLD]: waits up to 10 s for a widget whose pids differ from OLD, prints them.
await_widget() {
  waited=0
  while :; do
    now=$(widget_pids)
    if [ -n "$now" ] && [ "$now" != "${1:-}" ]; then break; fi
    waited=$((waited + 1))
    [ "$waited" -le 20 ] || break
    sleep 0.5
  done
  echo "$now"
}

widget_pids() {
  for p in /proc/[0-9]*; do
    exe=$(readlink "$p/exe" 2>/dev/null) || continue
    case $exe in
      "$BIN/sentinel-widget" | "$BIN/sentinel-widget (deleted)") echo "${p#/proc/}" ;;
    esac
  done
}

x_server() {
  Xvfb :99 -screen 0 1280x1024x24 >/dev/null 2>&1 &
  export DISPLAY=:99
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    [ -e /tmp/.X11-unix/X99 ] && return
    sleep 1
  done
  die "o X virtual não subiu"
}
EOF

# Full install, the daemon answering, and the uninstall leaving only config, state and backups.
cat >"$WORK/full.sh" <<'EOF'
. /case/lib.sh
mkdir -p "$HOME/.claude"
printf '{\n  "model": "opus",\n  "permissions": {\n    "allow": [\n      "Bash(ls:*)"\n    ]\n  }\n}\n' >"$HOME/.claude/settings.json"
cp "$HOME/.claude/settings.json" /tmp/settings.before
(cd "$HOME" && find . -type f | sort) >/tmp/files.before

install_release
[ -x "$BIN/sentinel" ] || die "sem sentinel"
[ -x "$BIN/sentinel-widget" ] || die "sem sentinel-widget"
grep -qF "$BIN/sentinel\\\" hook" "$HOME/.claude/settings.json" || die "sem hooks"
grep -qF "ExecStart=$BIN/sentinel daemon" "$HOME/.config/systemd/user/sentinel.service" || die "sem unit"
grep -qF "Exec=$BIN/sentinel-widget" "$HOME/.config/autostart/sentinel-widget.desktop" || die "sem autostart"
grep -qxF -- "--user restart sentinel.service" /tmp/systemctl.log || die "sem restart do serviço"
"$BIN/sentinel" daemon >/tmp/daemon.log 2>&1 &
daemon=$!
answered=
for _ in 1 2 3 4 5 6 7 8 9 10; do
  if "$BIN/sentinel" status >/tmp/status.log 2>&1; then
    answered=1
    break
  fi
  sleep 1
done
[ -n "$answered" ] || { cat /tmp/daemon.log /tmp/status.log; die "sentinel status não responde"; }
grep -qF "Nenhuma sessão ativa." /tmp/status.log || die "status inesperado"
echo "CASE-OK instala"

mkdir -p "$HOME/.config/sentinel" "$HOME/.local/state/sentinel"
sed -i 's/      "Bash(ls:\*)"/      "Bash(ls:*)",\n      "Bash(npm test:*)"/' "$HOME/.claude/settings.json"
echo '{"timeout_secs": 90}' >"$HOME/.config/sentinel/config.json"
echo '{"x":10,"y":20,"collapsed":true,"pinned":false}' >"$HOME/.local/state/sentinel/widget.json"
cp "$HOME/.config/sentinel/config.json" "$HOME/.config/sentinel/token" "$HOME/.local/state/sentinel/widget.json" /tmp/
old_inode=$(stat -c %i "$BIN/sentinel")
: >/tmp/systemctl.log
kill "$daemon"
echo "publicar-proxima"
waited=0
while [ ! -e /tmp/next-is-out ]; do
  waited=$((waited + 1))
  [ "$waited" -le 120 ] || die "a versão nova não foi publicada em 120 s"
  sleep 1
done
install_release
grep -qF "Versão: v$NEXT" /tmp/install.log || die "não instalou a versão nova"
[ "$(stat -c %i "$BIN/sentinel")" != "$old_inode" ] || die "o binário não foi substituído"
grep -qF '"Bash(npm test:*)"' "$HOME/.claude/settings.json" || die "perdeu a regra Sempre permitir"
cmp -s /tmp/config.json "$HOME/.config/sentinel/config.json" || die "config.json mudou"
cmp -s /tmp/token "$HOME/.config/sentinel/token" || die "token mudou"
cmp -s /tmp/widget.json "$HOME/.local/state/sentinel/widget.json" || die "widget.json mudou"
grep -qxF -- "--user restart sentinel.service" /tmp/systemctl.log || die "sem restart na atualização"
[ "$(grep -c 'sentinel\\" hook' "$HOME/.claude/settings.json")" = 4 ] || die "hooks duplicados"
echo "CASE-OK atualiza"

"$BIN/sentinel" uninstall
# The rule added while installed stays; take it out to compare with what was there before.
sed -i '/"Bash(npm test:\*)"/d; s/      "Bash(ls:\*)",/      "Bash(ls:*)"/' "$HOME/.claude/settings.json"
cmp -s /tmp/settings.before "$HOME/.claude/settings.json" || { cat "$HOME/.claude/settings.json"; die "settings.json não voltou"; }
(cd "$HOME" && find . -type f | sort) >/tmp/files.after
left=$(comm -13 /tmp/files.before /tmp/files.after |
  grep -v -e '^\./\.config/sentinel/' -e '^\./\.local/state/sentinel/' -e '^\./\.claude/settings\.json\.sentinel-bak-' || true)
[ -z "$left" ] || die "sobrou: $left"
echo "CASE-OK desinstala"
EOF

# With a graphical session the command opens the widget, an update restarts it, uninstall ends it.
cat >"$WORK/gui.sh" <<'EOF'
. /case/lib.sh
x_server
install_release
first=$(await_widget)
[ -n "$first" ] || die "o widget não está rodando"
[ "$(echo "$first" | wc -l)" = 1 ] || die "mais de um widget"
grep -qF "Widget aberto: $BIN/sentinel-widget" /tmp/install.log || die "não anunciou o widget"
install_release
second=$(await_widget "$first")
[ -n "$second" ] && [ "$second" != "$first" ] || die "o widget não foi reiniciado ($first -> $second)"
"$BIN/sentinel" uninstall
[ -z "$(widget_pids)" ] || die "o widget continua rodando"
echo "CASE-OK widget"
EOF

cat >"$WORK/nogtk.sh" <<'EOF'
. /case/lib.sh
install_release
[ -x "$BIN/sentinel" ] || die "sem sentinel"
[ ! -e "$BIN/sentinel-widget" ] || die "instalou o widget"
[ ! -e "$HOME/.config/autostart/sentinel-widget.desktop" ] || die "criou autostart"
for part in "libgtk-4.so.1" "GTK 4.8" "libadwaita 1.2"; do
  grep -qF "$part" /tmp/install.log || die "o aviso não cita $part"
done
echo "CASE-OK sem-widget"
EOF
chmod -R a+rX "$WORK"

# run IMAGE SCRIPT LOG: runs a case in a fresh container, on a private session bus.
run() {
  docker run --rm --network "$NET" -e NEXT="$NEXT" -v "$WORK":/case:ro "sentinel-accept:$1" \
    dbus-run-session -- sh "/case/$2" >"$3" 2>&1
}
# expect LOG MARK NAME
expect() {
  if grep -qxF "CASE-OK $2" "$1"; then
    echo "ok $3"
  else
    cat "$1"
    echo "FALHOU $3"
    exit 1
  fi
}

# The full case waits for the newer release to be published between its two installs.
docker run --name "sentinel-full-$$" --network "$NET" -e NEXT="$NEXT" -v "$WORK":/case:ro \
  sentinel-accept:noble dbus-run-session -- sh /case/full.sh >"$WORK/full.log" 2>&1 &
full=$!
while kill -0 "$full" 2>/dev/null; do
  if grep -qx "publicar-proxima" "$WORK/full.log"; then
    latest "$NEXT"
    chmod -R a+rX "$WORK/site"
    docker exec "sentinel-full-$$" touch /tmp/next-is-out
    break
  fi
  sleep 1
done
wait "$full" || true
docker rm -f "sentinel-full-$$" >/dev/null 2>&1 || true
expect "$WORK/full.log" instala "ubuntu:24.04 instala completo"
expect "$WORK/full.log" atualiza "ubuntu:24.04 atualizacao preserva configuracao"
expect "$WORK/full.log" desinstala "ubuntu:24.04 desinstala"
grep '^tempo do comando' "$WORK/full.log"
latest "$VERSION"

run noble gui.sh "$WORK/noble-gui.log" || true
expect "$WORK/noble-gui.log" widget "ubuntu:24.04 widget abre, reinicia e fecha"
run bookworm gui.sh "$WORK/bookworm-gui.log" || true
expect "$WORK/bookworm-gui.log" widget "debian:12 widget carrega"
run jammy gui.sh "$WORK/jammy-gui.log" || true
expect "$WORK/jammy-gui.log" widget "ubuntu:22.04 widget abre, reinicia e fecha"
run bookworm-nogtk nogtk.sh "$WORK/nogtk.log" || true
expect "$WORK/nogtk.log" sem-widget "sem GTK suficiente instala sem widget"
