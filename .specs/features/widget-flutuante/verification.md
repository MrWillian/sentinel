# Medições da fase 6

Medido em 2026-11-29 neste computador (GNOME Shell 46, Wayland). Binários de `dev/cargo build --release -p sentinel -p sentinel-widget`, com a janela mapeada (`Sentinel`, 310 px) e o daemon sem sessão ativa.

| Processo | RSS | Meta |
| --- | --- | --- |
| `sentinel-widget` | 161704 KiB (158 MB) | ≤ 80 MB |
| `sentinel daemon` | 7192 KiB (7.0 MB) | ≤ 30 MB |

O daemon cabe na meta. O widget de release não: 158 MB, acima dos 80 MB. O design já deixa a extração de um `sentinel-core` para um ciclo próprio se a meta estourar. Não houve essa extração aqui.

`ldd target/release/sentinel` não lista `libgtk` nem `libadwaita`.

Latência do clique até o hook: não medida. Não houve pedido de permissão ao vivo nesta sessão.
