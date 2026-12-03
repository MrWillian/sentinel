# Spike da captura em escala 2

Probe no host, sessão GNOME com `DISPLAY=:0` e XWayland (`GDK_BACKEND=x11`). O programa era `widget/examples/scale_spike.rs` e não entra no repositório. `GDK_SCALE=2` foi definido antes do GTK iniciar.

Janela libadwaita sem decoração, `set_size_request(340, 620)`, rótulo `LIGHT` ou `DARK`. `StyleManager` em `ForceLight` e `ForceDark`, um processo para cada.

## Janela mapeada

`present()` e `connect_map`. No sinal de `map`, largura e altura ainda são 0 e o `Snapshot` não gera nó. Um timeout de 50 ms depois do `map` já vê a janela alocada (primeira tentativa). A captura espera largura e altura maiores que zero. O idle do `map` não basta.

`default_width` e `default_height` não seguram a altura: com só um rótulo a janela ficou 340×384. `set_size_request(340, 620)` segura 340×620.

## Tamanho do PNG

`scale_factor` do widget e da surface é 2. A surface mede 340×620. `GDK_SCALE` não multiplica o PNG. O tamanho do PNG é o tamanho passado para `snapshot`.

| snapshot | PNG |
| --- | --- |
| 340×620 | 340×620 |
| 680×1240 | 680×1240 |

## Tema forçado

Os dois temas aparecem. Pixel do centro, opaco:

- Claro: 250, 250, 250
- Escuro: 44, 44, 44

## O que a T11 usa

Depois da alocação, `snapshot(largura * scale_factor, altura * scale_factor)`. Com a janela em 340×620 e `scale_factor` 2, o PNG sai 680×1240.
