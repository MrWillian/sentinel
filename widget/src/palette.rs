//! Widget color palette (AD-049, AD-055) and the WCAG 2.1 contrast math that proves it.
//!
//! Pure: no GTK. The stylesheet only uses `@sentinel_*` names; `define_colors`
//! produces the `@define-color` lines for the active theme.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn hex(value: u32) -> Rgb {
        Rgb {
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    fn luminance(self) -> f64 {
        fn channel(value: u8) -> f64 {
            let c = f64::from(value) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

/// Every color of one theme. `card_alpha` is 0..=255 (white card over the window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Window gradient stops, top-left to bottom-right (160deg).
    pub bg_stops: &'static [Rgb],
    pub solid: Rgb,
    pub fg: Rgb,
    pub dim: Rgb,
    pub card: Rgb,
    pub card_alpha: u8,
    pub line: Rgb,
    pub cyan: Rgb,
    pub teal: Rgb,
    /// Amber as a fill (band, counter, pill).
    pub amber: Rgb,
    /// Amber as text or border (AD-055: darker on the light theme).
    pub amber_text: Rgb,
    /// Text drawn on an amber fill.
    pub amber_fg: Rgb,
    pub bad: Rgb,
    pub code: Rgb,
    /// Text on the approve button gradient (fixed in both themes).
    pub ok_fg: Rgb,
    /// Approve button gradient, fixed in both themes (mockup `#2fd7c4` to `#5ad1ff`).
    pub ok_from: Rgb,
    pub ok_to: Rgb,
}

const DARK_STOPS: [Rgb; 3] = [Rgb::hex(0x1b1035), Rgb::hex(0x241653), Rgb::hex(0x2e0f3f)];
/// The mockup's light gradient has two stops (`#f6f4ff` to `#ebe7ff`); the middle
/// one is the same line at 55% (`#f0edff`), so both themes share the three-stop
/// CSS in `style.css`.
const LIGHT_STOPS: [Rgb; 3] = [Rgb::hex(0xf6f4ff), Rgb::hex(0xf0edff), Rgb::hex(0xebe7ff)];

pub fn colors(theme: Theme) -> Palette {
    match theme {
        Theme::Dark => Palette {
            bg_stops: &DARK_STOPS,
            solid: Rgb::hex(0x1b1035),
            fg: Rgb::hex(0xf1efff),
            dim: Rgb::hex(0xb7b0dc),
            card: Rgb::hex(0xffffff),
            card_alpha: 0x12,
            line: Rgb::hex(0x7b75b5),
            cyan: Rgb::hex(0x5ad1ff),
            teal: Rgb::hex(0x2fd7c4),
            amber: Rgb::hex(0xffb648),
            amber_text: Rgb::hex(0xffb648),
            amber_fg: Rgb::hex(0x1b1035),
            bad: Rgb::hex(0xff9db0),
            code: Rgb::hex(0x0f0822),
            ok_fg: Rgb::hex(0x10142e),
            ok_from: Rgb::hex(0x2fd7c4),
            ok_to: Rgb::hex(0x5ad1ff),
        },
        Theme::Light => Palette {
            bg_stops: &LIGHT_STOPS,
            solid: Rgb::hex(0xf6f4ff),
            fg: Rgb::hex(0x1b1035),
            dim: Rgb::hex(0x554c80),
            card: Rgb::hex(0xffffff),
            card_alpha: 0xff,
            line: Rgb::hex(0x7b75a8),
            cyan: Rgb::hex(0x0b6690),
            teal: Rgb::hex(0x0c6f63),
            amber: Rgb::hex(0xffb648),
            amber_text: Rgb::hex(0x9a5700),
            amber_fg: Rgb::hex(0x1b1035),
            bad: Rgb::hex(0xa3123a),
            code: Rgb::hex(0xefecff),
            ok_fg: Rgb::hex(0x10142e),
            ok_from: Rgb::hex(0x2fd7c4),
            ok_to: Rgb::hex(0x5ad1ff),
        },
    }
}

/// `@define-color sentinel_<name> #hex;` lines for the theme.
pub fn define_colors(theme: Theme) -> String {
    let p = colors(theme);
    let mut out = String::new();
    let mut line = |name: &str, hex: String| {
        out.push_str(&format!("@define-color sentinel_{name} {hex};\n"));
    };
    for (index, stop) in p.bg_stops.iter().enumerate() {
        line(&format!("bg_{index}"), stop.to_hex());
    }
    line("solid", p.solid.to_hex());
    line("fg", p.fg.to_hex());
    line("dim", p.dim.to_hex());
    line("card", format!("{}{:02x}", p.card.to_hex(), p.card_alpha));
    line("line", p.line.to_hex());
    line("cyan", p.cyan.to_hex());
    line("teal", p.teal.to_hex());
    line("amber", p.amber.to_hex());
    line("amber_text", p.amber_text.to_hex());
    line("amber_fg", p.amber_fg.to_hex());
    line("bad", p.bad.to_hex());
    line("code", p.code.to_hex());
    line("ok_fg", p.ok_fg.to_hex());
    line("ok_from", p.ok_from.to_hex());
    line("ok_to", p.ok_to.to_hex());
    out
}

/// WCAG 2.1 contrast ratio, 1.0 to 21.0.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (a.luminance(), b.luminance());
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Where a pair's color comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The window gradient, measured at every stop.
    Window,
    /// The card (translucent in dark), measured over every window stop.
    Card,
    Solid,
    Fg,
    Dim,
    Line,
    Cyan,
    Teal,
    Amber,
    AmberText,
    AmberFg,
    Bad,
    Code,
    OkFg,
    OkFrom,
    OkTo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Graphic,
}

impl Kind {
    pub fn minimum(self) -> f64 {
        match self {
            Kind::Text => 4.5,
            Kind::Graphic => 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub name: &'static str,
    pub fg: Slot,
    pub bg: Slot,
    pub kind: Kind,
}

const fn pair(name: &'static str, fg: Slot, bg: Slot, kind: Kind) -> Pair {
    Pair { name, fg, bg, kind }
}

use Kind::{Graphic, Text};
use Slot::*;

/// Every foreground/background pair the widget draws.
pub const PAIRS: &[Pair] = &[
    pair("header title", Fg, Window, Text),
    pair("group title: asks permission", AmberText, Window, Text),
    pair("group title: waiting", Cyan, Window, Text),
    pair("group title: running", Dim, Window, Text),
    pair("group title: finished", Teal, Window, Text),
    pair("counter amber: number and label", AmberFg, Amber, Text),
    pair("counter neutral: number and label", Dim, Card, Text),
    pair("request band: text and time", AmberFg, Amber, Text),
    pair("session name", Fg, Card, Text),
    pair("card subtitle: asks permission", AmberText, Card, Text),
    pair("card subtitle and state", Dim, Card, Text),
    pair("request card: place", Dim, Solid, Text),
    pair("code block: tool", Cyan, Code, Text),
    pair("code block: command", Fg, Code, Text),
    pair("button approve on teal", OkFg, OkFrom, Text),
    pair("button approve on cyan", OkFg, OkTo, Text),
    pair("button deny", Bad, Card, Text),
    pair("button always and open", Fg, Card, Text),
    pair("pill pending", AmberFg, Amber, Text),
    pair("pill calm", Fg, Solid, Text),
    pair("header connection dot and pin", Cyan, Window, Graphic),
    pair("header collapse and close", Fg, Window, Graphic),
    pair("counter amber border", AmberText, Window, Graphic),
    pair("counter neutral border", Line, Window, Graphic),
    pair(
        "request card border over window",
        AmberText,
        Window,
        Graphic,
    ),
    pair("request card border over card", AmberText, Card, Graphic),
    pair("waiting icon", Cyan, Card, Graphic),
    pair("running icon", Dim, Card, Graphic),
    pair("finished check", Teal, Card, Graphic),
    pair("finished close", Fg, Card, Graphic),
];

fn blend(top: Rgb, alpha: u8, under: Rgb) -> Rgb {
    let mix = |t: u8, u: u8| {
        let a = f64::from(alpha) / 255.0;
        (f64::from(t) * a + f64::from(u) * (1.0 - a)).round() as u8
    };
    Rgb {
        r: mix(top.r, under.r),
        g: mix(top.g, under.g),
        b: mix(top.b, under.b),
    }
}

/// Concrete colors a slot can take (several for gradients and translucency).
/// Contrast is measured only at the gradient stops (the window stops and the
/// approve button ends), not along the continuous gradients between them.
pub fn samples(p: &Palette, slot: Slot) -> Vec<Rgb> {
    match slot {
        Window => p.bg_stops.to_vec(),
        Card => p
            .bg_stops
            .iter()
            .map(|s| blend(p.card, p.card_alpha, *s))
            .collect(),
        Solid => vec![p.solid],
        Fg => vec![p.fg],
        Dim => vec![p.dim],
        Line => vec![p.line],
        Cyan => vec![p.cyan],
        Teal => vec![p.teal],
        Amber => vec![p.amber],
        AmberText => vec![p.amber_text],
        AmberFg => vec![p.amber_fg],
        Bad => vec![p.bad],
        Code => vec![p.code],
        OkFg => vec![p.ok_fg],
        OkFrom => vec![p.ok_from],
        OkTo => vec![p.ok_to],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [Theme; 2] = [Theme::Light, Theme::Dark];

    fn blend(top: Rgb, alpha: u8, under: Rgb) -> Rgb {
        let mix = |t: u8, u: u8| {
            let a = f64::from(alpha) / 255.0;
            (f64::from(t) * a + f64::from(u) * (1.0 - a)).round() as u8
        };
        Rgb {
            r: mix(top.r, under.r),
            g: mix(top.g, under.g),
            b: mix(top.b, under.b),
        }
    }

    /// Concrete colors a slot can take (several for gradients and translucency).
    /// Contrast is measured only at the gradient stops (the window stops and the
    /// approve button ends), not along the continuous gradients between them.
    fn samples(p: &Palette, slot: Slot) -> Vec<Rgb> {
        match slot {
            Window => p.bg_stops.to_vec(),
            Card => p
                .bg_stops
                .iter()
                .map(|s| blend(p.card, p.card_alpha, *s))
                .collect(),
            Solid => vec![p.solid],
            Fg => vec![p.fg],
            Dim => vec![p.dim],
            Line => vec![p.line],
            Cyan => vec![p.cyan],
            Teal => vec![p.teal],
            Amber => vec![p.amber],
            AmberText => vec![p.amber_text],
            AmberFg => vec![p.amber_fg],
            Bad => vec![p.bad],
            Code => vec![p.code],
            OkFg => vec![p.ok_fg],
            OkFrom => vec![p.ok_from],
            OkTo => vec![p.ok_to],
        }
    }

    fn failures(kind: Kind) -> Vec<String> {
        let mut out = Vec::new();
        for theme in THEMES {
            let p = colors(theme);
            for pair in PAIRS.iter().filter(|pair| pair.kind == kind) {
                for fg in samples(&p, pair.fg) {
                    for bg in samples(&p, pair.bg) {
                        let ratio = contrast(fg, bg);
                        if ratio < kind.minimum() {
                            out.push(format!(
                                "{theme:?} {}: {} on {} = {ratio:.2}",
                                pair.name,
                                fg.to_hex(),
                                bg.to_hex()
                            ));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn dark_and_light_values_match_the_mockup() {
        let dark = colors(Theme::Dark);
        let hexes = |p: &Palette| p.bg_stops.iter().map(|s| s.to_hex()).collect::<Vec<_>>();
        assert_eq!(hexes(&dark), ["#1b1035", "#241653", "#2e0f3f"]);
        assert_eq!(dark.fg.to_hex(), "#f1efff");
        assert_eq!(dark.dim.to_hex(), "#b7b0dc");
        assert_eq!(
            (dark.card.to_hex().as_str(), dark.card_alpha),
            ("#ffffff", 0x12)
        );
        assert_eq!(dark.line.to_hex(), "#7b75b5");
        assert_eq!(dark.cyan.to_hex(), "#5ad1ff");
        assert_eq!(dark.teal.to_hex(), "#2fd7c4");
        assert_eq!(dark.amber.to_hex(), "#ffb648");
        assert_eq!(dark.amber_text.to_hex(), "#ffb648");
        assert_eq!(dark.amber_fg.to_hex(), "#1b1035");
        assert_eq!(dark.bad.to_hex(), "#ff9db0");
        assert_eq!(dark.code.to_hex(), "#0f0822");
        assert_eq!(dark.ok_fg.to_hex(), "#10142e");
        assert_eq!(dark.ok_from.to_hex(), "#2fd7c4");
        assert_eq!(dark.ok_to.to_hex(), "#5ad1ff");

        let light = colors(Theme::Light);
        assert_eq!(hexes(&light), ["#f6f4ff", "#f0edff", "#ebe7ff"]);
        assert_eq!(light.fg.to_hex(), "#1b1035");
        assert_eq!(light.dim.to_hex(), "#554c80");
        assert_eq!(
            (light.card.to_hex().as_str(), light.card_alpha),
            ("#ffffff", 0xff)
        );
        assert_eq!(light.line.to_hex(), "#7b75a8");
        assert_eq!(light.cyan.to_hex(), "#0b6690");
        assert_eq!(light.teal.to_hex(), "#0c6f63");
        assert_eq!(light.amber.to_hex(), "#ffb648");
        assert_eq!(light.amber_text.to_hex(), "#9a5700");
        assert_eq!(light.bad.to_hex(), "#a3123a");
        assert_eq!(light.code.to_hex(), "#efecff");
        assert_eq!(light.amber_fg.to_hex(), "#1b1035");
        assert_eq!(light.ok_fg.to_hex(), "#10142e");
        assert_eq!(light.ok_from.to_hex(), "#2fd7c4");
        assert_eq!(light.ok_to.to_hex(), "#5ad1ff");

        let css = define_colors(Theme::Dark);
        assert!(css.contains("@define-color sentinel_amber #ffb648;\n"));
        assert!(css.contains("@define-color sentinel_card #ffffff12;\n"));
        assert!(
            define_colors(Theme::Light).contains("@define-color sentinel_amber_text #9a5700;\n")
        );
    }

    #[test]
    fn light_middle_stop_is_the_55_percent_point_of_the_two_stop_mockup_gradient() {
        let light = colors(Theme::Light);
        let (from, to) = (light.bg_stops[0], light.bg_stops[2]);
        let mid =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * 0.55).round() as u8;
        let expected = Rgb {
            r: mid(from.r, to.r),
            g: mid(from.g, to.g),
            b: mid(from.b, to.b),
        };
        assert_eq!(light.bg_stops[1], expected);
    }

    #[test]
    fn both_themes_define_the_three_window_stops() {
        for theme in THEMES {
            let css = define_colors(theme);
            for name in ["bg_0", "bg_1", "bg_2"] {
                assert!(
                    css.contains(&format!("@define-color sentinel_{name} ")),
                    "{theme:?} {name}"
                );
            }
        }
    }

    #[test]
    fn contrast_follows_wcag() {
        let black = Rgb::hex(0x000000);
        let white = Rgb::hex(0xffffff);
        assert!((contrast(black, white) - 21.0).abs() < 1e-9);
        assert!((contrast(white, white) - 1.0).abs() < 1e-9);
        // AD-055 reference: #9a5700 on #f6f4ff is 5.16:1.
        let ratio = contrast(Rgb::hex(0x9a5700), Rgb::hex(0xf6f4ff));
        assert!((ratio - 5.16).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn every_text_pair_has_4_5_to_1_in_both_themes() {
        let bad = failures(Text);
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn every_graphic_pair_has_3_to_1_in_both_themes() {
        let bad = failures(Graphic);
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
