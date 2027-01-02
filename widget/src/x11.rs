//! One X11 connection for the whole widget (AD-037).
//!
//! Before this, every call to `set_above`, `place` and `current_origin` opened
//! its own connection and threw away every error, so a failure looked exactly
//! like a success: the pin stopped working and nothing said why. This module
//! opens the connection once, keeps it, logs what fails, and watches
//! `_NET_WM_STATE` on our own window so the window manager rewriting it is
//! noticed instead of guessed at with timers.

use crate::log::Log;
use std::cell::{Cell, RefCell};
use std::os::fd::{AsFd, AsRawFd, RawFd};
use std::rc::Rc;
use x11rb::connection::Connection as _;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux, ConnectionExt,
    EventMask,
};
use x11rb::rust_connection::RustConnection;

/// What to do about `_NET_WM_STATE_ABOVE` once the current state is known.
///
/// The pin is the only source of truth: the widget never asks for `above` when
/// the pin is off, and never removes it when the pin is on. `None` means the
/// state could not be read yet, and the caller leaves it alone.
#[derive(Debug, PartialEq, Eq)]
pub enum PinAction {
    Nothing,
    Add,
    Remove,
}

pub fn pin_action(has_above: Option<bool>, pinned: bool) -> PinAction {
    match (has_above, pinned) {
        (Some(false), true) => PinAction::Add,
        (Some(true), false) => PinAction::Remove,
        _ => PinAction::Nothing,
    }
}

/// Whether a pin request may be sent yet.
///
/// EWMH: a window the manager has not taken over ignores `_NET_WM_STATE`, so
/// sending then would be lost silently. Only `Some(true)` (ICCCM `WM_STATE`
/// present) allows the request; an unreadable state is not a reason to guess.
pub fn may_send_pin(managed: Option<bool>) -> bool {
    managed == Some(true)
}

/// Whether the window still needs to be moved to the saved position.
///
/// Used once, a second after the map: `place` can run before the window
/// manager has managed the window, and then the restore is lost. A saved
/// `(0, 0)` means there was no saved position, so there is nothing to restore.
/// A couple of pixels of difference is the WM's frame, not a lost restore, and
/// moving again for it would only fight the manager.
pub fn position_needs_restore(saved: (i32, i32), current: (i32, i32)) -> bool {
    const TOLERANCE: i32 = 2;
    if saved == (0, 0) {
        return false;
    }
    (saved.0 - current.0).abs() > TOLERANCE || (saved.1 - current.1).abs() > TOLERANCE
}

/// Why a request failed. Only a lost connection is worth dropping the
/// connection for: an `X11Error` (`BadWindow`, `BadMatch`) is this request's
/// fault and the connection is still healthy. Dropping it on a protocol error
/// would also throw away the property selection the watch depends on.
#[derive(Debug)]
enum Failure {
    Connection(String),
    Protocol(String),
}

impl Failure {
    fn is_connection(&self) -> bool {
        matches!(self, Failure::Connection(_))
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Connection(text) => write!(f, "connection: {text}"),
            Failure::Protocol(text) => write!(f, "protocol: {text}"),
        }
    }
}

fn classify(err: ReplyError) -> Failure {
    // `ReplyError` has a readable `Display`; `X11Error` alone does not.
    let text = err.to_string();
    match err {
        ReplyError::ConnectionError(_) => Failure::Connection(text),
        ReplyError::X11Error(_) => Failure::Protocol(text),
    }
}

fn connection(err: x11rb::errors::ConnectionError) -> Failure {
    Failure::Connection(err.to_string())
}

struct Atoms {
    state: u32,
    above: u32,
    /// ICCCM `WM_STATE`: the window manager writes it when it takes the window
    /// over. Until then a `_NET_WM_STATE` request is ignored, which is why the
    /// pin waits for this instead of a delay (AD-037).
    wm_state: u32,
}

struct Handle {
    conn: RustConnection,
    root: u32,
    atoms: Atoms,
}

type Watch = (gtk4::glib::SourceId, RawFd);
type OnStateChanged = Rc<dyn Fn(u32)>;
type OnMoved = Rc<dyn Fn()>;

/// The shared connection, opened on first use and kept for the process.
#[derive(Clone)]
pub struct X11 {
    inner: Rc<RefCell<Option<Handle>>>,
    log: Log,
    /// Seconds to wait before the next retry; 0 when no retry is in flight.
    retry_delay: Rc<Cell<u32>>,
    /// The glib watch on the connection's fd, with the fd it was made for.
    watch: Rc<RefCell<Option<Watch>>>,
    /// Called for each window whose `_NET_WM_STATE` changed.
    on_state: Rc<RefCell<Option<OnStateChanged>>>,
    /// The window whose `_NET_WM_STATE` we asked to observe. The selection is
    /// per connection, so it has to be made again after every reconnect.
    watched: Rc<Cell<Option<u32>>>,
    /// Called when the watched window was configured: moved or resized.
    on_moved: Rc<RefCell<Option<OnMoved>>>,
    /// A `ConfigureNotify` for the watched window is waiting to be reported.
    moved: Rc<Cell<bool>>,
    /// Whether a drain of the queued events is already scheduled.
    drain_scheduled: Rc<Cell<bool>>,
    /// The window already reported as not managed, so a window that is mapped
    /// and focused before the manager takes it over writes that notice once
    /// instead of on every path.
    unmanaged_noted: Rc<Cell<Option<u32>>>,
}

impl X11 {
    pub fn new(log: Log) -> Self {
        Self {
            inner: Rc::new(RefCell::new(None)),
            log,
            retry_delay: Rc::new(Cell::new(0)),
            watch: Rc::new(RefCell::new(None)),
            on_state: Rc::new(RefCell::new(None)),
            watched: Rc::new(Cell::new(None)),
            on_moved: Rc::new(RefCell::new(None)),
            moved: Rc::new(Cell::new(false)),
            drain_scheduled: Rc::new(Cell::new(false)),
            unmanaged_noted: Rc::new(Cell::new(None)),
        }
    }

    /// Reports the window as not managed yet, once: a window that is mapped and
    /// focused before the manager takes it over would otherwise say it on every
    /// path.
    pub fn note_unmanaged(&self, xid: u32) {
        if self.unmanaged_noted.get() == Some(xid) {
            return;
        }
        self.unmanaged_noted.set(Some(xid));
        self.log.write(&format!(
            "pin: {xid:#x} is not managed yet; waiting for WM_STATE"
        ));
    }

    fn open(&self) -> Option<Handle> {
        let (conn, screen) = match x11rb::connect(None) {
            Ok(pair) => pair,
            Err(err) => {
                self.log.write(&format!("x11: connect failed: {err}"));
                return None;
            }
        };
        let Some(root) = conn.setup().roots.get(screen).map(|s| s.root) else {
            self.log.write("x11: the connection reported no screen");
            return None;
        };
        let atom = |name: &[u8]| -> Option<u32> {
            conn.intern_atom(false, name)
                .ok()?
                .reply()
                .ok()
                .map(|reply| reply.atom)
        };
        let (Some(state), Some(above), Some(wm_state)) = (
            atom(b"_NET_WM_STATE"),
            atom(b"_NET_WM_STATE_ABOVE"),
            atom(b"WM_STATE"),
        ) else {
            self.log
                .write("x11: could not intern the window state atoms");
            return None;
        };
        Some(Handle {
            conn,
            root,
            atoms: Atoms {
                state,
                above,
                wm_state,
            },
        })
    }

    /// Connects if needed. A new connection gets the fd watch and, if a window
    /// was already being observed, the property selection and the pin again:
    /// both belong to the old connection and are gone with it.
    fn ensure_connected(&self) -> bool {
        if self.inner.borrow().is_some() {
            return true;
        }
        match self.open() {
            Some(handle) => {
                *self.inner.borrow_mut() = Some(handle);
                self.resumed();
                true
            }
            None => {
                self.schedule_retry();
                false
            }
        }
    }

    /// Restores everything a connection carries: the fd watch, the property
    /// selection and the pin state for the window we were observing.
    fn resumed(&self) {
        self.install_watch();
        let Some(xid) = self.watched.get() else {
            return;
        };
        match self.watch_now(xid) {
            Ok(()) => {
                let handler = self.on_state.borrow().clone();
                if let Some(handler) = handler {
                    handler(xid);
                }
            }
            Err(failure) => {
                self.log
                    .write(&format!("x11: re-watching {xid:#x} failed: {failure}"));
                if failure.is_connection() {
                    self.drop_connection();
                }
            }
        }
    }

    /// Runs `f` on the shared connection, connecting first if needed.
    ///
    /// A request with a reply makes x11rb read the socket and queue any event
    /// that arrived before the reply. The fd then has nothing left to read, so
    /// the glib watch does not fire and those events would sit in the queue
    /// until unrelated traffic. That is exactly the moment Mutter rewrites
    /// `_NET_WM_STATE` (a focus change), so a drain is queued after every call.
    fn with<R>(&self, f: impl FnOnce(&Handle) -> R) -> Option<R> {
        if !self.ensure_connected() {
            return None;
        }
        let result = {
            let borrow = self.inner.borrow();
            let handle = borrow.as_ref()?;
            f(handle)
        };
        self.drain_soon();
        Some(result)
    }

    /// Queues one dispatch on the main loop, so events already read into
    /// x11rb's queue reach the handler. Re-entrancy is safe: the handler can
    /// call back into this module, which only schedules another drain.
    fn drain_soon(&self) {
        if self.drain_scheduled.replace(true) {
            return;
        }
        let this = self.clone();
        gtk4::glib::idle_add_local_once(move || {
            this.drain_scheduled.set(false);
            let _ = this.dispatch_events();
        });
    }

    fn install_watch(&self) {
        let Some(fd) = self.fd() else {
            return;
        };
        let mut watch = self.watch.borrow_mut();
        if watch.as_ref().is_some_and(|(_, watched)| *watched == fd) {
            return;
        }
        if let Some((source, _)) = watch.take() {
            source.remove();
        }
        let this = self.clone();
        let source = gtk4::glib::unix_fd_add_local(
            fd,
            gtk4::glib::IOCondition::IN
                | gtk4::glib::IOCondition::HUP
                | gtk4::glib::IOCondition::ERR,
            move |_, condition| {
                // A dead or broken fd reports HUP/ERR forever; breaking the
                // source stops the hot loop. The retry chain reconnects, which
                // restores the watch and the pin.
                if condition.intersects(gtk4::glib::IOCondition::HUP | gtk4::glib::IOCondition::ERR)
                {
                    this.log.write("x11: the connection reported HUP/ERR");
                    this.drop_connection();
                    return gtk4::glib::ControlFlow::Break;
                }
                if this.dispatch_events() {
                    gtk4::glib::ControlFlow::Continue
                } else {
                    gtk4::glib::ControlFlow::Break
                }
            },
        );
        *watch = Some((source, fd));
    }

    /// Reads what is waiting and reports each `_NET_WM_STATE` change to the
    /// caller's handler. Returns false when the connection is gone.
    fn dispatch_events(&self) -> bool {
        let changed = match self.pump_state_changes() {
            Ok(changed) => changed,
            Err(failure) => {
                self.log
                    .write(&format!("x11: reading events failed: {failure}"));
                if failure.is_connection() {
                    self.drop_connection();
                }
                return false;
            }
        };
        if self.moved.replace(false) {
            let handler = self.on_moved.borrow().clone();
            if let Some(handler) = handler {
                handler();
            }
        }
        if changed.is_empty() {
            return true;
        }
        let handler = self.on_state.borrow().clone();
        if let Some(handler) = handler {
            for window in changed {
                handler(window);
            }
        }
        true
    }

    fn schedule_retry(&self) {
        // One retry chain at a time.
        if self.retry_delay.get() != 0 {
            return;
        }
        self.retry_tick(1);
    }

    /// Reconnects after `delay` seconds, doubling the wait up to 30 s. Each
    /// failure is logged, so a session that lost its X server shows why.
    fn retry_tick(&self, delay: u32) {
        self.retry_delay.set(delay);
        let this = self.clone();
        gtk4::glib::timeout_add_seconds_local_once(delay, move || {
            this.retry_delay.set(0);
            if this.inner.borrow().is_some() {
                return;
            }
            match this.open() {
                Some(handle) => {
                    *this.inner.borrow_mut() = Some(handle);
                    this.log.write("x11: connection restored");
                    this.resumed();
                }
                None => this.retry_tick((delay * 2).min(30)),
            }
        });
    }

    /// Forgets the connection. The glib watch goes with it, and a retry is
    /// scheduled so the watch and the pin come back without waiting for the
    /// next unrelated request.
    fn drop_connection(&self) {
        if let Some((source, _)) = self.watch.borrow_mut().take() {
            source.remove();
        }
        *self.inner.borrow_mut() = None;
        self.schedule_retry();
    }

    /// Which of `codes` are physically down right now, whichever window had
    /// focus when they went down. `None` when the server cannot be asked.
    pub fn keys_down(&self, codes: &[u32]) -> Option<Vec<u32>> {
        let outcome = self.with(|handle| {
            handle
                .conn
                .query_keymap()
                .map_err(connection)?
                .reply()
                .map_err(classify)
        })?;
        match outcome {
            Ok(reply) => Some(
                codes
                    .iter()
                    .copied()
                    .filter(|&code| {
                        reply
                            .keys
                            .get(code as usize / 8)
                            .is_some_and(|byte| byte & (1 << (code % 8)) != 0)
                    })
                    .collect(),
            ),
            Err(failure) => {
                self.log
                    .write(&format!("x11: querying the keyboard failed: {failure}"));
                if failure.is_connection() {
                    self.drop_connection();
                }
                None
            }
        }
    }

    /// Moves the window to `origin`, on the shared connection.
    pub fn place(&self, xid: u32, origin: (i32, i32)) {
        if origin.0 == 0 && origin.1 == 0 {
            return;
        }
        let outcome = self
            .with(|handle| {
                handle
                    .conn
                    .configure_window(xid, &ConfigureWindowAux::new().x(origin.0).y(origin.1))
                    .map_err(connection)?
                    .check()
                    .map_err(classify)?;
                handle.conn.flush().map_err(connection)
            })
            .unwrap_or_else(|| Err(Failure::Connection("no connection".to_string())));
        if let Err(failure) = outcome {
            self.log.write(&format!(
                "x11: place {xid:#x} at {origin:?} failed: {failure}"
            ));
            if failure.is_connection() {
                self.drop_connection();
            }
        }
    }

    /// Asks for `_NET_WM_STATE_ABOVE` to be on or off. Returns whether the
    /// request was written, so the caller can log the attempt that matters.
    pub fn set_above(&self, xid: u32, on: bool) -> bool {
        let outcome = self
            .with(|handle| {
                let mode = if on { 1 } else { 0 };
                let event = ClientMessageEvent::new(
                    32,
                    xid,
                    handle.atoms.state,
                    [mode, handle.atoms.above, 0, 0, 0],
                );
                handle
                    .conn
                    .send_event(
                        false,
                        handle.root,
                        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                        event,
                    )
                    .map_err(connection)?
                    .check()
                    .map_err(classify)?;
                handle.conn.flush().map_err(connection)
            })
            .unwrap_or_else(|| Err(Failure::Connection("no connection".to_string())));
        match outcome {
            Ok(()) => true,
            Err(failure) => {
                let what = if on { "add" } else { "remove" };
                self.log.write(&format!(
                    "x11: set_above {what} on {xid:#x} failed: {failure}"
                ));
                if failure.is_connection() {
                    self.drop_connection();
                }
                false
            }
        }
    }

    /// Reads `_NET_WM_STATE` and says whether `_NET_WM_STATE_ABOVE` is in it.
    /// `None` when the state cannot be read, so nothing is assumed.
    pub fn read_above(&self, xid: u32) -> Option<bool> {
        self.with(|handle| {
            let reply = handle
                .conn
                .get_property(false, xid, handle.atoms.state, AtomEnum::ATOM, 0, 64)
                .ok()?
                .reply()
                .ok()?;
            Some(
                reply
                    .value32()
                    .map(|values| values.into_iter().any(|atom| atom == handle.atoms.above))
                    .unwrap_or(false),
            )
        })
        .flatten()
    }

    /// Asks to receive `PropertyNotify` and `ConfigureNotify` for this window on
    /// our own connection.
    /// X11 event masks are per client, so GDK's selection is untouched.
    pub fn watch_state(&self, xid: u32) -> bool {
        // Remembered before the attempt: a reconnect restores it.
        self.watched.set(Some(xid));
        match self.watch_now(xid) {
            Ok(()) => true,
            Err(failure) => {
                self.log
                    .write(&format!("x11: watching {xid:#x} failed: {failure}"));
                if failure.is_connection() {
                    self.drop_connection();
                }
                false
            }
        }
    }

    fn watch_now(&self, xid: u32) -> Result<(), Failure> {
        self.with(|handle| {
            handle
                .conn
                .change_window_attributes(
                    xid,
                    &ChangeWindowAttributesAux::new()
                        .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
                )
                .map_err(connection)?
                .check()
                .map_err(classify)?;
            handle.conn.flush().map_err(connection)
        })
        .unwrap_or(Err(Failure::Connection("no connection".to_string())))
    }

    /// Reads `WM_STATE`. `Some(true)` once the window manager has taken the
    /// window over: from then on a `_NET_WM_STATE` request is honoured, and
    /// before then it is ignored. `None` when it cannot be read.
    pub fn is_managed(&self, xid: u32) -> Option<bool> {
        self.with(|handle| {
            let reply = handle
                .conn
                .get_property(false, xid, handle.atoms.wm_state, AtomEnum::ANY, 0, 2)
                .ok()?
                .reply()
                .ok()?;
            // A property that does not exist comes back with type None (0).
            Some(reply.type_ != 0)
        })
        .flatten()
    }

    /// Reads the window's position on the shared connection.
    pub fn origin(&self, xid: u32) -> Option<(i32, i32)> {
        self.with(|handle| {
            let point = handle
                .conn
                .translate_coordinates(xid, handle.root, 0, 0)
                .ok()?
                .reply()
                .ok()?;
            Some((i32::from(point.dst_x), i32::from(point.dst_y)))
        })
        .flatten()
    }

    /// Sets the handler for `_NET_WM_STATE` changes and starts watching.
    pub fn on_state_changed(&self, handler: OnStateChanged) {
        *self.on_state.borrow_mut() = Some(handler);
        if self.ensure_connected() {
            self.install_watch();
        }
    }

    /// Sets the handler for moves of the watched window. The manager reports
    /// them as `ConfigureNotify`, during a drag it runs too.
    pub fn on_moved(&self, handler: OnMoved) {
        *self.on_moved.borrow_mut() = Some(handler);
    }

    /// Reads everything waiting on the connection. Returns the windows whose
    /// `_NET_WM_STATE` or `WM_STATE` changed: the first means the state may
    /// need repairing, the second that the window manager has just taken the
    /// window over and a request will be honoured from now on.
    fn pump_state_changes(&self) -> Result<Vec<u32>, Failure> {
        let mut changed = Vec::new();
        let borrow = self.inner.borrow();
        let Some(handle) = borrow.as_ref() else {
            return Ok(changed);
        };
        loop {
            match handle.conn.poll_for_event() {
                Ok(Some(x11rb::protocol::Event::PropertyNotify(notify))) => {
                    let atoms = &handle.atoms;
                    let relevant = notify.atom == atoms.state || notify.atom == atoms.wm_state;
                    if relevant && !changed.contains(&notify.window) {
                        changed.push(notify.window);
                    }
                }
                Ok(Some(x11rb::protocol::Event::ConfigureNotify(notify))) => {
                    if self.watched.get() == Some(notify.window) {
                        self.moved.set(true);
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(err) => return Err(connection(err)),
            }
        }
        Ok(changed)
    }

    fn fd(&self) -> Option<RawFd> {
        let borrow = self.inner.borrow();
        let handle = borrow.as_ref()?;
        Some(handle.conn.stream().as_fd().as_raw_fd())
    }

    /// Drops the connection as if it had died, for the host test that proves
    /// the watch and the pin come back on the next connection.
    #[cfg(test)]
    fn simulate_lost_connection(&self) {
        self.drop_connection();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn the_pin_decides_and_the_current_state_only_says_what_is_missing() {
        // Pinned: add only when the state is known to be without `above`.
        assert_eq!(pin_action(Some(false), true), PinAction::Add);
        assert_eq!(pin_action(Some(true), true), PinAction::Nothing);
        // Unpinned: the same in the other direction.
        assert_eq!(pin_action(Some(true), false), PinAction::Remove);
        assert_eq!(pin_action(Some(false), false), PinAction::Nothing);
        // An unreadable state is never guessed at, so nothing is sent.
        assert_eq!(pin_action(None, true), PinAction::Nothing);
        assert_eq!(pin_action(None, false), PinAction::Nothing);
    }

    #[test]
    fn only_a_lost_connection_is_worth_dropping_the_connection() {
        // A protocol error (BadWindow on a stale xid, BadMatch) is that
        // request's fault; the connection stays, and with it the property
        // selection the watch depends on.
        let protocol = ReplyError::X11Error(x11rb::x11_utils::X11Error {
            error_kind: x11rb::protocol::ErrorKind::Window,
            error_code: 3,
            sequence: 7,
            bad_value: 0,
            minor_opcode: 0,
            major_opcode: 18,
            extension_name: None,
            request_name: None,
        });
        assert!(!classify(protocol).is_connection());

        let lost = ReplyError::ConnectionError(x11rb::errors::ConnectionError::IoError(
            std::io::Error::from(std::io::ErrorKind::BrokenPipe),
        ));
        assert!(classify(lost).is_connection());
    }

    #[test]
    fn the_pin_waits_until_the_window_is_managed() {
        // Only a window the manager has taken over may be asked: before that
        // the request is ignored, and an unreadable state is not a reason to
        // guess.
        assert!(may_send_pin(Some(true)));
        assert!(!may_send_pin(Some(false)));
        assert!(!may_send_pin(None));
    }

    #[test]
    fn the_saved_position_is_restored_only_when_it_did_not_take() {
        // The restore worked: nothing to do.
        assert!(!position_needs_restore((999, 125), (999, 125)));
        // The WM added a frame: that is not a lost restore.
        assert!(!position_needs_restore((999, 125), (997, 127)));
        // No saved position at all: never move the window.
        assert!(!position_needs_restore((0, 0), (400, 300)));
        // The window ended up elsewhere: put it back.
        assert!(position_needs_restore((999, 125), (0, 0)));
        assert!(position_needs_restore((999, 125), (999, 400)));
    }

    /// A private HOME, so the log these tests write is not the real one.
    fn temp_paths() -> sentinel::config::Paths {
        let home = std::env::temp_dir().join(format!(
            "sentinel-x11-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&home);
        sentinel::config::Paths::from_vars(Some(home.to_str().unwrap()), None, None)
    }

    /// Host test helper: a connection plus a window we can write to, acting as
    /// the window manager does.
    fn probe_window() -> Option<(RustConnection, u32, u32, u32)> {
        use x11rb::protocol::xproto::{CreateWindowAux as Create, WindowClass};
        let Ok((conn, screen)) = x11rb::connect(None) else {
            eprintln!("no display; skipping");
            return None;
        };
        let root = conn.setup().roots[screen].root;
        let win = conn.generate_id().unwrap();
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            win,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &Create::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .unwrap();
        conn.flush().unwrap();
        let state = conn
            .intern_atom(false, b"_NET_WM_STATE")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let above = conn
            .intern_atom(false, b"_NET_WM_STATE_ABOVE")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        Some((conn, win, state, above))
    }

    fn write_state(conn: &RustConnection, win: u32, state: u32, above: u32, on: bool) {
        use x11rb::protocol::xproto::PropMode;
        use x11rb::wrapper::ConnectionExt as _;
        let atoms: &[u32] = if on { &[above] } else { &[] };
        conn.change_property32(PropMode::REPLACE, win, state, AtomEnum::ATOM, atoms)
            .unwrap();
        conn.flush().unwrap();
        // A round trip on this connection, so the server has processed the
        // write before the other connection's watch is expected to see it.
        conn.get_input_focus().unwrap().reply().unwrap();
    }

    /// Host test: the real order is map, then the WM writes `WM_STATE` when it
    /// takes the window over. Before that a `_NET_WM_STATE` request is ignored,
    /// so the pin waits for it; this proves both halves: `is_managed` reads
    /// false first and true after, and the write reaches the handler, which is
    /// what wakes `apply_pin` without a timer.
    #[test]
    #[ignore = "needs a display; run with --ignored"]
    fn becoming_managed_is_reported_so_the_pin_waits_for_it() {
        let Some((conn, win, _state, _above)) = probe_window() else {
            return;
        };
        use x11rb::protocol::xproto::PropMode;
        use x11rb::wrapper::ConnectionExt as _;

        let paths = temp_paths();
        let x11 = Rc::new(X11::new(Log::new(&paths)));
        assert!(x11.watch_state(win), "the watch was installed");

        let fired = Rc::new(Cell::new(0u32));
        let counter = Rc::clone(&fired);
        x11.on_state_changed(Rc::new(move |window| {
            if window == win {
                counter.set(counter.get() + 1);
            }
        }));

        // Just mapped, not managed: a request would be dropped by the WM.
        assert_eq!(x11.is_managed(win), Some(false), "not managed yet");

        // The window manager takes it over and records that in WM_STATE.
        let wm_state = conn
            .intern_atom(false, b"WM_STATE")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        conn.change_property32(PropMode::REPLACE, win, wm_state, wm_state, &[1, 0])
            .unwrap();
        conn.flush().unwrap();
        conn.get_input_focus().unwrap().reply().unwrap();

        assert!(
            pump_until(|| fired.get() > 0),
            "taking the window over reached the handler"
        );
        assert_eq!(x11.is_managed(win), Some(true), "and now it is managed");

        let _ = conn.destroy_window(win);
        let _ = conn.flush();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    /// Host test: a move made by someone else, as the window manager does at
    /// the end of a drag, reaches the move handler.
    #[test]
    #[ignore = "needs a display; run with --ignored"]
    fn a_move_by_someone_else_reaches_the_move_handler() {
        let Some((conn, win, _, _)) = probe_window() else {
            return;
        };
        let paths = temp_paths();
        let x11 = Rc::new(X11::new(Log::new(&paths)));
        assert!(x11.watch_state(win), "the watch was installed");

        let fired = Rc::new(Cell::new(0u32));
        let counter = Rc::clone(&fired);
        x11.on_moved(Rc::new(move || counter.set(counter.get() + 1)));
        x11.on_state_changed(Rc::new(|_| {}));

        conn.configure_window(win, &ConfigureWindowAux::new().x(40).y(50))
            .unwrap();
        conn.flush().unwrap();
        assert!(pump_until(|| fired.get() > 0), "the move was reported");

        let _ = conn.destroy_window(win);
        let _ = conn.flush();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    /// Runs the main loop until `done` says so, for the host tests.
    fn pump_until(done: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        let context = gtk4::glib::MainContext::default();
        while !done() {
            if Instant::now() >= deadline {
                return false;
            }
            let _ = context.iteration(false);
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    /// Host test: needs an X server (`DISPLAY`), like the other `--ignored`
    /// tests here. Proves that a `_NET_WM_STATE` write by someone else reaches
    /// the shared connection's handler, which is what replaced the timers.
    #[test]
    #[ignore = "needs a display; run with --ignored"]
    fn a_state_write_by_someone_else_reaches_the_watch() {
        let Some((conn, win, state, above)) = probe_window() else {
            return;
        };
        let paths = temp_paths();
        let x11 = Rc::new(X11::new(Log::new(&paths)));
        assert!(x11.watch_state(win), "the watch was installed");

        let fired = Rc::new(Cell::new(0u32));
        let counter = Rc::clone(&fired);
        x11.on_state_changed(Rc::new(move |window| {
            if window == win {
                counter.set(counter.get() + 1);
            }
        }));

        write_state(&conn, win, state, above, true);
        assert!(pump_until(|| fired.get() > 0), "the change was reported");

        assert_eq!(x11.read_above(win), Some(true), "and the state is readable");
        assert_eq!(pin_action(x11.read_above(win), false), PinAction::Remove);

        let _ = conn.destroy_window(win);
        let _ = conn.flush();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    /// Host test: a write that arrives *while* a request with a reply is in
    /// flight would stay in x11rb's queue and never reach the handler, because
    /// the fd has nothing left to read. The drain after each call is what fixes
    /// that; without it this test times out.
    #[test]
    #[ignore = "needs a display; run with --ignored"]
    fn a_write_queued_during_a_reply_still_reaches_the_watch() {
        let Some((conn, win, state, above)) = probe_window() else {
            return;
        };
        let paths = temp_paths();
        let x11 = Rc::new(X11::new(Log::new(&paths)));
        assert!(x11.watch_state(win), "the watch was installed");

        let fired = Rc::new(Cell::new(0u32));
        let counter = Rc::clone(&fired);
        x11.on_state_changed(Rc::new(move |window| {
            if window == win {
                counter.set(counter.get() + 1);
            }
        }));

        // The write lands first, then a request with a reply reads the socket
        // and takes the event into its internal queue.
        write_state(&conn, win, state, above, true);
        assert_eq!(x11.read_above(win), Some(true), "the reply saw the write");
        assert!(
            pump_until(|| fired.get() > 0),
            "the queued event still reached the handler"
        );

        let _ = conn.destroy_window(win);
        let _ = conn.flush();
        let _ = std::fs::remove_dir_all(&paths.home);
    }

    /// Host test: the property selection belongs to the connection, so a new
    /// connection must select it again for the window it was observing. Without
    /// the restore the second write is never seen.
    #[test]
    #[ignore = "needs a display; run with --ignored"]
    fn the_watch_and_the_pin_come_back_after_a_reconnect() {
        let Some((conn, win, state, above)) = probe_window() else {
            return;
        };
        let paths = temp_paths();
        let x11 = Rc::new(X11::new(Log::new(&paths)));
        assert!(x11.watch_state(win), "the watch was installed");

        let fired = Rc::new(Cell::new(0u32));
        let counter = Rc::clone(&fired);
        x11.on_state_changed(Rc::new(move |window| {
            if window == win {
                counter.set(counter.get() + 1);
            }
        }));

        write_state(&conn, win, state, above, true);
        assert!(pump_until(|| fired.get() > 0), "the first write was seen");
        let after_first = fired.get();

        // The connection dies. A real one would lose the selection; this drops
        // it the same way and forces the next call to reconnect.
        x11.simulate_lost_connection();
        assert_eq!(x11.read_above(win), Some(true), "reconnected and read");

        write_state(&conn, win, state, above, false);
        assert!(
            pump_until(|| fired.get() > after_first),
            "the watch came back with the new connection"
        );

        let _ = conn.destroy_window(win);
        let _ = conn.flush();
        let _ = std::fs::remove_dir_all(&paths.home);
    }
}
