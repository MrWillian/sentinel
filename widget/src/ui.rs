//! GTK window (WID-42 to WID-47, WID-49). Tests of the list stay in `model`.

use crate::{api, model, persist, sse};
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
    std::env::set_var("GDK_BACKEND", "x11");
    let app = libadwaita::Application::builder()
        .application_id("com.sentinel.Widget")
        .build();
    app.connect_activate(build);
    app.run();
}

fn build(app: &libadwaita::Application) {
    let paths = Paths::from_env();
    let cfg = Config::load(&paths);
    let placement = persist::load(&paths);
    let model = Rc::new(RefCell::new(Model::new()));
    let down = Rc::new(Cell::new(true));
    let collapsed = Rc::new(Cell::new(placement.collapsed));
    let refresh = Rc::new(Cell::new(false));
    let (replies_tx, replies_rx) = mpsc::channel::<(String, api::Outcome)>();
    let replies_rx = Rc::new(RefCell::new(replies_rx));
    let origin = Rc::new(Cell::new((placement.x, placement.y)));

    let window = libadwaita::ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .default_width(310)
        .default_height(if placement.collapsed { 48 } else { 420 })
        .title("Sentinel")
        .build();

    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    let handle = gtk4::WindowHandle::new();
    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bar.set_margin_start(8);
    bar.set_margin_end(8);
    bar.set_margin_top(4);
    bar.set_margin_bottom(4);
    let title = gtk4::Label::new(Some("Sentinel"));
    title.set_hexpand(true);
    title.set_halign(gtk4::Align::Start);
    let collapse = gtk4::Button::with_label(if placement.collapsed {
        "Abrir"
    } else {
        "Recolher"
    });
    bar.append(&title);
    bar.append(&collapse);
    handle.set_child(Some(&bar));
    root.append(&handle);

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    body.set_margin_start(8);
    body.set_margin_end(8);
    body.set_margin_bottom(8);
    let scroll = gtk4::ScrolledWindow::builder()
        .child(&body)
        .vexpand(true)
        .build();
    root.append(&scroll);
    window.set_content(Some(&root));

    let redraw = {
        let model = Rc::clone(&model);
        let down = Rc::clone(&down);
        let collapsed = Rc::clone(&collapsed);
        let body = body.clone();
        let window = window.clone();
        let collapse = collapse.clone();
        let paths = paths.clone();
        let cfg = cfg.clone();
        let origin = Rc::clone(&origin);
        let refresh = Rc::clone(&refresh);
        let replies_tx = replies_tx.clone();
        Rc::new(move || {
            // The `Ref` from `borrow` lasts the whole statement. Drop it before
            // `paint`, which borrows the model again to mark requests seen.
            let view = model.borrow().view(SystemTime::now());
            paint(
                &body,
                &window,
                &collapse,
                &view,
                down.get(),
                &collapsed,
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

    {
        let collapsed = Rc::clone(&collapsed);
        let origin = Rc::clone(&origin);
        let paths = paths.clone();
        let window = window.clone();
        let redraw = Rc::clone(&redraw);
        collapse.connect_clicked(move |_| {
            collapsed.set(!collapsed.get());
            let (x, y) = current_origin(&window).unwrap_or(origin.get());
            origin.set((x, y));
            let _ = persist::save(
                &paths,
                &persist::Placement {
                    x,
                    y,
                    collapsed: collapsed.get(),
                    pinned: persist::load(&paths).pinned,
                },
            );
            redraw();
        });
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
        move |_| {
            let window = window.clone();
            let saved = origin.get();
            // Mutter replaces `_NET_WM_STATE` when it focuses the window. A
            // message sent before that is dropped, so the raise is repeated.
            for delay in [50, 400, 1200] {
                let window = window.clone();
                gtk4::glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                    if let Some(xid) = x11_xid(&window) {
                        if delay == 50 {
                            place(xid, saved);
                        }
                        raise_above(xid);
                    }
                });
            }
        }
    });
    let focus = gtk4::EventControllerFocus::new();
    focus.connect_enter({
        let window = window.clone();
        move |_| {
            let window = window.clone();
            gtk4::glib::timeout_add_local_once(Duration::from_millis(50), move || {
                if let Some(xid) = x11_xid(&window) {
                    raise_above(xid);
                }
            });
        }
    });
    window.add_controller(focus);
    window.connect_close_request({
        let window = window.clone();
        let paths = paths.clone();
        let collapsed = Rc::clone(&collapsed);
        let origin = Rc::clone(&origin);
        move |_| {
            let (x, y) = current_origin(&window).unwrap_or(origin.get());
            let _ = persist::save(
                &paths,
                &persist::Placement {
                    x,
                    y,
                    collapsed: collapsed.get(),
                    pinned: persist::load(&paths).pinned,
                },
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
        let model = Rc::clone(&model);
        let down = Rc::clone(&down);
        let redraw = Rc::clone(&redraw);
        let connection = Rc::clone(&connection);
        let refresh = Rc::clone(&refresh);
        let replies_rx = Rc::clone(&replies_rx);
        move || {
            let _keep = &connection;
            let mut changed = refresh.replace(false);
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
            if changed {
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
    collapse: &gtk4::Button,
    view: &model::ViewModel,
    down: bool,
    collapsed_flag: &Rc<Cell<bool>>,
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
    collapse.set_label(if collapsed { "Abrir" } else { "Recolher" });
    window.set_default_size(310, if collapsed { 48 } else { 420 });
    if collapsed {
        let label = view
            .pill
            .text_parts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        let pill = gtk4::Button::with_label(&label);
        let collapsed = Rc::clone(collapsed_flag);
        let origin = Rc::clone(origin);
        let paths = paths.clone();
        let window = window.clone();
        let refresh = Rc::clone(refresh);
        pill.connect_clicked(move |_| {
            collapsed.set(false);
            let (x, y) = current_origin(&window).unwrap_or(origin.get());
            origin.set((x, y));
            let _ = persist::save(
                &paths,
                &persist::Placement {
                    x,
                    y,
                    collapsed: false,
                    pinned: persist::load(&paths).pinned,
                },
            );
            refresh.set(true);
        });
        body.append(&pill);
        return;
    }
    if down {
        body.append(&gtk4::Label::new(Some("Daemon parado")));
    }
    if let Some(empty) = view.empty {
        body.append(&gtk4::Label::new(Some(empty)));
    }
    for session in &view.sessions {
        let block = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        let heading = format!("{} · {} · {}", session.name, session.label, session.elapsed);
        block.append(
            &gtk4::Label::builder()
                .label(&heading)
                .halign(gtk4::Align::Start)
                .build(),
        );
        if let Some(snippet) = &session.snippet {
            block.append(
                &gtk4::Label::builder()
                    .label(snippet)
                    .halign(gtk4::Align::Start)
                    .wrap(true)
                    .build(),
            );
        }
        for request in &session.requests {
            let row = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
            let select = gtk4::Button::with_label(&request.title);
            let id = request.id.clone();
            let model = Rc::clone(model);
            let refresh = Rc::clone(refresh);
            select.connect_clicked(move |_| {
                model.borrow_mut().select(Some(id.clone()));
                refresh.set(true);
            });
            row.append(&select);
            if let Some(notice) = request.notice {
                row.append(&gtk4::Label::new(Some(notice)));
            }
            let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
            for action in &request.buttons {
                let button = gtk4::Button::with_label(action.label);
                button.set_tooltip_text(Some(&action.tooltip));
                match action.style {
                    model::ButtonStyle::Suggested => {
                        button.add_css_class("suggested-action");
                    }
                    model::ButtonStyle::Destructive => {
                        button.add_css_class("destructive-action");
                    }
                    model::ButtonStyle::Plain => {}
                }
                let id = request.id.clone();
                let paths = paths.clone();
                let cfg = cfg.clone();
                let replies = replies.clone();
                let decision = match action.action {
                    model::ButtonAction::Approve => "approve",
                    model::ButtonAction::Deny => "deny",
                    model::ButtonAction::Always => "always",
                    model::ButtonAction::Open | model::ButtonAction::Dismiss => continue,
                };
                button.connect_clicked(move |_| {
                    send_decision(&paths, &cfg, &replies, id.clone(), decision);
                });
                buttons.append(&button);
            }
            row.append(&buttons);
            if !request.body.is_empty() {
                row.append(
                    &gtk4::Label::builder()
                        .label(&request.body)
                        .halign(gtk4::Align::Start)
                        .wrap(true)
                        .build(),
                );
            }
            block.append(&row);
        }
        let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        for action in &session.actions {
            let button = gtk4::Button::with_label(action.label);
            button.set_tooltip_text(Some(&action.tooltip));
            let id = session.id.clone();
            let paths = paths.clone();
            let cfg = cfg.clone();
            let replies = replies.clone();
            let open = match action.action {
                model::ButtonAction::Open => true,
                model::ButtonAction::Dismiss => false,
                model::ButtonAction::Approve
                | model::ButtonAction::Deny
                | model::ButtonAction::Always => continue,
            };
            button.connect_clicked(move |_| {
                let paths = paths.clone();
                let cfg = cfg.clone();
                let id = id.clone();
                let replies = replies.clone();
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
            });
            actions.append(&button);
        }
        block.append(&actions);
        body.append(&block);
    }
    let _ = confirm_shown(paths, cfg, model, replies);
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

fn raise_above(xid: u32) {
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
    // `_NET_WM_STATE_ADD` (1). The source field stays 0, which is what `wmctrl` sends.
    let event = ClientMessageEvent::new(32, xid, state, [1, above, 0, 0, 0]);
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
}
