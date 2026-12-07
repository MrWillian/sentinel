//! GTK window (WID-42 to WID-47, WID-49). Tests of the list stay in `model`.

use crate::{api, env, model, persist, sse, view};
use gdk4_x11::X11Surface;
use gtk4::prelude::*;
use libadwaita::prelude::*;
use model::{Action, Key, Model};
use sentinel::config::{Config, Paths};
use sentinel::portcheck;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

pub fn run() {
    let app = libadwaita::Application::builder()
        .application_id("com.sentinel.Widget")
        // One window, one widget: without this a second launch re-runs
        // `activate` in the same process and builds a second window on top of
        // the first, each with its own `pinned` cell writing `_NET_WM_STATE`.
        // The visible window then disagrees with `widget.json`.
        .flags(gtk4::gio::ApplicationFlags::FLAGS_NONE)
        .build();
    app.connect_activate(build);
    app.run();
}

fn build(app: &libadwaita::Application) {
    // A second launch forwards `activate` to this same process. Without this
    // guard, `build` would run again and stack a second window with its own
    // `pinned` cell, so one of them kept `_NET_WM_STATE_ABOVE` while
    // `widget.json` said otherwise. Re-activation just raises the one window.
    if let Some(existing) = app.active_window() {
        existing.present();
        return;
    }
    let paths = Paths::from_env();
    let cfg = Config::load(&paths);
    let placement = persist::load(&paths);
    let model = Rc::new(RefCell::new(Model::new()));
    let down = Rc::new(Cell::new(true));
    let collapsed = Rc::new(Cell::new(placement.collapsed));
    let pinned = Rc::new(Cell::new(placement.pinned));
    let refresh = Rc::new(Cell::new(false));
    libadwaita::StyleManager::default().set_color_scheme(libadwaita::ColorScheme::Default);
    let css = gtk4::CssProvider::new();
    css.load_from_data(include_str!("style.css"));
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let (replies_tx, replies_rx) = mpsc::channel::<(String, api::Outcome)>();
    let replies_rx = Rc::new(RefCell::new(replies_rx));
    let origin = Rc::new(Cell::new((placement.x, placement.y)));

    let window = libadwaita::ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .default_width(340)
        .default_height(if placement.collapsed { 64 } else { 620 })
        .title("Sentinel")
        .build();
    window.set_resizable(false);
    view::apply_window_icon(&window);
    // One line per window, so a GTK that ignores the renderer variables shows up
    // in the log and not only in the memory use (LEVE-08).
    window.connect_map({
        let mode = env::current_mode(&paths);
        let logged = Cell::new(false);
        move |window| {
            if logged.replace(true) {
                return;
            }
            let renderer = window.renderer().map(|renderer| renderer.type_().name());
            eprintln!("{}", env::renderer_line(renderer.unwrap_or("nenhum"), mode));
        }
    });
    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    body.set_vexpand(true);
    // No `GtkWindowHandle` wraps the body: a handle takes the press for its
    // whole width, which swallowed clicks meant for the header buttons. The
    // header itself provides a handle for the empty gap between its widgets.
    window.set_content(Some(&body));

    let redraw = {
        let model = Rc::clone(&model);
        let down = Rc::clone(&down);
        let collapsed = Rc::clone(&collapsed);
        let body = body.clone();
        let window = window.clone();
        let pinned = Rc::clone(&pinned);
        let paths = paths.clone();
        let cfg = cfg.clone();
        let origin = Rc::clone(&origin);
        let refresh = Rc::clone(&refresh);
        let replies_tx = replies_tx.clone();
        Rc::new(move || {
            // The `Ref` from `borrow` lasts the whole statement. Drop it before
            // `paint`, which borrows the model again to mark requests seen.
            let view = model
                .borrow()
                .view_with(SystemTime::now(), !down.get(), pinned.get());
            paint(
                &body,
                &window,
                &view,
                &collapsed,
                &pinned,
                &origin,
                &paths,
                &cfg,
                &model,
                &refresh,
                &replies_tx,
            );
        })
    };
    redraw();

    // A light/dark switch rebuilds the theme colours the code block resolved on
    // `map`; repainting the tree applies them again right away.
    {
        let redraw = Rc::clone(&redraw);
        libadwaita::StyleManager::default().connect_dark_notify(move |_| redraw());
    }

    let keys = gtk4::EventControllerKey::new();
    {
        let model = Rc::clone(&model);
        let paths = paths.clone();
        let cfg = cfg.clone();
        let redraw = Rc::clone(&redraw);
        let replies_tx = replies_tx.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            let mapped = match key.name().as_deref() {
                Some("Return") | Some("KP_Enter") => Some(Key::Enter),
                Some("Escape") => Some(Key::Escape),
                Some("Up") => Some(Key::Up),
                Some("Down") => Some(Key::Down),
                _ => None,
            };
            let Some(mapped) = mapped else {
                return gtk4::glib::Propagation::Proceed;
            };
            let action = model.borrow_mut().key(mapped, SystemTime::now());
            if let Some(action) = action {
                if !act(&paths, &cfg, &replies_tx, action) {
                    return gtk4::glib::Propagation::Stop;
                }
                redraw();
            }
            gtk4::glib::Propagation::Stop
        });
    }
    window.add_controller(keys);

    window.connect_map({
        let window = window.clone();
        let origin = Rc::clone(&origin);
        let pinned = Rc::clone(&pinned);
        move |_| {
            let window = window.clone();
            let saved = origin.get();
            let pinned = Rc::clone(&pinned);
            // Mutter replaces `_NET_WM_STATE` when it focuses the window. A
            // message sent before that is dropped, so the request is repeated.
            for delay in [50, 400, 1200] {
                let window = window.clone();
                let pinned = Rc::clone(&pinned);
                gtk4::glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                    let Some(xid) = x11_xid(&window) else {
                        return;
                    };
                    if delay == 50 {
                        place(xid, saved);
                    }
                    // Always sent, so a `false` flag actively removes the state
                    // instead of leaving a stale "above" from an earlier run.
                    if let Some(above) = above_for(true, pinned.get()) {
                        set_above(xid, above);
                    }
                });
            }
        }
    });
    let focus = gtk4::EventControllerFocus::new();
    focus.connect_enter({
        let window = window.clone();
        let pinned = Rc::clone(&pinned);
        move |_| {
            let window = window.clone();
            let pinned = Rc::clone(&pinned);
            gtk4::glib::timeout_add_local_once(Duration::from_millis(50), move || {
                let Some(xid) = x11_xid(&window) else {
                    return;
                };
                if let Some(above) = above_for(true, pinned.get()) {
                    set_above(xid, above);
                }
            });
        }
    });
    window.add_controller(focus);
    // Mutter rewrites `_NET_WM_STATE` whenever the window changes focus, not
    // only on mouse enter: re-state the pin each time this window becomes
    // active, on or off, so a rewrite cannot leave the two out of step.
    window.connect_is_active_notify({
        let pinned = Rc::clone(&pinned);
        move |window| {
            if !window.is_active() {
                return;
            }
            for delay in [0, 60, 300] {
                let window = window.clone();
                let pinned = Rc::clone(&pinned);
                gtk4::glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                    let Some(xid) = x11_xid(&window) else {
                        return;
                    };
                    if let Some(above) = above_for(true, pinned.get()) {
                        set_above(xid, above);
                    }
                });
            }
        }
    });
    window.connect_close_request({
        let window = window.clone();
        let paths = paths.clone();
        let collapsed = Rc::clone(&collapsed);
        let pinned = Rc::clone(&pinned);
        let origin = Rc::clone(&origin);
        move |_| {
            let (x, y) = current_origin(&window).unwrap_or(origin.get());
            // One path for both the header's `×` and any other close: save x/y,
            // `collapsed` and `pinned`, then let the default handler destroy the
            // window. With a single-instance app, the last window gone ends the
            // process; the daemon is separate and keeps running.
            close_widget(
                &paths,
                (x, y),
                collapsed.get(),
                pinned.get(),
                Box::new(|| {}),
            );
            gtk4::glib::Propagation::Proceed
        }
    });

    let (tx, rx) = mpsc::channel();
    let _connection = sse::connect(paths.clone(), cfg.clone(), tx, |port| {
        portcheck::check(port).unwrap_or(sentinel::portcheck::Ownership::Absent)
    });
    // The connection must live as long as the window.
    let connection = Rc::new(_connection);
    let rx = Rc::new(RefCell::new(rx));
    gtk4::glib::timeout_add_local(Duration::from_millis(50), {
        let _css = css;
        let model = Rc::clone(&model);
        let down = Rc::clone(&down);
        let redraw = Rc::clone(&redraw);
        let connection = Rc::clone(&connection);
        let refresh = Rc::clone(&refresh);
        let replies_rx = Rc::clone(&replies_rx);
        move || {
            let _keep = &connection;
            let mut changed = refresh.replace(false);
            // `down` starts true and only the stream changes it, so a paint is
            // owed whenever it flips: the dot and `Daemon parado` follow it.
            let was_down = down.get();
            while let Ok((id, outcome)) = replies_rx.borrow().try_recv() {
                changed = true;
                match outcome {
                    api::Outcome::Down => down.set(true),
                    api::Outcome::Ok => down.set(false),
                    api::Outcome::AlreadyResolved => {
                        down.set(false);
                        model.borrow_mut().mark_resolved(&id, SystemTime::now());
                        let refresh = Rc::clone(&refresh);
                        gtk4::glib::timeout_add_local_once(Duration::from_secs(2), move || {
                            refresh.set(true);
                        });
                    }
                    api::Outcome::Failed => {}
                }
            }
            while let Ok(update) = rx.borrow().try_recv() {
                changed = true;
                match update {
                    sse::Update::Down => down.set(true),
                    sse::Update::Event(event) => {
                        down.set(false);
                        model.borrow_mut().apply(event);
                    }
                }
            }
            if changed || down.get() != was_down {
                redraw();
            }
            gtk4::glib::ControlFlow::Continue
        }
    });
    gtk4::glib::timeout_add_local(Duration::from_secs(30), {
        let redraw = Rc::clone(&redraw);
        move || {
            redraw();
            gtk4::glib::ControlFlow::Continue
        }
    });

    window.present();
}

/// Returns true when the view should be drawn again immediately.
fn act(
    paths: &Paths,
    cfg: &Config,
    replies: &mpsc::Sender<(String, api::Outcome)>,
    action: Action,
) -> bool {
    match action {
        Action::Select(_) => true,
        Action::Approve(id) => {
            send_decision(paths, cfg, replies, id, "approve");
            false
        }
        Action::Deny(id) => {
            send_decision(paths, cfg, replies, id, "deny");
            false
        }
    }
}

fn send_decision(
    paths: &Paths,
    cfg: &Config,
    replies: &mpsc::Sender<(String, api::Outcome)>,
    id: String,
    action: &'static str,
) {
    let paths = paths.clone();
    let cfg = cfg.clone();
    let replies = replies.clone();
    std::thread::spawn(move || {
        let outcome = api::decide(&paths, &cfg, &id, action);
        let _ = replies.send((id, outcome));
    });
}

#[allow(clippy::too_many_arguments)]
fn paint(
    body: &gtk4::Box,
    window: &libadwaita::ApplicationWindow,
    view_model: &model::ViewModel,
    collapsed_flag: &Rc<Cell<bool>>,
    pinned_flag: &Rc<Cell<bool>>,
    origin: &Rc<Cell<(i32, i32)>>,
    paths: &Paths,
    cfg: &Config,
    model: &Rc<RefCell<Model>>,
    refresh: &Rc<Cell<bool>>,
    replies: &mpsc::Sender<(String, api::Outcome)>,
) {
    let collapsed = collapsed_flag.get();
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }
    let handlers = handlers_for(
        window,
        collapsed_flag,
        pinned_flag,
        origin,
        paths,
        cfg,
        model,
        refresh,
        replies,
    );
    if collapsed {
        let pill = view::build_pill(view_model, &handlers);
        // The collapsed window has no header, so the pill itself is the drag
        // area (WID-42). Its click gesture still expands on release. While the
        // window is pinned there is no drag area, so it cannot be moved.
        let area = view::drag_area(pill.upcast_ref(), pinned_flag.get());
        area.add_css_class("pill-surface");
        body.append(&area);
        // The window takes the pill's own width and height, so the collapsed
        // state never keeps the 340 px column or a stretched pill.
        let (_, natural_width, _, _) = pill.measure(gtk4::Orientation::Horizontal, -1);
        let (_, natural_height, _, _) = pill.measure(gtk4::Orientation::Vertical, -1);
        resize(window, natural_width.max(1), natural_height.max(1));
        return;
    }
    resize(window, 340, 620);
    let selected = model.borrow().selected_id();
    let scroll = gtk4::ScrolledWindow::builder()
        .child(&view::build(view_model, &handlers, selected.as_deref()))
        .vexpand(true)
        .hexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    body.append(&scroll);
    let _ = confirm_shown(paths, cfg, model, replies);
}

#[allow(clippy::too_many_arguments)]
fn handlers_for(
    window: &libadwaita::ApplicationWindow,
    collapsed_flag: &Rc<Cell<bool>>,
    pinned_flag: &Rc<Cell<bool>>,
    origin: &Rc<Cell<(i32, i32)>>,
    paths: &Paths,
    cfg: &Config,
    model: &Rc<RefCell<Model>>,
    refresh: &Rc<Cell<bool>>,
    replies: &mpsc::Sender<(String, api::Outcome)>,
) -> view::Handlers {
    let request_paths = paths.clone();
    let request_cfg = cfg.clone();
    let request_replies = replies.clone();
    let session_paths = paths.clone();
    let session_cfg = cfg.clone();
    let session_replies = replies.clone();
    view::Handlers {
        request: Rc::new(move |id, action| {
            let decision = match action.action {
                model::ButtonAction::Approve => "approve",
                model::ButtonAction::Deny => "deny",
                model::ButtonAction::Always => "always",
                model::ButtonAction::Open | model::ButtonAction::Dismiss => return,
            };
            send_decision(
                &request_paths,
                &request_cfg,
                &request_replies,
                id.to_string(),
                decision,
            );
        }),
        session: Rc::new(move |id, action| {
            let open = match action.action {
                model::ButtonAction::Open => true,
                model::ButtonAction::Dismiss => false,
                model::ButtonAction::Approve
                | model::ButtonAction::Deny
                | model::ButtonAction::Always => return,
            };
            let paths = session_paths.clone();
            let cfg = session_cfg.clone();
            let id = id.to_string();
            let replies = session_replies.clone();
            std::thread::spawn(move || {
                let outcome = if open {
                    api::open(&paths, &cfg, &id)
                } else {
                    api::dismiss(&paths, &cfg, &id)
                };
                if outcome == api::Outcome::Down {
                    let _ = replies.send((id, outcome));
                }
            });
        }),
        pin: Rc::new({
            let window = window.clone();
            let pinned_flag = Rc::clone(pinned_flag);
            let collapsed_flag = Rc::clone(collapsed_flag);
            let origin = Rc::clone(origin);
            let paths = paths.clone();
            let refresh = Rc::clone(refresh);
            move || {
                let next = !pinned_flag.get();
                pinned_flag.set(next);
                save_placement(&window, &paths, &origin, collapsed_flag.get(), next);
                // Mutter rewrites `_NET_WM_STATE` when the click focuses the
                // window, so the request is repeated after that, like the map
                // path does; otherwise a single message is silently lost. Each
                // timer reads the flag when it fires, so a fast second click is
                // never overwritten by the earlier one's late request.
                for delay in [0, 120, 500] {
                    let window = window.clone();
                    let pinned_flag = Rc::clone(&pinned_flag);
                    gtk4::glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                        let Some(xid) = x11_xid(&window) else {
                            return;
                        };
                        if let Some(above) = above_for(true, pinned_flag.get()) {
                            set_above(xid, above);
                        }
                    });
                }
                refresh.set(true);
            }
        }),
        collapse: Rc::new({
            let window = window.clone();
            let collapsed_flag = Rc::clone(collapsed_flag);
            let pinned_flag = Rc::clone(pinned_flag);
            let origin = Rc::clone(origin);
            let paths = paths.clone();
            let refresh = Rc::clone(refresh);
            move || {
                collapsed_flag.set(true);
                save_placement(&window, &paths, &origin, true, pinned_flag.get());
                refresh.set(true);
            }
        }),
        expand: Rc::new({
            let window = window.clone();
            let collapsed_flag = Rc::clone(collapsed_flag);
            let pinned_flag = Rc::clone(pinned_flag);
            let origin = Rc::clone(origin);
            let paths = paths.clone();
            let refresh = Rc::clone(refresh);
            move || {
                collapsed_flag.set(false);
                save_placement(&window, &paths, &origin, false, pinned_flag.get());
                refresh.set(true);
            }
        }),
        close: Rc::new({
            let window = window.clone();
            move || {
                // Persist and quit through the one path the window already has:
                // `close_request` saves x/y, `collapsed` and `pinned`, and
                // returning `Proceed` lets the default handler destroy the
                // window. The app is single-instance, so the last window gone
                // ends the process; the daemon is a separate process and stays.
                window.close();
            }
        }),
        select: Rc::new({
            let model = Rc::clone(model);
            move |id| {
                if model.borrow().selected_id().as_deref() == Some(id) {
                    return;
                }
                // Selection has no visual state of its own: it only decides which
                // card Enter/Esc act on. Repainting here would rebuild the tree
                // while a press is still in flight, destroying the button under
                // the pointer before its release could emit `clicked`; that is
                // why Approve needed a second click.
                model.borrow_mut().select(Some(id.to_string()));
            }
        }),
    }
}

fn save_placement(
    window: &libadwaita::ApplicationWindow,
    paths: &Paths,
    origin: &Rc<Cell<(i32, i32)>>,
    collapsed: bool,
    pinned: bool,
) {
    let (x, y) = current_origin(window).unwrap_or(origin.get());
    origin.set((x, y));
    let _ = persist::save(
        paths,
        &persist::Placement {
            x,
            y,
            collapsed,
            pinned,
        },
    );
}

fn confirm_shown(
    paths: &Paths,
    cfg: &Config,
    model: &Rc<RefCell<Model>>,
    replies: &mpsc::Sender<(String, api::Outcome)>,
) -> Option<std::thread::JoinHandle<()>> {
    let ids = model.borrow().unseen();
    if ids.is_empty() {
        return None;
    }
    {
        let mut model = model.borrow_mut();
        for id in &ids {
            model.mark_seen(id);
        }
    }
    let paths = paths.clone();
    let cfg = cfg.clone();
    let replies = replies.clone();
    Some(std::thread::spawn(move || {
        for id in ids {
            let outcome = api::seen(&paths, &cfg, &id);
            if outcome == api::Outcome::Down {
                let _ = replies.send((id, outcome));
            }
        }
    }))
}

fn x11_xid(window: &libadwaita::ApplicationWindow) -> Option<u32> {
    let surface = window.surface()?;
    let x11 = surface.downcast::<X11Surface>().ok()?;
    Some(x11.xid() as u32)
}

/// Whether the window should ask the WM to stay above others. `None` while the
/// window has no X11 surface yet, so the caller can skip the message.
///
/// The pin flag is the single source of truth; every caller (map, focus,
/// `notify::is-active`, the pin click) routes through here so no path can
/// re-assert "on" from a stale read.
fn above_for(has_surface: bool, pinned: bool) -> Option<bool> {
    has_surface.then_some(pinned)
}

/// Resizes the X11 window in this turn, so the frame that already holds the new
/// content is presented at the new size instead of the previous allocation.
/// Resizes through GTK so the toolkit's buffer and the X11 window never
/// disagree. A raw `ConfigureWindow` changed the window under GTK's feet: GTK
/// kept drawing at the previous allocation and the compositor showed that
/// larger buffer inside the new window as vertical stripes.
///
/// `resizable` is toggled around the resize because it pins the WM's min and
/// max size: leaving it off while the new size is negotiated would clamp the
/// window to the previous one. It is restored one main-loop turn later, after
/// GTK has applied and drawn the new allocation.
fn resize(window: &libadwaita::ApplicationWindow, width: i32, height: i32) {
    window.set_resizable(true);
    window.set_default_size(width, height);
    window.queue_resize();
    let window = window.clone();
    gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(50), move || {
        window.set_resizable(false);
    });
}

/// Saves the placement and then ends the widget.
///
/// `end` is what terminates the process (closing the window, whose
/// `close_request` handler returns `Proceed`); it is a parameter so the
/// sequence is testable without a display.
fn close_widget(
    paths: &Paths,
    origin: (i32, i32),
    collapsed: bool,
    pinned: bool,
    end: Box<dyn FnOnce()>,
) {
    let _ = persist::save(
        paths,
        &persist::Placement {
            x: origin.0,
            y: origin.1,
            collapsed,
            pinned,
        },
    );
    end();
}

fn place(xid: u32, origin: (i32, i32)) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt};
    if origin.0 == 0 && origin.1 == 0 {
        return;
    }
    let Ok((conn, _)) = x11rb::connect(None) else {
        return;
    };
    let _ = conn.configure_window(xid, &ConfigureWindowAux::new().x(origin.0).y(origin.1));
    let _ = conn.flush();
}

fn set_above(xid: u32, on: bool) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask};
    let Ok((conn, screen)) = x11rb::connect(None) else {
        return;
    };
    let Some(root) = conn.setup().roots.get(screen).map(|s| s.root) else {
        return;
    };
    let atom = |name: &[u8]| -> Option<u32> {
        conn.intern_atom(false, name)
            .ok()?
            .reply()
            .ok()
            .map(|r| r.atom)
    };
    let (Some(state), Some(above)) = (atom(b"_NET_WM_STATE"), atom(b"_NET_WM_STATE_ABOVE")) else {
        return;
    };
    // `_NET_WM_STATE_ADD` is 1 and `_NET_WM_STATE_REMOVE` is 0. The source stays 0.
    let mode = if on { 1 } else { 0 };
    let event = ClientMessageEvent::new(32, xid, state, [mode, above, 0, 0, 0]);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    );
    let _ = conn.flush();
}

fn current_origin(window: &libadwaita::ApplicationWindow) -> Option<(i32, i32)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;
    let xid = x11_xid(window)?;
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let point = conn
        .translate_coordinates(xid, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    Some((i32::from(point.dst_x), i32::from(point.dst_y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentinel::protocol::{PendingInfo, SessionInfo, StreamEvent};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn seen_conflict_is_not_announced() {
        let home = std::env::temp_dir().join(format!(
            "sentinel-ui-seen-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/sentinel")).unwrap();
        let paths = Paths::from_vars(Some(home.to_str().unwrap()), None, None);
        std::fs::write(paths.token_file(), "sekret").unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            loop {
                let n = sock.read(&mut tmp).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            sock.write_all(b"HTTP/1.1 409 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .unwrap();
            String::from_utf8(buf).unwrap()
        });

        let info = SessionInfo {
            id: "s1".into(),
            name: "a".into(),
            cwd: "/work/a".into(),
            last_event: "Stop".into(),
            pending: vec![PendingInfo {
                id: "r-1".into(),
                tool: "Bash".into(),
                subject: "ls".into(),
                title: "Bash".into(),
                body: "ls".into(),
                can_always: false,
                created_at: "2026-11-29T12:00:00.000Z".into(),
            }],
            state: "rodando".into(),
            state_since: "2026-11-29T12:00:00.000Z".into(),
            snippet: None,
        };
        let model = Rc::new(RefCell::new(Model::new()));
        model.borrow_mut().apply(StreamEvent::Session(info));
        let (tx, rx) = mpsc::channel();
        let cfg = Config {
            port,
            ..Config::default()
        };
        confirm_shown(&paths, &cfg, &model, &tx)
            .expect("the pending request is unseen")
            .join()
            .unwrap();
        assert!(
            rx.try_recv().is_err(),
            "a 409 on seen was announced to the window"
        );
        let raw = server.join().unwrap();
        assert!(raw.starts_with("POST /v1/requests/r-1/seen "), "{raw}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_pin_flag_is_the_only_source_of_the_x11_state() {
        // Every path (map, focus, is-active, click) asks this function, so a
        // pinned=false window can never be asked to stay above.
        assert_eq!(above_for(true, true), Some(true));
        assert_eq!(above_for(true, false), Some(false));
        assert_eq!(above_for(false, true), None, "no surface yet");
        assert_eq!(above_for(false, false), None);
    }

    #[test]
    fn closing_persists_the_three_fields_and_ends_the_widget() {
        let home = std::env::temp_dir().join(format!(
            "sentinel-ui-close-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".config/sentinel")).unwrap();
        let paths = Paths::from_vars(Some(home.to_str().unwrap()), None, None);
        // A stale value on disk must not survive the close.
        persist::save(
            &paths,
            &persist::Placement {
                x: 1,
                y: 2,
                collapsed: false,
                pinned: true,
            },
        )
        .unwrap();

        let ended = Rc::new(Cell::new(false));
        let flag = Rc::clone(&ended);
        close_widget(
            &paths,
            (11, 22),
            true,
            false,
            Box::new(move || flag.set(true)),
        );
        let saved = persist::load(&paths);
        assert_eq!(
            saved,
            persist::Placement {
                x: 11,
                y: 22,
                collapsed: true,
                pinned: false,
            }
        );
        assert!(ended.get(), "the close must end the widget");
        let _ = std::fs::remove_dir_all(&home);
    }
}
