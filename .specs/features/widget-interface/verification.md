# Medições do redesenho

Medido em 2026-12-02 neste computador (GNOME Shell 46, Wayland). Binários de `dev/cargo build --release -p sentinel -p sentinel-widget`. A janela de release ficou mapeada (`Sentinel`, 340 px) e ociosa. O daemon já estava no ar, sem sessão nova aberta por esta medida, e não foi reiniciado.

| Processo | Agora | Fase 6 | Meta da fase 6 |
| --- | --- | --- | --- |
| `sentinel-widget` | 178532 KiB (174 MB); CPU ociosa 0,8% | 161704 KiB (158 MB); CPU não registrada | ≤ 80 MB |
| `sentinel daemon` | 6828 KiB (6,7 MB) | 7192 KiB (7,0 MB) | ≤ 30 MB |

A amostra do widget é depois de 8 s mapeado, e a CPU é a dos 5 s seguintes. Uma amostra aos 2 s deu 174376 KiB e 0,7%.

O daemon continua abaixo da fase 6 e dos 30 MB. O widget fica 16828 KiB acima dos 158 MB da fase 6, cerca de 10%. A fase 6 não registrou CPU; a ociosa desta medida ficou abaixo de 1%.

`ldd target/release/sentinel` não lista `libgtk`, `libadwaita` nem `libgdk`. `ldd target/release/sentinel-widget` lista `libgtk-4`, `libadwaita-1` e `libgdk_pixbuf-2.0` (puxada pelo GTK). `cargo tree -p sentinel-widget --depth 1` tem como UI `gtk4`, `libadwaita` e `gdk4-x11`. Não entrou outro toolkit.

O accent nas capturas deste host saiu oliva (ponto, Aprovar, alfinete e Esperando você), não o azul do mockup. É o accent do sistema. O `--capture` não troca essa cor.
