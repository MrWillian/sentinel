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

## Correções do teste do dono (fase 6)

Medido em 2026-12-03 nesta máquina, com os binários de debug `./target/debug/sentinel daemon` e `./target/debug/sentinel-widget`, numa instância isolada com `DISPLAY=:0` (GNOME 46, Mutter) e também num `Xephyr` sem window manager.

| Defeito | Causa | Correção | Prova |
| --- | --- | --- | --- |
| 1. Ícones fora do centro | `GtkBox` vertical dava ao `GtkImage` dos cards a altura natural (16 px), que ficava no topo do quadrado; o título não tinha `valign` e os botões do cabeçalho também não | `vexpand` no ícone com `halign`/`valign` centro; `valign` centro no título, no alfinete e na seta | capturas `*.running.png`; ícone a 16 px no centro do quadrado de 40 px |
| 2. Pílula quebrada ao recolher | a pílula tinha `hexpand` e a janela recebia sempre `set_default_size(340, 64)`; a largura natural nunca entrava | `halign` início e `hexpand` falso na pílula; a janela assume a medida natural dela ao recolher e volta a 340×620 ao expandir | recolhido mediu 163×45 (sem texto picado nem listras) e 157×34 em outro conteúdo; x/y e `pinned` iguais nos dois sentidos |
| 3. JSON grande espremido | cada linha do bloco mono era uma `Box` horizontal com a ferramenta e um label `hexpand`; sobrava pouco para o texto | uma só `Label` quebrável (`WordChar`, sem elipse) ocupando a largura útil do card, com a ferramenta pintada por atributo Pango | pedido `AskUserQuestion` com 217 caracteres ocupou a largura toda e o card cresceu em altura |
| 4. Alfinete não funciona | o corpo inteiro estava dentro de um `gtk4::WindowHandle`, cujo gesto pega o clique da área toda | só o ponto, o título e a contagem ficam num handle; os botões ficam fora; o `_NET_WM_STATE_ABOVE` se repete 0/120/500 ms depois do clique | `xprop` com o Mutter: `pinned` alterna e `_NET_WM_STATE_ABOVE` entra e sai em 4 cliques seguidos, sobrevive a redraw e a recolher/expandir |
| 5. Ponto não muda com o daemon parado | o shutdown gracioso do daemon esperava a `GET /v1/stream` aberta, então o processo nunca saía no `SIGTERM` e o widget nunca via o stream cair | a stream termina no `watch` de parada; o widget repinta quando `down` muda | teste `daemon_stops_with_an_open_stream` falha sem a correção e passa com ela; ponto caiu ao tom de desconectado em ≤1 s e voltou ao de conectado quando o daemon subiu, com `Daemon parado` visível |

Limite desta medida: o `Xephyr` não tem window manager, então `_NET_WM_STATE` só foi conferido no `DISPLAY=:0`; e o dono precisa reiniciar `./target/debug/sentinel-widget` (e o daemon, se estiver rodando) para pegar o binário novo.
