//! One place for the name and the symbol of each agent (AD-068).

use gtk4::{gdk, glib};
use sentinel::agent::Agent;
use std::cell::RefCell;

/// The neutral shape of an agent: ring, triangle, brackets and, for one the
/// widget does not know, a hexagon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Claude,
    Cursor,
    Opencode,
    Outro,
}

impl Symbol {
    /// The agent's name in text; `None` for one the widget does not know, whose
    /// name is what the session sent.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Symbol::Claude => Some(Agent::Claude.label()),
            Symbol::Cursor => Some(Agent::Cursor.label()),
            Symbol::Opencode => Some(Agent::Opencode.label()),
            Symbol::Outro => None,
        }
    }
}

/// The symbol and the text name of the `agent` a session sent. Empty is Claude.
pub fn look(wire: &str) -> (Symbol, String) {
    let symbol = match wire {
        "" => Symbol::Claude,
        other => match Agent::from_wire(other) {
            Some(Agent::Claude) => Symbol::Claude,
            Some(Agent::Cursor) => Symbol::Cursor,
            Some(Agent::Opencode) => Symbol::Opencode,
            Some(Agent::Grok) | None => Symbol::Outro,
        },
    };
    (symbol, symbol.name().unwrap_or(wire).to_string())
}

/// The surface a symbol is drawn on. The amber request band is bright, so in
/// the dark theme the tile uses a darker fill to keep 3:1 against the band
/// (WCAG 1.4.11) without changing the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Card,
    Amber,
}

/// The drawing for the theme on a card; its colours are fixed in the file.
pub fn svg(symbol: Symbol, dark: bool) -> &'static [u8] {
    svg_on(symbol, dark, Surface::Card)
}

/// The drawing for the theme and surface; every variant keeps the same shape
/// and only the tile and glyph colours follow the surface contrast.
pub fn svg_on(symbol: Symbol, dark: bool, surface: Surface) -> &'static [u8] {
    macro_rules! file {
        ($name:literal) => {
            include_bytes!(concat!("../assets/simbolo-", $name, ".svg"))
        };
    }
    match (symbol, dark, surface) {
        (Symbol::Claude, true, Surface::Amber) => file!("claude-dark-band"),
        (Symbol::Cursor, true, Surface::Amber) => file!("cursor-dark-band"),
        (Symbol::Opencode, true, Surface::Amber) => file!("opencode-dark-band"),
        (Symbol::Outro, true, Surface::Amber) => file!("outro-dark-band"),
        (Symbol::Claude, true, Surface::Card) => file!("claude-dark"),
        (Symbol::Claude, false, _) => file!("claude-light"),
        (Symbol::Cursor, true, Surface::Card) => file!("cursor-dark"),
        (Symbol::Cursor, false, _) => file!("cursor-light"),
        (Symbol::Opencode, true, Surface::Card) => file!("opencode-dark"),
        (Symbol::Opencode, false, _) => file!("opencode-light"),
        (Symbol::Outro, true, Surface::Card) => file!("outro-dark"),
        (Symbol::Outro, false, _) => file!("outro-light"),
    }
}

/// [`svg`] decoded, once per symbol, theme and surface on the thread that
/// draws. `None` when the system has no SVG loader.
pub fn texture(symbol: Symbol, dark: bool) -> Option<gdk::Texture> {
    texture_on(symbol, dark, Surface::Card)
}

/// [`texture`] for a surface.
pub fn texture_on(symbol: Symbol, dark: bool, surface: Surface) -> Option<gdk::Texture> {
    type Cache = Vec<((Symbol, bool, Surface), Option<gdk::Texture>)>;
    thread_local! {
        static CACHE: RefCell<Cache> = const { RefCell::new(Vec::new()) };
    }
    CACHE.with(|cache| {
        let key = (symbol, dark, surface);
        if let Some((_, texture)) = cache.borrow().iter().find(|(k, _)| *k == key) {
            return texture.clone();
        }
        let bytes = glib::Bytes::from_static(svg_on(symbol, dark, surface));
        let texture = gdk::Texture::from_bytes(&bytes).ok();
        cache.borrow_mut().push((key, texture.clone()));
        texture
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk4::prelude::*;

    const ALL: [Symbol; 4] = [
        Symbol::Claude,
        Symbol::Cursor,
        Symbol::Opencode,
        Symbol::Outro,
    ];

    #[test]
    fn each_known_agent_has_its_shape() {
        let cases = [
            // A ring with a centre dot.
            ("claude", Symbol::Claude, r#"r="8" fill="none""#),
            // A triangle: three corners, closed.
            ("cursor", Symbol::Cursor, r#"d="M16 6.5 26 24.5H6z""#),
            // Two angle brackets.
            (
                "opencode",
                Symbol::Opencode,
                r#"d="M12 9 5.5 16 12 23M20 9l6.5 7L20 23""#,
            ),
            // A hexagon.
            (
                "outro-agente",
                Symbol::Outro,
                r#"d="M16 6.5l8.2 4.75v9.5L16 25.5l-8.2-4.75v-9.5z""#,
            ),
        ];
        for (wire, symbol, shape) in cases {
            assert_eq!(look(wire).0, symbol, "{wire}");
            for dark in [true, false] {
                let text = std::str::from_utf8(svg(symbol, dark)).unwrap();
                assert!(text.contains(shape), "{wire} dark={dark}: {text}");
            }
        }
        // The Grok takes the hexagon and gets its name with its own task.
        for agent in [Agent::Claude, Agent::Cursor, Agent::Opencode] {
            assert_eq!(look(agent.wire()).1, agent.label());
        }
        assert_eq!(look("outro-agente").1, "outro-agente");
    }

    #[test]
    fn every_symbol_decodes_in_both_themes() {
        for symbol in ALL {
            assert_ne!(svg(symbol, true), svg(symbol, false), "{symbol:?}");
            for dark in [true, false] {
                let texture = texture(symbol, dark)
                    .unwrap_or_else(|| panic!("{symbol:?} dark={dark} did not decode"));
                assert_eq!((texture.width(), texture.height()), (128, 128));
            }
        }
    }

    #[test]
    fn empty_agent_is_claude() {
        assert_eq!(look(""), (Symbol::Claude, "Claude".to_string()));
    }

    /// The tile fill and the glyph colour as written in the SVG file.
    fn svg_colors(bytes: &[u8]) -> (crate::palette::Rgb, crate::palette::Rgb) {
        use crate::palette::Rgb;
        let text = std::str::from_utf8(bytes).expect("SVG is UTF-8");
        let rect = text.find("<rect").expect("a rect tile");
        let tile_at = rect + text[rect..].find("fill=\"#").expect("tile fill") + 7;
        let tile = Rgb::hex(u32::from_str_radix(&text[tile_at..tile_at + 6], 16).unwrap());
        let glyph_at = text.find("color:#").expect("glyph colour") + 7;
        let glyph = Rgb::hex(u32::from_str_radix(&text[glyph_at..glyph_at + 6], 16).unwrap());
        (tile, glyph)
    }

    #[test]
    fn every_symbol_contrasts_with_every_surface_in_both_themes() {
        use crate::palette::{colors, contrast, samples, Slot, Theme};
        const SURFACES: [(&str, Slot); 4] = [
            ("card", Slot::Card),
            ("solid", Slot::Solid),
            ("window", Slot::Window),
            ("amber band", Slot::Amber),
        ];
        let mut failures = Vec::new();
        for theme in [Theme::Light, Theme::Dark] {
            let dark = theme == Theme::Dark;
            let palette = colors(theme);
            for symbol in ALL {
                for (surface_name, slot) in SURFACES {
                    let surface = if matches!(slot, Slot::Amber) {
                        Surface::Amber
                    } else {
                        Surface::Card
                    };
                    let (tile, glyph) = svg_colors(svg_on(symbol, dark, surface));
                    let glyph_ratio = contrast(glyph, tile);
                    if glyph_ratio < 3.0 {
                        failures.push(format!(
                            "{theme:?} {symbol:?} glyph {} on tile {} = {glyph_ratio:.2}",
                            glyph.to_hex(),
                            tile.to_hex()
                        ));
                    }
                    for background in samples(&palette, slot) {
                        let ratio = contrast(tile, background);
                        if ratio < 3.0 {
                            failures.push(format!(
                                "{theme:?} {symbol:?} tile {} on {surface_name} {} = {ratio:.2}",
                                tile.to_hex(),
                                background.to_hex()
                            ));
                        }
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn every_surface_variant_decodes_in_both_themes() {
        for symbol in ALL {
            for dark in [true, false] {
                for surface in [Surface::Card, Surface::Amber] {
                    let texture = texture_on(symbol, dark, surface).unwrap_or_else(|| {
                        panic!("{symbol:?} dark={dark} surface={surface:?} did not decode")
                    });
                    assert_eq!((texture.width(), texture.height()), (128, 128));
                }
            }
        }
        assert_ne!(
            svg_on(Symbol::Claude, true, Surface::Amber),
            svg(Symbol::Claude, true),
            "the dark amber band has its own tile"
        );
    }

    #[test]
    fn the_dark_band_variant_keeps_the_drawing() {
        for symbol in ALL {
            let card = std::str::from_utf8(svg(symbol, true)).unwrap();
            let band = std::str::from_utf8(svg_on(symbol, true, Surface::Amber)).unwrap();
            let drawing = |svg: &str| {
                svg.split_once("/>")
                    .expect("tile and drawing")
                    .1
                    .to_string()
            };
            assert_eq!(drawing(card), drawing(band), "{symbol:?}");
        }
    }
}
