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
            None => Symbol::Outro,
        },
    };
    (symbol, symbol.name().unwrap_or(wire).to_string())
}

/// The drawing for the theme; its colours are fixed in the file.
pub fn svg(symbol: Symbol, dark: bool) -> &'static [u8] {
    macro_rules! file {
        ($name:literal) => {
            include_bytes!(concat!("../assets/simbolo-", $name, ".svg"))
        };
    }
    match (symbol, dark) {
        (Symbol::Claude, true) => file!("claude-dark"),
        (Symbol::Claude, false) => file!("claude-light"),
        (Symbol::Cursor, true) => file!("cursor-dark"),
        (Symbol::Cursor, false) => file!("cursor-light"),
        (Symbol::Opencode, true) => file!("opencode-dark"),
        (Symbol::Opencode, false) => file!("opencode-light"),
        (Symbol::Outro, true) => file!("outro-dark"),
        (Symbol::Outro, false) => file!("outro-light"),
    }
}

/// [`svg`] decoded, once per symbol and theme on the thread that draws. `None`
/// when the system has no SVG loader.
pub fn texture(symbol: Symbol, dark: bool) -> Option<gdk::Texture> {
    type Cache = Vec<((Symbol, bool), Option<gdk::Texture>)>;
    thread_local! {
        static CACHE: RefCell<Cache> = const { RefCell::new(Vec::new()) };
    }
    CACHE.with(|cache| {
        let key = (symbol, dark);
        if let Some((_, texture)) = cache.borrow().iter().find(|(k, _)| *k == key) {
            return texture.clone();
        }
        let bytes = glib::Bytes::from_static(svg(symbol, dark));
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
                "grok",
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
        for agent in Agent::ALL {
            assert_eq!(look(agent.wire()).1, agent.label());
        }
        assert_eq!(look("grok").1, "grok");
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
}
