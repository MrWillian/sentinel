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
