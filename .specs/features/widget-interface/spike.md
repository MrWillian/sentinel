# Spike da captura em escala 2

Probe no host, sessão GNOME com `DISPLAY=:0` e XWayland. O programa era `widget/examples/scale_spike.rs` e não entra no repositório. Foi `WidgetPaintable`, como no design, não um snapshot direto do widget.

```text
dev/cargo build -p sentinel-widget --example scale_spike
DISPLAY=:0 WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/run/user/1000 \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
  target/debug/examples/scale_spike light /tmp/spike-light
target/debug/examples/scale_spike dark /tmp/spike-dark
```

O binário define `GDK_BACKEND=x11` e `GDK_SCALE=2` antes do GTK iniciar. O host não tem `cargo`. O trecho que gravou o PNG:

```rust
let paintable = gtk4::WidgetPaintable::new(Some(window));
let snapshot = gtk4::Snapshot::new();
paintable.snapshot(&snapshot, width as f64, height as f64);
let node = snapshot.to_node().expect("node");
let texture = window.renderer().expect("renderer").render_texture(&node, None);
texture.save_to_png(path).expect("png");
```

Janela libadwaita sem decoração, `set_size_request(340, 620)`, rótulo `LIGHT` ou `DARK`. `StyleManager` em `ForceLight` e `ForceDark`, um processo para cada.

## Janela mapeada

`present()` e `connect_map`. No sinal de `map`, largura e altura ainda são 0 e o `Snapshot` não gera nó. Um timeout de 50 ms depois do `map` já vê a janela alocada (primeira tentativa). O idle do `map` não basta. A captura tenta a cada 50 ms, no máximo 2 s. Se largura ou altura continuam 0, sai com código diferente de zero e uma mensagem. Não fica pendurada.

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

Depois da alocação, `snapshot(largura * scale_factor, altura * scale_factor)`. Com a janela em 340×620 e `scale_factor` 2, esse bitmap sai 680×1240. O arquivo da captura é maior: 760×1240 no expandido e 520×280 na pílula. O bitmap da janela é composto no centro de um canvas branco desse tamanho. No expandido sobram 40 px de branco de cada lado. O PNG gravado é o canvas.
