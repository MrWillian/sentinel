# Spike D-4

Observado em 2026-11-28 neste computador: GNOME Shell 46.0, sessão Wayland (`WAYLAND_DISPLAY=wayland-0`, `DISPLAY=:0`). O binário é o `target/debug/sentinel-widget` compilado no container, com `GDK_BACKEND=x11`.

## (a) XWayland e `_NET_WM_STATE_ABOVE`

A janela `0xe00004` apareceu no XWayland com título `sentinel-widget`, tipo `_NET_WM_WINDOW_TYPE_NORMAL`, 310×48. Antes do átomo, `_NET_WM_STATE` era `_NET_WM_STATE_FOCUSED`. `wmctrl -b add,above` fez o Mutter gravar `_NET_WM_STATE_ABOVE`.

O navegador foi um Google Chrome à parte (`--user-data-dir` temporário, `--ozone-platform=x11 --kiosk`). A janela `0x1000003` ficou com `_NET_WM_STATE_FULLSCREEN`, 2560×1080 em (1366, 0). O widget foi movido para (1600, 200), dentro dessa área.

`_NET_CLIENT_LIST_STACKING` lista de baixo para cima.

- Com `_NET_WM_STATE_ABOVE`, antes e depois de ativar o Chrome: `0x1000003`, `0xe00004`. O widget fica por cima.
- Sem o átomo, depois de ativar o Chrome: `0xe00004`, `0x1000003`. O Chrome fica por cima.
- Com o átomo de novo, depois de ativar o Chrome: o widget volta para o topo.

## Chrome nativo em Wayland

O mesmo kiosk com `--ozone-platform=wayland` abriu `about:blank` e não entrou em `_NET_CLIENT_LIST_STACKING`. O Screenshot do Shell recusou a captura, o grim não tem `wlr-screencopy`, e o `import` do root do X falhou. A ordem contra um fullscreen Wayland nativo não foi lida.

## (c) Alt+Espaço, "Sempre no topo"

Não executado. Não há como injetar a tecla daqui (`/dev/uinput` não está disponível para este usuário, e não há `xdotool`). O menu não foi aberto.

## O que ficou

A opção (a) manteve a janela no topo: widget e navegador em XWayland, no GNOME 46 em Wayland, sobre o Chrome em tela cheia. É a abordagem de AD-012. A opção (c) não foi operada.
