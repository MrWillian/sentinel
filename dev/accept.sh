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
  docker rm -f "$SERVER" "sentinel-full-$$" "sentinel-update-$$" >/dev/null 2>&1 || true
  docker network rm "$NET" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# The layout of GitHub releases. NEXT is the same build with its version string patched to the
# newer number (same length), so that its `sentinel --version` says what the release name says.
BAD=9.9.8
FAIL=9.9.7
# OLD: a release from before `sentinel update` (below 0.4.0), whatever the current version is.
OLD=0.3.0
[ "${#VERSION}" = "${#OLD}" ] || { echo "a versão $VERSION e a antiga $OLD têm tamanhos diferentes"; exit 1; }
[ "${#VERSION}" = "${#NEXT}" ] || { echo "a versão $VERSION e a seguinte $NEXT têm tamanhos diferentes"; exit 1; }
PACK=$WORK/pack
mkdir -p "$PACK"
tar -xzf "dist/sentinel-v$VERSION-x86_64-linux.tar.gz" -C "$PACK"
pattern=$(printf %s "$VERSION" | sed 's/\./\\./g')
LC_ALL=C sed "s/$pattern/$NEXT/g" "$PACK/sentinel" >"$PACK/sentinel.next"
chmod 755 "$PACK/sentinel.next"
[ "$("$PACK/sentinel.next" --version)" = "sentinel $NEXT" ] || { echo "o pacote $NEXT não diz $NEXT"; exit 1; }
LC_ALL=C sed "s/$pattern/$OLD/g" "$PACK/sentinel" >"$PACK/sentinel.old"
chmod 755 "$PACK/sentinel.old"
[ "$("$PACK/sentinel.old" --version)" = "sentinel $OLD" ] || { echo "o pacote $OLD não diz $OLD"; exit 1; }
mv "$PACK/sentinel.next" "$PACK/sentinel"
publish() { # VERSION TARBALL
  dir=$WORK/site/releases/download/v$1
  mkdir -p "$dir"
  cp "$2" "$dir/sentinel-v$1-x86_64-linux.tar.gz"
  (cd "$dir" && sha256sum "sentinel-v$1-x86_64-linux.tar.gz" >SHA256SUMS)
}
publish "$VERSION" "dist/sentinel-v$VERSION-x86_64-linux.tar.gz"
tar -C "$PACK" --owner=0 --group=0 --numeric-owner -czf "$WORK/next.tar.gz" sentinel sentinel-widget
publish "$NEXT" "$WORK/next.tar.gz"
mkdir -p "$WORK/oldpack"
cp "$PACK/sentinel.old" "$WORK/oldpack/sentinel"
cp "$PACK/sentinel-widget" "$WORK/oldpack/sentinel-widget"
tar -C "$WORK/oldpack" --owner=0 --group=0 --numeric-owner -czf "$WORK/old.tar.gz" sentinel sentinel-widget
publish "$OLD" "$WORK/old.tar.gz"
# BAD: a package whose SHA256SUMS line does not match it.
publish "$BAD" "dist/sentinel-v$VERSION-x86_64-linux.tar.gz"
printf '%064d  sentinel-v%s-x86_64-linux.tar.gz\n' 0 "$BAD" >"$WORK/site/releases/download/v$BAD/SHA256SUMS"
# FAIL: a package whose `sentinel install` exits 1 (and whose `--version` is right).
FAILDIR=$WORK/failpack
mkdir -p "$FAILDIR"
printf '#!/bin/sh\ncase "$1" in\n--version) echo "sentinel %s" ;;\ninstall) echo "install de mentira" >&2; exit 1 ;;\nesac\n' "$FAIL" >"$FAILDIR/sentinel"
printf '#!/bin/sh\n' >"$FAILDIR/sentinel-widget"
chmod 755 "$FAILDIR/sentinel" "$FAILDIR/sentinel-widget"
tar -C "$FAILDIR" --owner=0 --group=0 --numeric-owner -czf "$WORK/fail.tar.gz" sentinel sentinel-widget
publish "$FAIL" "$WORK/fail.tar.gz"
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

# The icons under hicolor, and a theme directory newer than the mark left before the install
# (`touch -d @0`), which is what makes a running desktop read them again.
icons_installed() {
  theme=$HOME/.local/share/icons/hicolor
  for f in scalable/apps/sentinel.svg 128x128/apps/sentinel.png 16x16/apps/sentinel.svg \
    24x24/apps/sentinel.svg 32x32/apps/sentinel.svg symbolic/apps/sentinel-symbolic.svg; do
    [ -s "$theme/$f" ] || die "sem o ícone $f"
  done
  [ "$(stat -c %Y "$theme")" -gt 0 ] || die "o tema de ícones não foi tocado"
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
icons_installed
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
# An icon cache from before the new icons: the update rebuilds it.
command -v gtk-update-icon-cache >/dev/null 2>&1 || die "o caso precisa de gtk-update-icon-cache"
cache=$HOME/.local/share/icons/hicolor/icon-theme.cache
: >"$cache"
touch -d @0 "$HOME/.local/share/icons/hicolor"
install_release
grep -qaF sentinel-symbolic "$cache" || die "o cache de ícones não foi refeito"
rm "$cache"
grep -qF "Versão: v$NEXT" /tmp/install.log || die "não instalou a versão nova"
icons_installed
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

# `sentinel update` on a machine with a graphical session. `systemctl` is a stub that answers
# is-active and is-enabled from /tmp/sc-active and /tmp/sc-enabled, and logs every call.
cat >"$WORK/update.sh" <<'EOF'
. /case/lib.sh
mkdir -p "$HOME/stubbin" "$HOME/.claude"
cat >"$HOME/stubbin/systemctl" <<'STUB'
#!/bin/sh
echo "$*" >> /tmp/systemctl.log
case "$*" in
  *is-active*) [ -e /tmp/sc-active ] ;;
  *is-enabled*) [ -e /tmp/sc-enabled ] ;;
  *) exit 0 ;;
esac
STUB
chmod 755 "$HOME/stubbin/systemctl"
export PATH="$HOME/stubbin:$PATH"
export SENTINEL_RELEASE_BASE=http://release:8000/releases SENTINEL_INSECURE_TEST=1
printf '{\n  "hooks": {\n    "PreToolUse": [\n      {"matcher": "Bash", "hooks": [{"type": "command", "command": "/opt/thirdparty-hook.sh"}]}\n    ]\n  }\n}\n' >"$HOME/.claude/settings.json"

# upd ARGS...: runs `sentinel update`, keeps the output in $out and the exit status in $code.
upd() {
  code=0
  out=$("$BIN/sentinel" update "$@" 2>&1) || code=$?
  echo "--- sentinel update $* (saída $code)"
  echo "$out"
}
sums() { sha256sum "$BIN/sentinel" "$BIN/sentinel-widget"; }
version_is() { [ "$("$BIN/sentinel" --version)" = "sentinel $1" ] || die "a versão instalada não é $1"; }

x_server
install_release
version_is "$VERSION"
first=$(await_widget)
[ -n "$first" ] || die "o widget não está rodando"
touch /tmp/sc-active /tmp/sc-enabled

# Nothing to do, nothing changed, and the answers are distinct.
before=$(sums)
upd --check
[ "$code" = 0 ] && [ "$out" = "Já está na versão v$VERSION, a mais recente." ] || die "check igual: $code"
upd
[ "$code" = 0 ] && [ "$out" = "Já está na versão v$VERSION." ] || die "update igual: $code"
upd --version "v9.9.9"
[ "$code" = 1 ] && echo "$out" | grep -qF "a versão v9.9.9 não existe nas releases" || die "inexistente: $code"
upd --check --version "v$VERSION"
[ "$code" = 2 ] || die "check com version deveria sair com 2, saiu com $code"
[ "$(sums)" = "$before" ] || die "algo mudou sem precisar"
echo "CASE-OK update-nada-a-fazer"

# A wrong checksum and a failing install leave the binaries as they were.
upd --version "v$BAD"
[ "$code" = 1 ] && echo "$out" | grep -qF "SHA-256 não confere" || die "SHA errado: $code"
[ "$(sums)" = "$before" ] || die "SHA errado mexeu nos binários"
upd --version "v$FAIL"
[ "$code" = 1 ] && echo "$out" | grep -qF "a instalação de v$FAIL falhou; a v$VERSION continua instalada" || die "install falho: $code"
[ "$(sums)" = "$before" ] || die "o install falho mexeu nos binários"
[ -z "$(ls -d /tmp/update-* 2>/dev/null)" ] || die "sobrou pasta temporária"
echo "CASE-OK update-falhas"

# The newer release is published as the latest.
echo "publicar-proxima"
waited=0
while [ ! -e /tmp/next-is-out ]; do
  waited=$((waited + 1))
  [ "$waited" -le 120 ] || die "a versão nova não foi publicada em 120 s"
  sleep 1
done
upd --check
[ "$code" = 0 ] && [ "$out" = "Há versão nova: v$NEXT (instalada: v$VERSION). Rode: sentinel update" ] || die "check novo: $code"
[ "$(sums)" = "$before" ] || die "--check mexeu nos binários"

# Daemon active and widget running: both come back on the new binary.
: >/tmp/systemctl.log
upd
# The output also carries the installer's own lines and, below v0.4.0, the note about `wget`.
[ "$code" = 0 ] && echo "$out" | grep -qxF "Atualizado de v$VERSION para v$NEXT." || die "atualizar: $code"
version_is "$NEXT"
active_line=$(grep -nxF -- "--user is-active sentinel.service" /tmp/systemctl.log | head -n 1 | cut -d: -f1)
restart_line=$(grep -nxF -- "--user restart sentinel.service" /tmp/systemctl.log | tail -n 1 | cut -d: -f1)
[ -n "$active_line" ] && [ -n "$restart_line" ] && [ "$active_line" -lt "$restart_line" ] || die "sem restart depois do is-active"
! grep -qF "stop sentinel.service" /tmp/systemctl.log || die "parou o daemon que rodava"
second=$(await_widget "$first")
[ -n "$second" ] && [ "$second" != "$first" ] || die "o widget não foi reaberto"
grep -qF "/opt/thirdparty-hook.sh" "$HOME/.claude/settings.json" || die "perdeu o hook de terceiros"
grep -qF "$BIN/sentinel\\\" hook" "$HOME/.claude/settings.json" || die "sem os hooks do Sentinel"
ls "$HOME"/.claude/settings.json.sentinel-bak-* >/dev/null 2>&1 || die "sem backup do settings.json"
echo "CASE-OK update-roda"

# Rollback with the daemon stopped and no widget: neither is left running.
kill $(widget_pids)
sleep 2
rm /tmp/sc-active
: >/tmp/systemctl.log
upd --version "v$OLD"
[ "$code" = 0 ] && echo "$out" | grep -qxF "Revertido de v$NEXT para v$OLD." || die "reverter: $code"
echo "$out" | grep -qF "Aviso: a v$OLD não tem sentinel update" || die "sem o aviso do wget"
version_is "$OLD"
[ "$(tail -n 1 /tmp/systemctl.log)" = "--user stop sentinel.service" ] || die "a última chamada não foi o stop"
sleep 2
[ -z "$(widget_pids)" ] || die "deixou o widget aberto"
echo "CASE-OK update-reverte-parado"

# A unit that was disabled stays disabled, and `disable` is not `--now`.
rm /tmp/sc-enabled
: >/tmp/systemctl.log
upd --version "v$NEXT"
[ "$code" = 0 ] || die "update com unit desabilitada: $code"
grep -qxF -- "--user disable sentinel.service" /tmp/systemctl.log || die "não desabilitou de novo"
! grep -qF -e "--now" /tmp/systemctl.log || die "usou --now"
echo "CASE-OK update-desabilitado"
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

# The update case also waits for the newer release to be published.
docker run --name "sentinel-update-$$" --network "$NET" \
  -e NEXT="$NEXT" -e VERSION="$VERSION" -e BAD="$BAD" -e FAIL="$FAIL" -e OLD="$OLD" \
  -v "$WORK":/case:ro sentinel-accept:noble dbus-run-session -- sh /case/update.sh >"$WORK/update.log" 2>&1 &
updating=$!
while kill -0 "$updating" 2>/dev/null; do
  if grep -qx "publicar-proxima" "$WORK/update.log"; then
    latest "$NEXT"
    chmod -R a+rX "$WORK/site"
    docker exec "sentinel-update-$$" touch /tmp/next-is-out
    break
  fi
  sleep 1
done
wait "$updating" || true
docker rm -f "sentinel-update-$$" >/dev/null 2>&1 || true
expect "$WORK/update.log" update-nada-a-fazer "update: igual, --check, inexistente e uso errado"
expect "$WORK/update.log" update-falhas "update: SHA errado e install falho deixam os binarios"
expect "$WORK/update.log" update-roda "update: reinicia daemon e widget que rodavam, mantem hooks e backup"
expect "$WORK/update.log" update-reverte-parado "update --version: reverte e deixa parado o que estava parado"
expect "$WORK/update.log" update-desabilitado "update: unit desabilitada continua desabilitada"
latest "$VERSION"

run noble gui.sh "$WORK/noble-gui.log" || true
expect "$WORK/noble-gui.log" widget "ubuntu:24.04 widget abre, reinicia e fecha"
run bookworm gui.sh "$WORK/bookworm-gui.log" || true
expect "$WORK/bookworm-gui.log" widget "debian:12 widget carrega"
run jammy gui.sh "$WORK/jammy-gui.log" || true
expect "$WORK/jammy-gui.log" widget "ubuntu:22.04 widget abre, reinicia e fecha"
run bookworm-nogtk nogtk.sh "$WORK/nogtk.log" || true
expect "$WORK/nogtk.log" sem-widget "sem GTK suficiente instala sem widget"
