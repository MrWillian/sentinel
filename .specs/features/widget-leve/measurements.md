# Widget leve: medidas da fase 2

## Passo 1: imagem de perf com as bibliotecas do desktop

`dev/perf/Dockerfile.noble` (imagem `sentinel-perf:noble`), escolhida com `PERF_IMAGE=noble dev/perf/container.sh`. A imagem de desenvolvimento (bookworm, GTK 4.8.3) continua como está.

| Pacote | Desktop do dono | `sentinel-perf:noble` |
| --- | --- | --- |
| `libgtk-4-1` | 4.14.5+ds-0ubuntu0.10 | 4.14.5+ds-0ubuntu0.10 |
| `libadwaita-1-0` | 1.5.0-1ubuntu2 | 1.5.0-1ubuntu2 |
| glibc | 2.39 | 2.39 (Ubuntu 24.04) |
| rustc | (não instalado) | 1.95.0 |

Além das versões, a imagem leva o que o widget também mapeia no desktop: `librsvg` com o loader SVG, a fonte Ubuntu, os temas Yaru, as bibliotecas GL e os módulos ibus, gvfs e gstreamer. O `container.sh` monta as fontes do host só para leitura (`/usr/share/fonts`, `/etc/fonts`, `/var/cache/fontconfig`) e grava a fonte e o tema de ícones do dono em `settings.ini`. Contêiner com `--cpus 2 --memory 4g`, Xvfb 1280x800x24.
