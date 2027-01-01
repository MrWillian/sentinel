#!/bin/sh
# Regera os HTML e SVG de docs/arquitetura a partir de fontes/*.json.
#   ARCHIFY=/caminho/do/archify docs/arquitetura/gerar.sh
# Precisa de Node, Python 3, Google Chrome ou Chromium e do archify 3.4.0 (tt-a1i/archify, 877e195).
set -eu
: "${ARCHIFY:?defina ARCHIFY com a pasta do archify}"
ARCHIFY=$(cd "$ARCHIFY" && pwd)
DEST=$(cd "$(dirname "$0")" && pwd)
REPO=$(git -C "$DEST" rev-parse --show-toplevel)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export ARCHIFY_UPDATE_CHECK_DISABLED=1 ARCHIFY_UPDATE_NOTICE_DISABLED=1
cp "$DEST"/fontes/*.json "$WORK"/
cd "$WORK"

for source in *.json; do
  name=${source%.json}
  type=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["diagram_type"])' "$source")
  echo "== $name ($type)"
  node "$ARCHIFY/bin/archify.mjs" finalize "$type" "$source" "$name.html" \
    --repo-root "$REPO" --quality showcase --out-dir "review/$name" --json >"$name.log" ||
    { cat "$name.log"; exit 1; }
  # Tira do HTML o convite para avaliar o archify e esconde o botão do "Análise de código".
  python3 -I - "$name.html" "$DEST/$name.html" <<'PY'
import re, sys, pathlib
html = pathlib.Path(sys.argv[1]).read_text(encoding='utf-8')
html = re.sub(r'\s*<a class="diagram-guide-credit".*?</a>', '', html, flags=re.S)
html = html.replace('</head>', '<style>#code-analysis-info{display:none!important}</style>\n</head>', 1)
pathlib.Path(sys.argv[2]).write_text(html, encoding='utf-8')
PY
  for theme in claro:light escuro:dark; do
    rm -f "$name-${theme%:*}.svg"
    node "$ARCHIFY/bin/export-svg.mjs" "$DEST/$name.html" "$name-${theme%:*}.svg" "${theme#*:}" >/dev/null
    cp "$name-${theme%:*}.svg" "$DEST/svg/"
  done
done
