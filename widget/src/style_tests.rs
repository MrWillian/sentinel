fn spacing_ok(css: &str) -> bool {
    for (name, value) in declarations(css) {
        if is_spacing(&name) && px_lengths(&value).any(|px| px % 4 != 0) {
            return false;
        }
    }
    true
}

fn colors_ok(css: &str) -> bool {
    let lower = css.to_ascii_lowercase();
    if lower.contains("rgb(") || lower.contains("rgba(") {
        return false;
    }
    let bytes = css.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'#' {
            continue;
        }
        let hex = css[index + 1..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .count();
        if matches!(hex, 3 | 4 | 6 | 8) {
            return false;
        }
    }
    true
}

fn is_spacing(name: &str) -> bool {
    matches!(
        name,
        "margin"
            | "margin-top"
            | "margin-right"
            | "margin-bottom"
            | "margin-left"
            | "padding"
            | "padding-top"
            | "padding-right"
            | "padding-bottom"
            | "padding-left"
            | "gap"
            | "row-gap"
            | "column-gap"
    )
}

fn declarations(css: &str) -> Vec<(String, String)> {
    let mut bare = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        bare.push_str(&rest[..start]);
        rest = match rest[start + 2..].find("*/") {
            Some(end) => &rest[start + 2 + end + 2..],
            None => "",
        };
    }
    bare.push_str(rest);
    bare.split(';')
        .filter_map(|part| {
            let (name, value) = part.split_once(':')?;
            let name = name.split('{').next_back()?.trim().to_string();
            if name.is_empty() || name.contains('}') {
                return None;
            }
            Some((name, value.trim().to_string()))
        })
        .collect()
}

fn px_lengths(value: &str) -> impl Iterator<Item = i32> + '_ {
    value.match_indices("px").filter_map(|(end, _)| {
        let head = value[..end].trim_end();
        let start = head
            .rfind(|c: char| !c.is_ascii_digit() && c != '-')
            .map(|index| index + 1)
            .unwrap_or(0);
        head[start..].parse().ok()
    })
}

#[test]
fn spacing_is_a_multiple_of_four() {
    let css = include_str!("style.css");
    assert!(spacing_ok(css), "{css}");
    assert!(!spacing_ok("margin: 6px;"));
    assert!(spacing_ok("margin: 8px;"));
    assert!(spacing_ok("border: 1px solid @warning_color;"));
}

#[test]
fn stylesheet_uses_only_theme_colors() {
    let css = include_str!("style.css");
    assert!(colors_ok(css), "{css}");
    assert!(!colors_ok("color: #fff;"));
    assert!(!colors_ok("color: rgb(1, 2, 3);"));
    assert!(!colors_ok("color: rgba(1, 2, 3, 0.5);"));
    assert!(colors_ok("color: @accent_color;"));
}

fn sentinel_names(css: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = css;
    while let Some(at) = rest.find("@sentinel_") {
        let tail = &rest[at + 1..];
        let len = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .count();
        names.push(tail[..len].to_string());
        rest = &tail[len..];
    }
    names
}

#[test]
fn style_css_has_no_hex_colors() {
    let css = include_str!("style.css");
    assert!(colors_ok(css), "{css}");
}

#[test]
fn every_sentinel_color_in_style_css_is_defined_by_the_palette() {
    use crate::palette::{define_colors, Theme};
    let css = include_str!("style.css");
    let names = sentinel_names(css);
    assert!(!names.is_empty());
    for theme in [Theme::Light, Theme::Dark] {
        let defined = define_colors(theme);
        for name in &names {
            assert!(
                defined.contains(&format!("@define-color {name} ")),
                "{name} is not defined for {theme:?}"
            );
        }
    }
}

#[test]
fn style_css_sets_no_font_family() {
    let css = include_str!("style.css");
    let code: String = declarations(css)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!code.contains("font-family"));
    assert!(!code.contains("font:"));
}

#[test]
fn style_css_has_the_v3_classes_and_request_glow() {
    let css = include_str!("style.css");
    for class in [
        ".summary-chip.attention",
        ".request-band",
        ".request-card.arriving",
        ".session.done",
        ".pill.hot",
        ".pill-icon",
    ] {
        assert!(css.contains(class), "{class}");
    }
    assert!(css.contains("border: 2px solid @sentinel_amber;"));
    assert!(css.contains("box-shadow: 0 0 22px"));
}

#[test]
fn the_window_background_is_the_palette_gradient_at_160_degrees() {
    let css = include_str!("style.css");
    let rule = css
        .split("}")
        .find(|block| block.contains(".sentinel-scroll"))
        .expect(".sentinel-scroll rule");
    assert!(rule
        .contains("linear-gradient(160deg, @sentinel_bg_0, @sentinel_bg_1 55%, @sentinel_bg_2)"));
}

/// The declarations of the rule whose selector list has `selector`.
fn rule_of<'a>(css: &'a str, selector: &str) -> &'a str {
    css.split('}')
        .filter_map(|block| block.split_once('{'))
        .find(|(selectors, _)| {
            let selectors = selectors.rsplit("*/").next().unwrap_or(selectors);
            selectors.split(',').any(|one| one.trim() == selector)
        })
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("no rule for {selector}"))
}

#[test]
fn the_second_line_uses_the_dim_token() {
    let rule = rule_of(include_str!("style.css"), ".second-line");
    assert!(rule.contains("color: @sentinel_dim;"), "{rule}");
    assert!(!rule.contains("opacity"), "{rule}");
}

#[test]
fn the_state_dot_on_the_symbol_has_its_ring() {
    let rule = rule_of(include_str!("style.css"), ".symbol .dot");
    assert!(
        rule.contains("border: 2px solid @sentinel_solid;"),
        "{rule}"
    );
}
