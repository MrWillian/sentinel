//! Fixed screens for `--capture`. The fixtures are pure; `run` needs a display.

use crate::agents::Symbol;
use crate::env;
use crate::model::{
    ActionButton, ButtonAction, ButtonStyle, CardLayout, CodeLine, GroupView, HeaderView, Model,
    PillView, RequestView, SessionView, Tone, ViewModel, APPROVE, DENY, DISMISS, DISMISS_ICON,
    OPEN_SESSION, SHORT_ALWAYS, SHORT_APPROVE, SHORT_DENY, SHORT_OPEN,
};
use crate::view::{self, Handlers};
use gtk4::prelude::*;
use libadwaita::prelude::*;
use sentinel::config::WidgetRenderer;
use sentinel::protocol::{PendingInfo, SessionInfo, SessionsResponse, StreamEvent};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fixture {
    Window {
        model: ViewModel,
        theme: Theme,
        logical: Size,
        canvas: Size,
        pill: bool,
    },
    Pills {
        top: ViewModel,
        bottom: ViewModel,
        theme: Theme,
        logical: Size,
        canvas: Size,
    },
    Noticed {
        model: ViewModel,
        notices: Vec<String>,
        theme: Theme,
        logical: Size,
        canvas: Size,
    },
}

const EXPANDED: Size = Size {
    width: 340,
    height: 620,
};
const EXPANDED_CANVAS: Size = Size {
    width: 760,
    height: 1240,
};
const PILL_CANVAS: Size = Size {
    width: 520,
    height: 280,
};

/// The v3 captures: the PNG of `captures/` with the same name, in device
/// pixels at scale 2, so the canvas is the PNG size (AD-025).
const V3_EXPANDED_CANVAS: Size = Size {
    width: 776,
    height: 1230,
};
const V3_EXPANDED: Size = Size {
    width: 340,
    height: 595,
};
const V3_PENDING_CANVAS: Size = Size {
    width: 477,
    height: 132,
};
const V3_CALM_CANVAS: Size = Size {
    width: 308,
    height: 132,
};
/// The multi-agent state is taller: four cards, one observe-only request and one Cursor `Terminou`.
const MULTIAGENTE_LOGICAL: Size = Size {
    width: 340,
    height: 480,
};
const MULTIAGENTE_CANVAS: Size = Size {
    width: 776,
    height: 1000,
};

const ORIGEM_LOGICAL: Size = Size {
    width: 340,
    height: 720,
};
const ORIGEM_CANVAS: Size = Size {
    width: 776,
    height: 1480,
};
/// `2026-12-24T12:00:00Z`, the instant the `origem-*` scenes are seen from.
const ORIGEM_NOW: u64 = 1798113600;

/// The session origin scenes (AD-068), built through the model from what the
/// daemon would list.
fn origem_fixture(name: &str) -> Option<Fixture> {
    let (sessions, theme) = match name {
        "origem-expandido-escuro" => (origem_three_agents(), Theme::Dark),
        "origem-expandido-claro" => (origem_three_agents(), Theme::Light),
        "origem-um-agente" => (origem_one_agent(), Theme::Dark),
        "origem-nome-longo" => (origem_long_names(), Theme::Dark),
        _ => return None,
    };
    let mut model = Model::new();
    model.apply(StreamEvent::Snapshot(SessionsResponse { sessions }));
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(ORIGEM_NOW);
    Some(Fixture::Window {
        model: model.view(now),
        theme,
        logical: ORIGEM_LOGICAL,
        canvas: ORIGEM_CANVAS,
        pill: false,
    })
}

/// A session that entered `state` `minutes` before the scene.
fn origem_session(
    name: &str,
    agent: &str,
    state: &str,
    minutes: u64,
    workspace: Option<&str>,
) -> SessionInfo {
    let at = 12 * 60 - minutes;
    SessionInfo {
        id: format!("{agent}-{name}"),
        name: name.to_string(),
        cwd: format!("/home/user/{name}"),
        state: state.to_string(),
        state_since: format!("2026-12-24T{:02}:{:02}:00Z", at / 60, at % 60),
        agent: agent.to_string(),
        workspace: workspace.map(str::to_string),
        ..SessionInfo::default()
    }
}

fn origem_request(mut session: SessionInfo) -> SessionInfo {
    session.pending = vec![PendingInfo {
        id: "r-1".to_string(),
        tool: "Bash".to_string(),
        body: "Bash: npm run test -- --coverage".to_string(),
        created_at: "2026-12-24T11:59:20Z".to_string(),
        ..PendingInfo::default()
    }];
    session
}

fn origem_three_agents() -> Vec<SessionInfo> {
    let mut waiting = origem_session("api-server", "opencode", "esperando", 2, None);
    waiting.snippet = Some("Uso Postgres ou SQLite para o cache?".to_string());
    let mut running = origem_session("danio", "cursor", "rodando", 5, Some("danio"));
    running.observe_only = true;
    vec![
        origem_request(origem_session(
            "dev-mobile",
            "claude",
            "pede_permissao",
            1,
            Some("app-mobile"),
        )),
        waiting,
        running,
        origem_session("docs-site", "claude", "terminou", 1, Some("guia")),
    ]
}

fn origem_one_agent() -> Vec<SessionInfo> {
    let mut first = origem_session("sentinel", "claude", "rodando", 12, Some("danio"));
    first.name = "sentinel (a1)".to_string();
    let mut second = origem_session("sentinel", "claude", "rodando", 65, Some("tern"));
    second.id = "claude-sentinel-2".to_string();
    second.name = "sentinel (b2)".to_string();
    vec![
        first,
        second,
        origem_session("site", "claude", "terminou", 0, None),
    ]
}

fn origem_long_names() -> Vec<SessionInfo> {
    let long = "refatoracao-do-modulo-de-pagamentos-recorrentes";
    let workspace = Some("Migração do banco de dados de produção para o novo cluster");
    vec![
        origem_request(origem_session(
            long,
            "claude",
            "pede_permissao",
            1,
            workspace,
        )),
        origem_session(long, "cursor", "rodando", 125, workspace),
        origem_session(long, "agente-ainda-desconhecido", "rodando", 7, None),
        origem_session(long, "opencode", "terminou", 1, workspace),
    ]
}

fn v3_fixture(name: &str) -> Option<Fixture> {
    let (kind, theme) = match name {
        "v3-expandido-claro" => ("expandido", Theme::Light),
        "v3-expandido-escuro" => ("expandido", Theme::Dark),
        "v3-pilula-pendente-claro" => ("pendente", Theme::Light),
        "v3-pilula-pendente-escuro" => ("pendente", Theme::Dark),
        "v3-pilula-tranquila-claro" => ("tranquila", Theme::Light),
        "v3-pilula-tranquila-escuro" => ("tranquila", Theme::Dark),
        _ => return None,
    };
    let (model, logical, canvas, pill) = match kind {
        "expandido" => (v3_expanded(), V3_EXPANDED, V3_EXPANDED_CANVAS, false),
        "pendente" => (
            v3_pill(pending_pill_parts()),
            half(V3_PENDING_CANVAS),
            V3_PENDING_CANVAS,
            true,
        ),
        _ => (
            v3_pill(calm_pill_parts()),
            half(V3_CALM_CANVAS),
            V3_CALM_CANVAS,
            true,
        ),
    };
    Some(Fixture::Window {
        model,
        theme,
        logical,
        canvas,
        pill,
    })
}

fn half(canvas: Size) -> Size {
    Size {
        width: canvas.width / 2,
        height: canvas.height / 2,
    }
}

fn pending_pill_parts() -> PillView {
    PillView {
        text_parts: vec![
            ("1 pendente".to_string(), true),
            ("1 rodando".to_string(), false),
        ],
        tooltip: None,
        tone: Tone::Warning,
        pulse_ms: None,
        icon_only: false,
    }
}

fn calm_pill_parts() -> PillView {
    PillView {
        text_parts: vec![("1 rodando".to_string(), false)],
        tooltip: None,
        tone: Tone::Neutral,
        pulse_ms: None,
        icon_only: false,
    }
}

fn v3_pill(pill: PillView) -> ViewModel {
    ViewModel {
        header: v3_header(1, 1, 3),
        groups: Vec::new(),
        sessions: Vec::new(),
        empty: None,
        pill,
    }
}

fn v3_header(attention: u32, running: u32, ready: u32) -> HeaderView {
    HeaderView {
        summary: crate::model::SummaryView {
            attention,
            running,
            ready,
        },
        ..header()
    }
}

/// The mockup's list: one request, one running session, three finished.
fn v3_expanded() -> ViewModel {
    let mut asking = session(
        "dev-mobile",
        "Pede permissão · 40 s",
        Tone::Warning,
        vec![v3_request()],
        Vec::new(),
    );
    asking.layout = CardLayout::Output;
    let running = session(
        "danio",
        "Rodando · 5 min",
        Tone::Neutral,
        Vec::new(),
        Vec::new(),
    );
    let finished: Vec<SessionView> = ["tech-lead-mobile", "tech-lead", "english-teacher"]
        .into_iter()
        .map(|name| {
            let mut done = session(
                name,
                "Terminou · agora",
                Tone::Success,
                Vec::new(),
                vec![open_button(), dismiss_button()],
            );
            done.layout = CardLayout::Compact;
            done.subtitle.clear();
            done
        })
        .collect();
    let mut sessions = vec![asking.clone(), running.clone()];
    sessions.extend(finished.iter().cloned());
    ViewModel {
        header: v3_header(1, 1, 3),
        groups: vec![
            GroupView {
                title: "PEDE PERMISSÃO",
                tone: Tone::Warning,
                sessions: vec![asking],
            },
            GroupView {
                title: "RODANDO",
                tone: Tone::Neutral,
                sessions: vec![running],
            },
            GroupView {
                title: "TERMINOU",
                tone: Tone::Success,
                sessions: finished,
            },
        ],
        sessions,
        empty: None,
        pill: pending_pill_parts(),
    }
}

fn v3_request() -> RequestView {
    let mut request = request_card();
    request.id = "dev-mobile-bash".to_string();
    request.body = "Bash: git push origin feat/onboarding".to_string();
    request.lines = vec![CodeLine {
        tool: Some("Bash".to_string()),
        text: "git push origin feat/onboarding".to_string(),
        warning: false,
    }];
    request.request_time = "40 s".to_string();
    request.buttons[2].tooltip = "Sempre permitir: git push origin feat/onboarding".to_string();
    request
}

pub fn fixture(name: &str) -> Option<Fixture> {
    if let Some(scene) = v3_fixture(name).or_else(|| origem_fixture(name)) {
        return Some(scene);
    }
    match name {
        "expandido-claro" => Some(Fixture::Window {
            model: expanded(false),
            theme: Theme::Light,
            logical: EXPANDED,
            canvas: EXPANDED_CANVAS,
            pill: false,
        }),
        "expandido-escuro" => Some(Fixture::Window {
            model: expanded(true),
            theme: Theme::Dark,
            logical: EXPANDED,
            canvas: EXPANDED_CANVAS,
            pill: false,
        }),
        "recolhido-pendente" => Some(Fixture::Window {
            model: pending_pill(),
            theme: Theme::Dark,
            logical: Size {
                width: 260,
                height: 80,
            },
            canvas: PILL_CANVAS,
            pill: true,
        }),
        "recolhido-rodando" => Some(Fixture::Window {
            model: running_pill(),
            theme: Theme::Dark,
            logical: Size {
                width: 260,
                height: 80,
            },
            canvas: PILL_CANVAS,
            pill: true,
        }),
        "recolhido-pilula" => Some(Fixture::Pills {
            top: pending_pill(),
            bottom: running_pill(),
            theme: Theme::Dark,
            logical: Size {
                width: 260,
                height: 140,
            },
            canvas: PILL_CANVAS,
        }),
        "cartao" => Some(Fixture::Window {
            model: card_fixture(),
            theme: Theme::Dark,
            logical: EXPANDED,
            canvas: EXPANDED_CANVAS,
            pill: false,
        }),
        "multiagente" => {
            let (model, notices) = multiagente_fixture();
            Some(Fixture::Noticed {
                model,
                notices,
                theme: Theme::Dark,
                logical: MULTIAGENTE_LOGICAL,
                canvas: MULTIAGENTE_CANVAS,
            })
        }
        _ => None,
    }
}

/// The session card as the proposal draws it (AJU-01): `×` beside the name,
/// `Abrir` on its own line below, the output over two lines. Texts are the
/// mockup's own.
fn card_fixture() -> ViewModel {
    let waiting = card_session(
        "infra",
        "Esperando você · 2 min",
        "Uso Postgres ou SQLite para o cache?",
        Tone::Accent,
        vec![open_button()],
    );
    let finished = card_session(
        "docs-site",
        "Terminou · agora",
        "Atualizei o guia de instalação e revisei os links quebrados.",
        Tone::Success,
        vec![open_button(), dismiss_button()],
    );
    ViewModel {
        header: header(),
        groups: vec![
            GroupView {
                title: "ESPERANDO VOCÊ",
                tone: Tone::Accent,
                sessions: vec![waiting.clone()],
            },
            GroupView {
                title: "TERMINOU",
                tone: Tone::Success,
                sessions: vec![finished.clone()],
            },
        ],
        sessions: vec![waiting, finished],
        empty: None,
        pill: pending_parts(),
    }
}

/// Real daemon state built from the hook fixture: Claude running,
/// opencode finished with its snippet and Cursor finished observe-only. The
/// model derives the labels, counters and the integration notice from it.
fn multiagente_fixture() -> (ViewModel, Vec<String>) {
    use sentinel::agent::Agent;
    use sentinel::daemon::integrations::Integrations;
    use sentinel::daemon::state::State;
    use sentinel::hook::translate;
    use sentinel::protocol::{HookInput, StreamEvent};
    use std::time::Duration as StdDuration;

    const STOP: &str = include_str!("../../tests/fixtures/stop.json");
    let input: HookInput = serde_json::from_str(STOP).expect("stop fixture");
    let now = std::time::Instant::now();
    let mut state = State::new(StdDuration::from_secs(3600));

    // Claude running, from the fixture prompt shape.
    let mut claude = translate::event_body(&input, None, None);
    claude.session_id = "claude-1".to_string();
    claude.cwd = "/home/user/api-claude".to_string();
    claude.hook_event = "UserPromptSubmit".to_string();
    state.touch_session_with_agent(
        Agent::Claude,
        &claude.session_id,
        &claude.cwd,
        &claude.hook_event,
        None,
        None,
        now,
        None,
    );

    // opencode finished with the Stop fixture text as its snippet.
    let mut opencode = translate::event_body(&input, None, None);
    opencode.session_id = "opencode-1".to_string();
    opencode.cwd = "/home/user/site-opencode".to_string();
    opencode.agent = Some("opencode".to_string());
    let opencode_key = State::session_key(Agent::Opencode, &opencode.session_id);
    state.touch_session_with_agent(
        Agent::Opencode,
        &opencode.session_id,
        &opencode.cwd,
        &opencode.hook_event,
        None,
        None,
        now,
        None,
    );
    state.set_snippet(&opencode_key, sentinel::render::snippet(&opencode, None));

    // Cursor finished observe-only, exactly what the daemon records for a Stop.
    let mut cursor = translate::event_body(&input, None, None);
    cursor.session_id = "cursor-1".to_string();
    cursor.cwd = "/home/user/cli-cursor".to_string();
    cursor.agent = Some("cursor".to_string());
    state.touch_session_with_agent(
        Agent::Cursor,
        &cursor.session_id,
        &cursor.cwd,
        &cursor.hook_event,
        None,
        None,
        now,
        None,
    );

    let mut model = Model::new();
    model.apply(StreamEvent::Snapshot(state.snapshot()));
    let mut integrations = Integrations::default();
    integrations.note_unrecognized(Some(Agent::Opencode), std::time::SystemTime::now());
    model.set_integrations(integrations.list());
    let view = model.view(std::time::SystemTime::now());
    let notices = model.integration_notice();
    (view, notices)
}

fn card_session(
    name: &str,
    subtitle: &str,
    excerpt: &str,
    tone: Tone,
    actions: Vec<ActionButton>,
) -> SessionView {
    SessionView {
        excerpt: Some(excerpt.to_string()),
        ..session(name, subtitle, tone, Vec::new(), actions)
    }
}

pub fn run(name: &str, path: &str, renderer: WidgetRenderer) -> ExitCode {
    let Some(scene) = fixture(name) else {
        eprintln!("captura desconhecida: {name}");
        return ExitCode::from(1);
    };
    if path.is_empty() {
        eprintln!("falta o caminho do png");
        return ExitCode::from(1);
    }
    std::env::set_var("GDK_SCALE", "2");
    let failed = Rc::new(std::cell::Cell::new(false));
    let app = libadwaita::Application::builder()
        .application_id("com.sentinel.Widget.Capture")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let failed_activate = Rc::clone(&failed);
    let path = path.to_string();
    app.connect_activate(move |app| {
        present(app, &scene, &path, &failed_activate, renderer);
    });
    app.run_with_args::<&str>(&[]);
    if failed.get() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn present(
    app: &libadwaita::Application,
    scene: &Fixture,
    path: &str,
    failed: &Rc<std::cell::Cell<bool>>,
    renderer: WidgetRenderer,
) {
    let css = Rc::new(gtk4::CssProvider::new());
    css.load_from_data(include_str!("style.css"));
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            css.as_ref(),
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let theme = match scene {
        Fixture::Window { theme, .. }
        | Fixture::Pills { theme, .. }
        | Fixture::Noticed { theme, .. } => *theme,
    };
    // The palette goes in a second provider above the stylesheet, as in `ui::run`.
    let palette_css = gtk4::CssProvider::new();
    palette_css.load_from_data(&crate::palette::define_colors(match theme {
        Theme::Light => crate::palette::Theme::Light,
        Theme::Dark => crate::palette::Theme::Dark,
    }));
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &palette_css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    libadwaita::StyleManager::default().set_color_scheme(match theme {
        Theme::Light => libadwaita::ColorScheme::ForceLight,
        Theme::Dark => libadwaita::ColorScheme::ForceDark,
    });
    let (logical, canvas, child) = match scene {
        Fixture::Window {
            model,
            logical,
            canvas,
            pill,
            ..
        } => {
            let child = if *pill {
                loose_pill(&view::build_pill(model, &idle_handlers()))
            } else {
                let scroll = gtk4::ScrolledWindow::builder()
                    .child(&view::build(model, &idle_handlers(), None))
                    .vexpand(true)
                    .hexpand(true)
                    .hscrollbar_policy(gtk4::PolicyType::Never)
                    .build();
                scroll.add_css_class("sentinel-scroll");
                scroll.upcast()
            };
            (*logical, *canvas, child)
        }
        Fixture::Pills {
            top,
            bottom,
            logical,
            canvas,
            ..
        } => {
            let column = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
            column.set_halign(gtk4::Align::Center);
            column.set_valign(gtk4::Align::Center);
            column.append(&loose_pill(&view::build_pill(top, &idle_handlers())));
            column.append(&loose_pill(&view::build_pill(bottom, &idle_handlers())));
            (*logical, *canvas, column.upcast())
        }
        Fixture::Noticed {
            model,
            notices,
            logical,
            canvas,
            ..
        } => {
            let scroll = gtk4::ScrolledWindow::builder()
                .child(&view::build_with_notices(
                    model,
                    &idle_handlers(),
                    None,
                    notices,
                ))
                .vexpand(true)
                .hexpand(true)
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .build();
            scroll.add_css_class("sentinel-scroll");
            (*logical, *canvas, scroll.upcast())
        }
    };
    let window = libadwaita::ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .title("Sentinel")
        .build();
    view::apply_window_icon(&window);
    env::log_renderer_on_map(&window, renderer);
    if matches!(
        scene,
        Fixture::Pills { .. } | Fixture::Window { pill: true, .. }
    ) {
        window.add_css_class("capture-stage");
    }
    window.set_resizable(false);
    // The window adds a 5 px inset on each side that the child does not get; the
    // v3 expanded capture is the child alone, so the window grows by that much (`geometry::WINDOW_INSET`).
    let inset = if canvas == V3_EXPANDED_CANVAS {
        crate::geometry::WINDOW_INSET
    } else {
        0
    };
    window.set_default_size(logical.width + inset, logical.height + inset);
    window.set_size_request(logical.width + inset, logical.height + inset);
    let pills = matches!(
        scene,
        Fixture::Pills { .. } | Fixture::Window { pill: true, .. }
    );
    // The v3 expanded capture is the content alone, at 1:1: the window's own
    // frame and shadow would add 22 px to each side and push the fit below 1.
    let subject = if pills || canvas == V3_EXPANDED_CANVAS {
        child.clone()
    } else {
        window.clone().upcast()
    };
    window.set_content(Some(&child));
    let failed = Rc::clone(failed);
    let path = path.to_string();
    let app = app.clone();
    let css = Rc::clone(&css);
    let started = std::time::Instant::now();
    window.connect_map(move |_window| {
        let subject = subject.clone();
        let failed = Rc::clone(&failed);
        let app = app.clone();
        let path = path.clone();
        let css = Rc::clone(&css);
        gtk4::glib::timeout_add_local(Duration::from_millis(50), move || {
            let _css = &css;
            let width = subject.width();
            let height = subject.height();
            if width > 0 && height > 0 {
                match save_canvas(&subject, canvas, &path) {
                    Ok(()) => {
                        app.quit();
                        return gtk4::glib::ControlFlow::Break;
                    }
                    Err(_) if started.elapsed() < Duration::from_secs(2) => {}
                    Err(err) => {
                        eprintln!("{err}");
                        failed.set(true);
                        app.quit();
                        return gtk4::glib::ControlFlow::Break;
                    }
                }
            }
            if started.elapsed() >= Duration::from_secs(2) {
                eprintln!("a janela não alocou em 2 s");
                failed.set(true);
                app.quit();
                return gtk4::glib::ControlFlow::Break;
            }
            gtk4::glib::ControlFlow::Continue
        });
    });
    window.present();
}

fn save_canvas(widget: &gtk4::Widget, canvas: Size, path: &str) -> Result<(), String> {
    let width = widget.width();
    let height = widget.height();
    let scale = widget.scale_factor().max(1);
    let paintable = gtk4::WidgetPaintable::new(Some(widget));
    let snapshot = gtk4::Snapshot::new();
    paintable.snapshot(
        &snapshot,
        f64::from(width * scale),
        f64::from(height * scale),
    );
    let node = snapshot
        .to_node()
        .ok_or_else(|| format!("snapshot sem nó ({width}x{height} @{scale})"))?;
    let renderer = widget
        .native()
        .and_then(|native| native.renderer())
        .ok_or("sem renderer")?;
    let texture = renderer.render_texture(&node, None);
    // The window is drawn at its natural height; one taller than the canvas is
    // scaled down to fit inside the 20 px white margin, so nothing is cut.
    let (tw, th) = (texture.width() as f32, texture.height() as f32);
    let fit = ((canvas.width - 40) as f32 / tw)
        .min((canvas.height - 40) as f32 / th)
        .min(1.0);
    let (dw, dh) = (tw * fit, th * fit);
    let composed = gtk4::Snapshot::new();
    let white = gtk4::gdk::RGBA::new(1.0, 1.0, 1.0, 1.0);
    composed.append_color(
        &white,
        &gtk4::graphene::Rect::new(0.0, 0.0, canvas.width as f32, canvas.height as f32),
    );
    let x = (canvas.width as f32 - dw) / 2.0;
    let y = (canvas.height as f32 - dh) / 2.0;
    composed.translate(&gtk4::graphene::Point::new(x, y));
    composed.scale(fit, fit);
    composed.append_texture(&texture, &gtk4::graphene::Rect::new(0.0, 0.0, tw, th));
    let node = composed.to_node().ok_or("canvas sem nó")?;
    let viewport = gtk4::graphene::Rect::new(0.0, 0.0, canvas.width as f32, canvas.height as f32);
    let canvas_texture = renderer.render_texture(&node, Some(&viewport));
    canvas_texture
        .save_to_png(path)
        .map_err(|err| format!("não gravei {path}: {err}"))
}

fn loose_pill(pill: &gtk4::Widget) -> gtk4::Widget {
    pill.set_halign(gtk4::Align::Start);
    pill.set_valign(gtk4::Align::Center);
    pill.set_hexpand(false);
    pill.set_vexpand(false);
    pill.clone()
}

fn idle_handlers() -> Handlers {
    Handlers {
        request: Rc::new(|_, _| {}),
        session: Rc::new(|_, _| {}),
        pin: Rc::new(|| {}),
        collapse: Rc::new(|| {}),
        expand: Rc::new(|| {}),
        close: Rc::new(|| {}),
        select: Rc::new(|_| {}),
    }
}

fn expanded(dark: bool) -> ViewModel {
    let asking = session(
        "api-server",
        "Pede permissão · 8 s",
        Tone::Warning,
        vec![request_card()],
        Vec::new(),
    );
    let running = session(
        "frontend",
        "Rodando · 12 min",
        Tone::Neutral,
        Vec::new(),
        Vec::new(),
    );
    let mut groups = vec![
        GroupView {
            title: "PEDE PERMISSÃO",
            tone: Tone::Warning,
            sessions: vec![asking.clone()],
        },
        GroupView {
            title: "RODANDO",
            tone: Tone::Neutral,
            sessions: vec![running.clone()],
        },
    ];
    let mut sessions = vec![asking, running];
    if dark {
        let waiting = session(
            "infra",
            "\"Uso Postgres ou SQLite para o cache?\"",
            Tone::Accent,
            Vec::new(),
            vec![open_button()],
        );
        let finished = session(
            "docs-site",
            "\"Atualizei o guia de instalação e...\"",
            Tone::Success,
            Vec::new(),
            vec![open_button(), dismiss_button()],
        );
        groups.insert(
            1,
            GroupView {
                title: "ESPERANDO VOCÊ",
                tone: Tone::Accent,
                sessions: vec![waiting.clone()],
            },
        );
        groups.push(GroupView {
            title: "TERMINOU",
            tone: Tone::Success,
            sessions: vec![finished.clone()],
        });
        sessions.insert(1, waiting);
        sessions.push(finished);
    }
    ViewModel {
        header: header(),
        groups,
        sessions,
        empty: None,
        pill: pending_parts(),
    }
}

fn pending_pill() -> ViewModel {
    ViewModel {
        header: header(),
        groups: Vec::new(),
        sessions: Vec::new(),
        empty: None,
        pill: pending_parts(),
    }
}

fn running_pill() -> ViewModel {
    ViewModel {
        header: header(),
        groups: Vec::new(),
        sessions: Vec::new(),
        empty: None,
        pill: PillView {
            text_parts: vec![("2 rodando".to_string(), false)],
            tooltip: None,
            tone: Tone::Neutral,
            pulse_ms: None,
            icon_only: false,
        },
    }
}

fn pending_parts() -> PillView {
    PillView {
        text_parts: vec![
            ("1 pendente".to_string(), true),
            ("1 rodando".to_string(), false),
        ],
        tooltip: None,
        tone: Tone::Warning,
        pulse_ms: None,
        icon_only: false,
    }
}

fn header() -> HeaderView {
    HeaderView {
        connected: true,
        // TODO(T10/T13): fill the three counters when the counters view and the
        // recaptured fixtures land; until then the header shows none.
        summary: crate::model::SummaryView::default(),
        down_text: None,
        pinned: true,
        draggable: crate::model::draggable(true),
    }
}

fn session(
    name: &str,
    subtitle: &str,
    tone: Tone,
    requests: Vec<RequestView>,
    actions: Vec<ActionButton>,
) -> SessionView {
    SessionView {
        id: name.to_string(),
        name: name.to_string(),
        label: subtitle.to_string(),
        elapsed: String::new(),
        snippet: None,
        requests,
        subtitle: subtitle.to_string(),
        excerpt: None,
        layout: CardLayout::Output,
        actions,
        running: tone == Tone::Success,
        rank: 0,
        since: SystemTime::UNIX_EPOCH,
        agent: None,
        observe_only: false,
        observe_reason: None,
        symbol: Some(Symbol::Claude),
        place: None,
    }
}

fn request_card() -> RequestView {
    RequestView {
        id: "api-server-bash".to_string(),
        title: "Bash".to_string(),
        body: "Bash: npm run test -- --coverage".to_string(),
        lines: vec![CodeLine {
            tool: Some("Bash".to_string()),
            text: "npm run test -- --coverage".to_string(),
            warning: false,
        }],
        subtitle: String::new(),
        request_time: "40 s".to_string(),
        buttons: vec![
            button(
                SHORT_APPROVE,
                APPROVE,
                ButtonStyle::Suggested,
                ButtonAction::Approve,
            ),
            button(
                SHORT_DENY,
                DENY,
                ButtonStyle::Destructive,
                ButtonAction::Deny,
            ),
            button(
                SHORT_ALWAYS,
                "Sempre permitir: npm run test -- --coverage",
                ButtonStyle::Plain,
                ButtonAction::Always,
            ),
        ],
        notice: None,
        pulse_ms: None,
    }
}

fn open_button() -> ActionButton {
    button(
        SHORT_OPEN,
        OPEN_SESSION,
        ButtonStyle::Plain,
        ButtonAction::Open,
    )
}

fn dismiss_button() -> ActionButton {
    button(
        DISMISS_ICON,
        DISMISS,
        ButtonStyle::Plain,
        ButtonAction::Dismiss,
    )
}

fn button(
    label: &'static str,
    tooltip: &str,
    style: ButtonStyle,
    action: ButtonAction,
) -> ActionButton {
    ActionButton {
        label,
        tooltip: tooltip.to_string(),
        style,
        action,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(model: &ViewModel) -> String {
        let mut out = String::new();
        for (text, _) in &model.pill.text_parts {
            out.push(' ');
            out.push_str(text);
        }
        for group in &model.groups {
            out.push(' ');
            out.push_str(group.title);
            for session in &group.sessions {
                out.push(' ');
                out.push_str(&session.name);
                out.push(' ');
                out.push_str(&session.subtitle);
                if let Some(excerpt) = &session.excerpt {
                    out.push(' ');
                    out.push_str(excerpt);
                }
                for action in &session.actions {
                    out.push(' ');
                    out.push_str(action.label);
                }
                for request in &session.requests {
                    for line in &request.lines {
                        if let Some(tool) = &line.tool {
                            out.push(' ');
                            out.push_str(tool);
                        }
                        out.push(' ');
                        out.push_str(&line.text);
                    }
                }
            }
        }
        out
    }

    #[test]
    fn fixtures_match_the_mockups() {
        let light = fixture("expandido-claro").expect("claro");
        let Fixture::Window {
            model,
            theme,
            canvas,
            logical,
            pill,
        } = light
        else {
            panic!("claro é uma janela");
        };
        assert_eq!(theme, Theme::Light);
        assert_eq!(canvas, EXPANDED_CANVAS);
        assert!(!pill);
        assert_eq!(logical, EXPANDED);
        let light_text = texts(&model);
        assert!(light_text.contains("api-server"), "{light_text}");
        assert!(
            light_text.contains("npm run test -- --coverage"),
            "{light_text}"
        );
        assert!(light_text.contains("12 min"), "{light_text}");
        assert!(light_text.contains("frontend"), "{light_text}");

        let dark = fixture("expandido-escuro").expect("escuro");
        let Fixture::Window {
            model,
            theme,
            canvas,
            pill,
            ..
        } = dark
        else {
            panic!("escuro é uma janela");
        };
        assert!(!pill);
        assert_eq!(theme, Theme::Dark);
        assert_eq!(canvas, EXPANDED_CANVAS);
        let dark_text = texts(&model);
        for needle in [
            "api-server",
            "infra",
            "frontend",
            "docs-site",
            "12 min",
            "Uso Postgres ou SQLite para o cache?",
            "Atualizei o guia de instalação",
            "Abrir",
        ] {
            assert!(dark_text.contains(needle), "{needle} em {dark_text}");
        }

        let card = fixture("cartao").expect("cartao");
        let Fixture::Window {
            model,
            theme,
            canvas,
            pill,
            ..
        } = card
        else {
            panic!("cartao é uma janela");
        };
        assert!(!pill);
        assert_eq!(theme, Theme::Dark);
        assert_eq!(canvas, EXPANDED_CANVAS);
        let card_text = texts(&model);
        for needle in [
            "infra",
            "docs-site",
            "Uso Postgres ou SQLite para o cache?",
            "Atualizei o guia de instalação e revisei os links quebrados.",
            "ESPERANDO VOCÊ",
            "TERMINOU",
            "Abrir",
        ] {
            assert!(card_text.contains(needle), "{needle} em {card_text}");
        }
        // The waiting card has no `×`, and only the finished one does (AD-040).
        let waiting = &model.groups[0].sessions[0];
        let finished = &model.groups[1].sessions[0];
        assert!(
            !waiting
                .actions
                .iter()
                .any(|a| a.action == ButtonAction::Dismiss),
            "Esperando você continua sem ×"
        );
        assert!(finished
            .actions
            .iter()
            .any(|a| a.action == ButtonAction::Dismiss));

        let pending = fixture("recolhido-pendente").expect("pendente");
        let Fixture::Window {
            model,
            theme,
            canvas,
            pill,
            ..
        } = pending
        else {
            panic!("pendente é uma pílula");
        };
        assert!(pill);
        assert_eq!(theme, Theme::Dark);
        assert_eq!(canvas, PILL_CANVAS);
        assert_eq!(model.pill.tone, Tone::Warning);
        assert!(texts(&model).contains("1 pendente"));

        let running = fixture("recolhido-rodando").expect("rodando");
        let Fixture::Window {
            model,
            theme,
            canvas,
            pill,
            ..
        } = running
        else {
            panic!("rodando é uma pílula");
        };
        assert!(pill);
        assert_eq!(theme, Theme::Dark);
        assert_eq!(canvas, PILL_CANVAS);
        assert_eq!(model.pill.tone, Tone::Neutral);
        assert!(texts(&model).contains("2 rodando"));

        let both = fixture("recolhido-pilula").expect("pilula");
        let Fixture::Pills {
            top,
            bottom,
            theme,
            canvas,
            ..
        } = both
        else {
            panic!("a captura da pílula desenha as duas");
        };
        assert_eq!(theme, Theme::Dark);
        assert_eq!(canvas, PILL_CANVAS);
        assert!(texts(&top).contains("1 pendente"));
        assert!(texts(&bottom).contains("2 rodando"));

        assert!(fixture("desconhecida").is_none());
    }

    fn pill_kind(name: &str) -> bool {
        name.contains("pilula")
    }

    #[test]
    fn v3_fixtures_exist_with_the_capture_sizes() {
        let cases = [
            (
                "v3-expandido-escuro",
                Theme::Dark,
                V3_EXPANDED_CANVAS,
                false,
            ),
            (
                "v3-expandido-claro",
                Theme::Light,
                V3_EXPANDED_CANVAS,
                false,
            ),
            (
                "v3-pilula-pendente-escuro",
                Theme::Dark,
                V3_PENDING_CANVAS,
                true,
            ),
            (
                "v3-pilula-pendente-claro",
                Theme::Light,
                V3_PENDING_CANVAS,
                true,
            ),
            (
                "v3-pilula-tranquila-escuro",
                Theme::Dark,
                V3_CALM_CANVAS,
                true,
            ),
            (
                "v3-pilula-tranquila-claro",
                Theme::Light,
                V3_CALM_CANVAS,
                true,
            ),
        ];
        for (name, want_theme, want_canvas, want_pill) in cases {
            let want_logical = match (pill_kind(name), want_canvas) {
                (false, _) => Size {
                    width: 340,
                    height: 595,
                },
                (true, c) if c == V3_PENDING_CANVAS => Size {
                    width: 238,
                    height: 66,
                },
                _ => Size {
                    width: 154,
                    height: 66,
                },
            };
            let Some(Fixture::Window {
                model,
                theme,
                canvas,
                pill,
                logical,
            }) = fixture(name)
            else {
                panic!("{name} é uma janela");
            };
            assert_eq!(theme, want_theme, "{name}");
            assert_eq!(canvas, want_canvas, "{name}");
            assert_eq!(pill, want_pill, "{name}");
            assert_eq!(logical, want_logical, "{name}: tamanho lógico");
            let want_tone = if !name.contains("tranquila") {
                Tone::Warning
            } else {
                Tone::Neutral
            };
            assert_eq!(model.pill.tone, want_tone, "{name}: tom da pílula");
            assert_eq!(model.pill.pulse_ms, None, "{name}: pulso parado");
        }
        assert_eq!(
            V3_EXPANDED_CANVAS,
            Size {
                width: 776,
                height: 1230
            }
        );
        // 1:1 (#78): the 340 x 595 reference at scale 2, with the white margin
        // of 48 px on the sides and 20 px above and below.
        assert_eq!(
            V3_EXPANDED,
            Size {
                width: 340,
                height: 595
            }
        );
        assert_eq!(V3_EXPANDED_CANVAS.width, V3_EXPANDED.width * 2 + 2 * 48);
        assert_eq!(V3_EXPANDED_CANVAS.height, V3_EXPANDED.height * 2 + 2 * 20);
        assert_eq!(
            V3_PENDING_CANVAS,
            Size {
                width: 477,
                height: 132
            }
        );
        assert_eq!(
            V3_CALM_CANVAS,
            Size {
                width: 308,
                height: 132
            }
        );

        let Some(Fixture::Window { model, .. }) = fixture("v3-expandido-escuro") else {
            panic!("expandido");
        };
        let text = texts(&model);
        for needle in [
            "dev-mobile",
            "git push origin feat/onboarding",
            "danio",
            "english-teacher",
        ] {
            assert!(text.contains(needle), "{needle} em {text}");
        }
        assert_eq!(model.header.summary.attention, 1);
        assert_eq!(model.header.summary.ready, 3);
        let Some(Fixture::Window { model, .. }) = fixture("v3-pilula-tranquila-claro") else {
            panic!("tranquila");
        };
        assert_eq!(model.pill.tone, Tone::Neutral);
        assert!(texts(&model).contains("1 rodando"));
    }

    #[test]
    fn origem_fixtures_have_three_agents_and_long_names() {
        let scene = |name: &str| {
            let Some(Fixture::Window { model, theme, .. }) = fixture(name) else {
                panic!("{name} is a window");
            };
            (model, theme)
        };
        for (name, theme) in [
            ("origem-expandido-escuro", Theme::Dark),
            ("origem-expandido-claro", Theme::Light),
        ] {
            let (view, got) = scene(name);
            assert_eq!(got, theme, "{name}");
            let symbols: Vec<_> = view.sessions.iter().filter_map(|s| s.symbol).collect();
            for symbol in [Symbol::Claude, Symbol::Cursor, Symbol::Opencode] {
                assert!(symbols.contains(&symbol), "{name}: {symbols:?}");
            }
            assert!(view.sessions.iter().all(|s| s.agent.is_some()), "{name}");
            assert!(view.sessions.iter().any(|s| !s.requests.is_empty()));
            assert!(view
                .sessions
                .iter()
                .any(|s| s.layout == CardLayout::Compact));
        }

        let (one, _) = scene("origem-um-agente");
        assert!(one.sessions.iter().all(|s| s.agent.is_none()));
        assert!(one
            .sessions
            .iter()
            .all(|s| s.symbol == Some(Symbol::Claude)));
        let places: Vec<_> = one.sessions.iter().map(|s| s.place.as_deref()).collect();
        assert!(places.contains(&Some("workspace danio")), "{places:?}");
        assert!(places.contains(&Some("workspace tern")), "{places:?}");

        let (long, _) = scene("origem-nome-longo");
        assert!(long.sessions.iter().all(|s| s.name.len() > 40));
        assert!(long
            .sessions
            .iter()
            .any(|s| s.place.as_deref().is_some_and(|p| p.len() > 40)));
        assert!(long
            .sessions
            .iter()
            .any(|s| s.symbol == Some(Symbol::Outro)));
        assert!(long.sessions.iter().any(|s| s.elapsed == "2 h 5 min"));
    }
}
