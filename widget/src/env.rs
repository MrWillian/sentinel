//! Renderer environment of the widget (AD-032). The rules are pure.

use gtk4::prelude::*;
use sentinel::config::{Paths, WidgetRenderer};
use std::cell::Cell;

/// Applies the plan to this process. It must be the first call of `main`:
/// `set_var` is not safe once another thread exists, and GTK reads these on init.
/// Returns the mode applied, which is the one the log reports.
pub fn prepare() -> WidgetRenderer {
    let current_env =
        |name: &str| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned());
    // The version calls are valid before `gtk_init`.
    let gtk_version =
        Some((gtk4::major_version(), gtk4::minor_version())).filter(|version| version.0 > 0);
    let config = WidgetRenderer::load(&Paths::from_env());
    let override_var = current_env("SENTINEL_WIDGET_RENDERER");
    let applied = mode(
        config,
        override_var.as_deref(),
        current_env("GSK_RENDERER").as_deref(),
    );
    for (name, value) in plan(config, override_var.as_deref(), &current_env, gtk_version) {
        std::env::set_var(name, value);
    }
    applied
}

/// The config says how to draw; `SENTINEL_WIDGET_RENDERER` wins when it is `leve` or `padrao`.
/// A `GSK_RENDERER` other than `cairo` is the user's own choice of renderer, and wins over
/// both: turning the GL off would undo it, so the mode is `padrao`.
pub fn mode(
    config: WidgetRenderer,
    override_var: Option<&str>,
    gsk_renderer: Option<&str>,
) -> WidgetRenderer {
    if gsk_renderer.is_some_and(|name| name != "cairo") {
        return WidgetRenderer::Padrao;
    }
    override_var
        .and_then(WidgetRenderer::parse)
        .unwrap_or(config)
}

/// The stderr line that says which renderer GTK picked (LEVE-08, LEVE-09).
pub fn renderer_line(renderer: &str, mode: WidgetRenderer) -> String {
    let mut line = format!("sentinel-widget: renderer={renderer} modo={}", mode.name());
    if mode == WidgetRenderer::Leve && renderer != "GskCairoRenderer" {
        line.push_str(" aviso=renderer-ignorado");
    }
    line
}

/// Writes `renderer_line` when the window is first mapped, so a GTK that ignores the
/// renderer variables shows up in the log and not only in the memory use.
pub fn log_renderer_on_map(window: &libadwaita::ApplicationWindow, mode: WidgetRenderer) {
    let logged = Cell::new(false);
    window.connect_map(move |window| {
        if logged.replace(true) {
            return;
        }
        let renderer = window.renderer().map(|renderer| renderer.type_().name());
        eprintln!("{}", renderer_line(renderer.unwrap_or("nenhum"), mode));
    });
}

/// Variables to set before GTK starts. `gtk_version` is `(major, minor)` of the running GTK.
pub fn plan(
    config: WidgetRenderer,
    override_var: Option<&str>,
    current_env: &dyn Fn(&str) -> Option<String>,
    gtk_version: Option<(u32, u32)>,
) -> Vec<(String, String)> {
    let mut vars = vec![("GDK_BACKEND".to_string(), "x11".to_string())];
    let gsk_renderer = current_env("GSK_RENDERER");
    if mode(config, override_var, gsk_renderer.as_deref()) == WidgetRenderer::Padrao {
        return vars;
    }
    if gsk_renderer.is_none() {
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
        assert_eq!(first, Some("let mode = sentinel_widget::env::prepare();"));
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
        // Another renderer chosen by the user: the GL stays as it is and the mode is `padrao`.
        for version in [Some((4, 14)), Some((4, 16)), None] {
            assert_eq!(
                planned(
                    Leve,
                    Some("leve"),
                    &[("GSK_RENDERER", "ngl"), ("GDK_DEBUG", "interactive")],
                    version
                ),
                vars(&[("GDK_BACKEND", "x11")])
            );
        }
        assert_eq!(mode(Leve, Some("leve"), Some("ngl")), Padrao);
        // `cairo` already set is still the light mode: it is kept and the GL goes off.
        assert_eq!(
            planned(Leve, None, &[("GSK_RENDERER", "cairo")], Some((4, 14))),
            vars(&[("GDK_BACKEND", "x11"), ("GDK_DEBUG", "gl-disable")])
        );
        assert_eq!(mode(Leve, None, Some("cairo")), Leve);
        assert_eq!(mode(Padrao, None, Some("cairo")), Padrao);
        // The user's list items are kept.
        assert_eq!(
            planned(Leve, None, &[("GDK_DEBUG", "interactive")], Some((4, 14))),
            vars(&[
                ("GDK_BACKEND", "x11"),
                ("GSK_RENDERER", "cairo"),
                ("GDK_DEBUG", "interactive,gl-disable"),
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
        assert_eq!(mode(Leve, Some("padrao"), None), Padrao);
        assert_eq!(mode(Padrao, Some("leve"), None), Leve);
        // Any other value leaves the config in charge.
        for other in [Some(""), Some("turbo"), None] {
            assert_eq!(mode(Padrao, other, None), Padrao);
            assert_eq!(mode(Leve, other, None), Leve);
        }
    }
}
