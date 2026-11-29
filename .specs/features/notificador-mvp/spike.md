# Spike T2 do MVP

Observado em 2026-11-28 neste computador: GNOME Shell 46.0 em Wayland, Claude Code 2.1.332. A tarefa do MVP citava o Claude Code 2.1.326; a versão instalada é 2.1.332.

## As 3 ações aparecem sem expandir, e a urgência crítica segura o banner?

Servidor `org.freedesktop.Notifications`: gnome-shell 46.0, especificação 1.2. Capacidades: `actions`, `body`, `body-markup`, `icon-static`, `persistence`, `sound`.

`Notify` com app `Sentinel`, `expire_timeout` -1 e as ações `approve`/`Aprovar`, `deny`/`Negar`, `always`/`Sempre permitir`. A leitura é a árvore de acessibilidade do banner (o Screenshot do Shell recusou a captura).

Urgência crítica (byte 2): o banner abre em y=36, altura 138, com as três ações visíveis sem um clique de expandir. Aprovar 152×42, Negar 137×42, Sempre permitir 208×42. Continua assim e some por volta de 20 s. A urgência crítica não prende o banner na tela.

O timeout do daemon é 120 s, maior que esses 20 s. Quando o banner sai, o pedido segue no terminal (o diálogo aparece em paralelo) ou na bandeja, não na tela. Isso é um motivo do widget. Não vira AD: é o que o GNOME fez, não uma escolha de implementação.

Urgência normal (byte 1), o mesmo `Notify`: o banner abre recolhido (altura 96) e as três ações não estão visíveis. O título sai da tela por volta de 6,6 s.

## O diálogo do terminal aparece enquanto o hook espera?

Hook de teste em `PermissionRequest`, numa pasta descartável (`/tmp/sentinel-spike/proj`), com `--permission-mode manual`: lê o stdin, registra a hora e dorme 30 s. O `~/.claude/settings.json` voltou ao conteúdo de antes, byte a byte.

O diálogo aparece em paralelo. Com o hook ainda no `sleep` (log com `start` e `got_stdin`, sem `end`), o terminal mostrou `Do you want to proceed?` para `rm -rf build/`, com `1. Yes`, `2. Yes, and always allow access to .../build`, `3. Yes, and switch to auto mode` e `4. No`.

Responder `4` (No) encerra o hook com sinal (TERM, INT ou HUP; o trap não separa qual) cerca de 0,6 s depois do início. O hook não chega no fim dos 30 s. O terminal passa a `Interrupted · What should Claude do instead?`. O diretório `build/` continua no lugar.
