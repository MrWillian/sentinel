//! Renderer environment of the widget (AD-032). The rules are pure.

use sentinel::config::{Paths, WidgetRenderer};

/// Applies the plan to this process. It must be the first call of `main`:
/// `set_var` is not safe once another thread exists, and GTK reads these on init.
pub fn prepare() {
    let current_env =
        |name: &str| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned());
    // The version calls are valid before `gtk_init`.
    let gtk_version =
        Some((gtk4::major_version(), gtk4::minor_version())).filter(|version| version.0 > 0);
    for (name, value) in plan(
        WidgetRenderer::load(&Paths::from_env()),
        current_env("SENTINEL_WIDGET_RENDERER").as_deref(),
        &current_env,
        gtk_version,
    ) {
        std::env::set_var(name, value);
    }
}

/// The config says how to draw; `SENTINEL_WIDGET_RENDERER` wins when it is `leve` or `padrao`.
pub fn mode(config: WidgetRenderer, override_var: Option<&str>) -> WidgetRenderer {
    override_var
        .and_then(WidgetRenderer::parse)
        .unwrap_or(config)
}

/// The mode this process runs in, from the same inputs `prepare` used.
pub fn current_mode(paths: &Paths) -> WidgetRenderer {
    mode(
        WidgetRenderer::load(paths),
        std::env::var("SENTINEL_WIDGET_RENDERER").ok().as_deref(),
    )
}

/// The stderr line that says which renderer GTK picked (LEVE-08, LEVE-09).
pub fn renderer_line(renderer: &str, mode: WidgetRenderer) -> String {
    let mut line = format!("sentinel-widget: renderer={renderer} modo={}", mode.name());
    if mode == WidgetRenderer::Leve && renderer != "GskCairoRenderer" {
        line.push_str(" aviso=renderer-ignorado");
    }
    line
}

/// Variables to set before GTK starts. `gtk_version` is `(major, minor)` of the running GTK.
pub fn plan(
    config: WidgetRenderer,
    override_var: Option<&str>,
    current_env: &dyn Fn(&str) -> Option<String>,
    gtk_version: Option<(u32, u32)>,
) -> Vec<(String, String)> {
    let mut vars = vec![("GDK_BACKEND".to_string(), "x11".to_string())];
    if mode(config, override_var) == WidgetRenderer::Padrao {
        return vars;
    }
    if current_env("GSK_RENDERER").is_none() {
        vars.push(("GSK_RENDERER".to_string(), "cairo".to_string()));
    }
    // An unreadable version gets both spellings: GTK ignores the one it does not know.
    let (disable, debug) = match gtk_version {
        Some(version) => (version >= (4, 16), version < (4, 16)),
        None => (true, true),
    };
    for (wanted, name, item) in [
        (disable, "GDK_DISABLE", "gl"),
        (debug, "GDK_DEBUG", "gl-disable"),
    ] {
        if !wanted {
            continue;
        }
        if let Some(value) = with_item(current_env(name), item) {
            vars.push((name.to_string(), value));
        }
    }
    vars
}

/// Appends `item` to a comma separated list; `None` when the list already has it.
fn with_item(list: Option<String>, item: &str) -> Option<String> {
    match list {
        Some(list) if list.split(',').any(|have| have.trim() == item) => None,
        Some(list) if !list.is_empty() => Some(format!("{list},{item}")),
        _ => Some(item.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use WidgetRenderer::{Leve, Padrao};

    fn planned(
        config: WidgetRenderer,
        override_var: Option<&str>,
        current: &[(&str, &str)],
        gtk_version: Option<(u32, u32)>,
    ) -> Vec<(String, String)> {
        let current_env = |name: &str| {
            current
                .iter()
                .find(|(have, _)| *have == name)
                .map(|(_, value)| value.to_string())
        };
        plan(config, override_var, &current_env, gtk_version)
    }

    fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    const LIGHT_414: &[(&str, &str)] = &[
        ("GDK_BACKEND", "x11"),
        ("GSK_RENDERER", "cairo"),
        ("GDK_DEBUG", "gl-disable"),
    ];

    #[test]
    fn renderer_line_format() {
        assert_eq!(
            renderer_line("GskCairoRenderer", Leve),
            "sentinel-widget: renderer=GskCairoRenderer modo=leve"
        );
        assert_eq!(
            renderer_line("GskNglRenderer", Padrao),
            "sentinel-widget: renderer=GskNglRenderer modo=padrao"
        );
        assert_eq!(
            renderer_line("GskCairoRenderer", Padrao),
            "sentinel-widget: renderer=GskCairoRenderer modo=padrao"
        );
    }

    #[test]
    fn renderer_line_warns_when_ignored() {
        assert_eq!(
            renderer_line("GskNglRenderer", Leve),
            "sentinel-widget: renderer=GskNglRenderer modo=leve aviso=renderer-ignorado"
        );
    }

    #[test]
    fn main_prepares_first() {
        let main = include_str!("main.rs");
        let body = &main[main.find("fn main").expect("main.rs has a main")..];
        let first = body
            .lines()
            .skip(1)
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("//"));
        assert_eq!(first, Some("sentinel_widget::env::prepare();"));
    }

    #[test]
    fn backend_moves_to_prepare() {
        assert_eq!(
            planned(Padrao, None, &[("GDK_BACKEND", "wayland")], Some((4, 14))),
            vars(&[("GDK_BACKEND", "x11")])
        );
        assert!(!include_str!("ui.rs").contains("set_var"));
        assert!(!include_str!("capture.rs").contains("GDK_BACKEND"));
    }

    #[test]
    fn default_is_light() {
        assert_eq!(
            planned(WidgetRenderer::default(), None, &[], Some((4, 14))),
            vars(LIGHT_414)
        );
    }

    #[test]
    fn gl_off_by_gtk_version() {
        let new = vars(&[
            ("GDK_BACKEND", "x11"),
            ("GSK_RENDERER", "cairo"),
            ("GDK_DISABLE", "gl"),
        ]);
        assert_eq!(planned(Leve, None, &[], Some((4, 16))), new);
        assert_eq!(planned(Leve, None, &[], Some((5, 0))), new);
        assert_eq!(planned(Leve, None, &[], Some((4, 15))), vars(LIGHT_414));
    }

    #[test]
    fn unknown_gtk_sets_both() {
        assert_eq!(
            planned(Leve, None, &[], None),
            vars(&[
                ("GDK_BACKEND", "x11"),
                ("GSK_RENDERER", "cairo"),
                ("GDK_DISABLE", "gl"),
                ("GDK_DEBUG", "gl-disable"),
            ])
        );
    }

    #[test]
    fn existing_vars_are_kept_or_extended() {
        // `GSK_RENDERER` stays as the user set it: it is not in the plan.
        assert_eq!(
            planned(
                Leve,
                None,
                &[("GSK_RENDERER", "ngl"), ("GDK_DEBUG", "interactive")],
                Some((4, 14))
            ),
            vars(&[
                ("GDK_BACKEND", "x11"),
                ("GDK_DEBUG", "interactive,gl-disable")
            ])
        );
        assert_eq!(
            planned(Leve, None, &[("GDK_DISABLE", "vulkan")], Some((4, 16))),
            vars(&[
                ("GDK_BACKEND", "x11"),
                ("GSK_RENDERER", "cairo"),
                ("GDK_DISABLE", "vulkan,gl"),
            ])
        );
        // An item already there is not repeated.
        let kept = vars(&[("GDK_BACKEND", "x11"), ("GSK_RENDERER", "cairo")]);
        assert_eq!(
            planned(
                Leve,
                None,
                &[("GDK_DEBUG", "gl-disable,interactive")],
                Some((4, 14))
            ),
            kept
        );
        assert_eq!(
            planned(Leve, None, &[("GDK_DISABLE", "gl")], Some((4, 16))),
            kept
        );
        // `gl-prefer-gl` is another item, not `gl`.
        assert_eq!(
            planned(
                Leve,
                None,
                &[("GDK_DISABLE", "gl-prefer-gl")],
                Some((4, 16))
            )[2],
            ("GDK_DISABLE".to_string(), "gl-prefer-gl,gl".to_string())
        );
        // An empty list is just the item.
        assert_eq!(
            planned(Leve, None, &[("GDK_DEBUG", "")], Some((4, 14))),
            vars(LIGHT_414)
        );
    }

    #[test]
    fn padrao_sets_nothing() {
        let only_backend = vars(&[("GDK_BACKEND", "x11")]);
        for version in [Some((4, 14)), Some((4, 16)), None] {
            assert_eq!(planned(Padrao, None, &[], version), only_backend);
        }
        assert_eq!(
            planned(Padrao, None, &[("GDK_DEBUG", "interactive")], Some((4, 14))),
            only_backend
        );
    }

    #[test]
    fn override_beats_config() {
        assert_eq!(
            planned(Leve, Some("padrao"), &[], Some((4, 14))),
            vars(&[("GDK_BACKEND", "x11")])
        );
        assert_eq!(
            planned(Padrao, Some("leve"), &[], Some((4, 14))),
            vars(LIGHT_414)
        );
        assert_eq!(mode(Leve, Some("padrao")), Padrao);
        assert_eq!(mode(Padrao, Some("leve")), Leve);
        // Any other value leaves the config in charge.
        for other in [Some(""), Some("turbo"), None] {
            assert_eq!(mode(Padrao, other), Padrao);
            assert_eq!(mode(Leve, other), Leve);
        }
    }
}
