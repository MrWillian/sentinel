//! GTK window (WID-42 to WID-47, WID-49). Tests of the list stay in `model`.

use crate::{
    api, env, geometry, guard,
    log::Log,
    model, palette, persist, sse, view,
    x11::{self, PinAction, X11},
};
use gdk4_x11::X11Surface;
use gtk4::prelude::*;
use libadwaita::prelude::*;
use model::{Action, Key, Model};
use sentinel::config::{Config, Paths, WidgetRenderer};
use sentinel::portcheck;
use sentinel::protocol::IntegrationInfo;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

type RequestDecision = Rc<dyn Fn(&str, model::ButtonAction)>;

struct ActionTarget {
    id: String,
    action: model::ButtonAction,
    button: gtk4::Widget,
}

#[derive(Default)]
struct LiveCards {
    root: Option<gtk4::Widget>,
    cards: Vec<(String, gtk4::Widget)>,
    buttons: HashMap<usize, ActionTarget>,
    bands: Vec<(String, gtk4::Label)>,
    /// The request whose card says the last press was ignored.
    signal: Option<Signal>,
}

impl LiveCards {
    /// Forgets the tree on screen, used when only the pill is shown.
    fn forget(&mut self) {
        self.root = None;
        self.cards.clear();
        self.buttons.clear();
        self.bands.clear();
        drop_signal(self);
    }
}

struct Signal {
    id: String,
    /// Removes the signal; `None` only inside that removal.
    timer: Option<gtk4::glib::SourceId>,
}

const SIGNAL_TEXT: &str = "Aperte de novo";
const SIGNAL_TIME: Duration = Duration::from_millis(1500);
/// CSS class of the card that shows the signal.
const SIGNAL_CLASS: &str = "press-ignored";

/// Puts the signal on the card that has it and takes it off the others. Only
/// the band text and a class change, so no card moves or changes size.
fn paint_signal(live: &LiveCards) {
    let signalled = live.signal.as_ref().map(|signal| signal.id.as_str());
    for (id, card) in &live.cards {
        if Some(id.as_str()) == signalled {
            card.add_css_class(SIGNAL_CLASS);
        } else {
            card.remove_css_class(SIGNAL_CLASS);
        }
    }
    for (id, band) in &live.bands {
        band.set_label(if Some(id.as_str()) == signalled {
            SIGNAL_TEXT
        } else {
            view::BAND_TEXT
        });
    }
}

fn drop_signal(live: &mut LiveCards) {
    if let Some(timer) = live.signal.take().and_then(|signal| signal.timer) {
        timer.remove();
    }
}

/// Takes the signal off request `id`, when a press on it was accepted.
fn clear_signal(live: &RefCell<LiveCards>, id: &str) {
    let mut live = live.borrow_mut();
    if live.signal.as_ref().is_some_and(|signal| signal.id == id) {
        drop_signal(&mut live);
        paint_signal(&live);
    }
}

/// Says on the card of request `id` that a press was ignored, for 1500 ms.
fn show_signal(live: &Rc<RefCell<LiveCards>>, id: &str) {
    let weak = Rc::downgrade(live);
    let timer = gtk4::glib::timeout_add_local_once(SIGNAL_TIME, move || {
        if let Some(live) = weak.upgrade() {
            let mut live = live.borrow_mut();
            // The source is ending: it must not be removed again.
            live.signal = None;
            paint_signal(&live);
        }
    });
    let mut live = live.borrow_mut();
    drop_signal(&mut live);
    live.signal = Some(Signal {
        id: id.to_string(),
        timer: Some(timer),
    });
    paint_signal(&live);
}

struct ArmedClick {
    id: String,
    action: model::ButtonAction,
    card: Option<guard::CardRect>,
    card_version: Option<u64>,
    scroll_moves: u64,
    allowed_at_press: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClickTarget {
    id: String,
    action: model::ButtonAction,
}

fn card_bounds(card: &gtk4::Widget, root: &gtk4::Widget) -> Option<guard::CardRect> {
    let bounds = card.compute_bounds(root)?;
    let rect = guard::CardRect {
        x: bounds.x().round() as i32,
        y: bounds.y().round() as i32,
        width: bounds.width().round() as i32,
        height: bounds.height().round() as i32,
    };
    rect.is_settled().then_some(rect)
}

fn live_card_rect(live: &LiveCards, id: &str) -> Option<guard::CardRect> {
    let root = live.root.as_ref()?;
    let (_, card) = live.cards.iter().find(|(card_id, _)| card_id == id)?;
    card_bounds(card, root)
}

fn hit_target(
    window: &libadwaita::ApplicationWindow,
    live: &LiveCards,
    x: f64,
    y: f64,
) -> Option<ClickTarget> {
    let picked = window.pick(x, y, gtk4::PickFlags::DEFAULT)?;
    let mut cursor = Some(picked);
    while let Some(widget) = cursor {
        if let Some(target) = live.buttons.get(&(widget.as_ptr() as usize)) {
            return Some(ClickTarget {
                id: target.id.clone(),
                action: target.action,
            });
        }
        cursor = widget.parent();
    }
    None
}

/// The permission card under the point, looked up in the layout on screen now.
fn hit_card(
    window: &gtk4::Window,
    live: &LiveCards,
    x: f64,
    y: f64,
) -> Option<(String, gtk4::Widget)> {
    let mut cursor = window.pick(x, y, gtk4::PickFlags::DEFAULT);
    while let Some(widget) = cursor {
        if let Some(found) = live.cards.iter().find(|(_, card)| *card == widget) {
            return Some(found.clone());
        }
        cursor = widget.parent();
    }
    None
}

fn decide_request(
    guard: &guard::RequestGuard,
    id: &str,
    action: model::ButtonAction,
    now: Instant,
) -> Option<&'static str> {
    let decision = match action {
        model::ButtonAction::Approve => "approve",
        model::ButtonAction::Deny => "deny",
        model::ButtonAction::Always => "always",
        model::ButtonAction::Open | model::ButtonAction::Dismiss => return None,
    };
    if matches!(
        action,
        model::ButtonAction::Approve | model::ButtonAction::Always
    ) && !guard.approval_allowed(id, now)
    {
        return None;
    }
    Some(decision)
}

fn release_decision(
    press: &ArmedClick,
    release_target: Option<&ClickTarget>,
    release_card: Option<guard::CardRect>,
    release_scroll_moves: u64,
    guard: &guard::RequestGuard,
    now: Instant,
) -> Option<&'static str> {
    let target = release_target?;
    if target.id != press.id || target.action != press.action {
        return None;
    }
    if matches!(
        press.action,
        model::ButtonAction::Approve | model::ButtonAction::Always
    ) {
        if press.card.is_none() || press.card != release_card {
            return None;
        }
        if press.card_version.is_none() || press.card_version != guard.version(&press.id) {
            return None;
        }
        if press.scroll_moves != release_scroll_moves {
            return None;
        }
    }
    if !press.allowed_at_press {
        return None;
    }
    decide_request(guard, &press.id, press.action, now)
}

/// CSS class of the card that Enter and Esc act on.
const SELECTED_CLASS: &str = "selected";

/// Marks the selected card on screen and unmarks the others.
fn mark_selected(live: &LiveCards, selected: Option<&str>) {
    for (id, card) in &live.cards {
        if Some(id.as_str()) == selected {
            card.add_css_class(SELECTED_CLASS);
        } else {
            card.remove_css_class(SELECTED_CLASS);
        }
    }
}

/// A button that can be found again after the tree is rebuilt.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FocusKey {
    Request(String, model::ButtonAction),
    /// Header and session buttons, by widget name.
    Control(String),
}

/// What held the keyboard focus before the tree was replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FocusBefore {
    CardOrNothing,
    /// A control; `None` for one that cannot be found again.
    Control(Option<FocusKey>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FocusDestination {
    SelectedCard,
    Same(FocusKey),
    /// Nothing is focused and the selection is dropped.
    Nowhere,
}

/// Where focus goes in the rebuilt tree, which holds the buttons `available`.
/// A focused control never hands its focus to anything else.
fn focus_destination(before: &FocusBefore, available: &[FocusKey]) -> FocusDestination {
    match before {
        FocusBefore::CardOrNothing => FocusDestination::SelectedCard,
        FocusBefore::Control(Some(key)) if available.contains(key) => {
            FocusDestination::Same(key.clone())
        }
        FocusBefore::Control(_) => FocusDestination::Nowhere,
    }
}

/// Reads the focus of `window` against the tree still on screen.
fn focus_before(window: &gtk4::Window, live: &LiveCards) -> FocusBefore {
    let Some(focused) = gtk4::prelude::GtkWindowExt::focus(window) else {
        return FocusBefore::CardOrNothing;
    };
    if live.cards.iter().any(|(_, card)| *card == focused) {
        return FocusBefore::CardOrNothing;
    }
    if let Some(target) = live.buttons.get(&(focused.as_ptr() as usize)) {
        let key = FocusKey::Request(target.id.clone(), target.action);
        return FocusBefore::Control(Some(key));
    }
    let name = focused.widget_name();
    FocusBefore::Control(
        name.starts_with(view::CONTROL_PREFIX)
            .then(|| FocusKey::Control(name.to_string())),
    )
}

/// The buttons under `widget` that carry a control name.
fn named_controls(widget: &gtk4::Widget, found: &mut Vec<(FocusKey, gtk4::Widget)>) {
    let name = widget.widget_name();
    if name.starts_with(view::CONTROL_PREFIX) {
        found.push((FocusKey::Control(name.to_string()), widget.clone()));
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        named_controls(&current, found);
        child = current.next_sibling();
    }
}

/// After the tree was rebuilt, puts focus where `before` says, without
/// scrolling and without activating the window.
fn restore_focus(
    window: &gtk4::Window,
    before: &FocusBefore,
    model: &RefCell<Model>,
    live: &RefCell<LiveCards>,
) {
    let buttons: Vec<(FocusKey, gtk4::Widget)> = {
        let live = live.borrow();
        let mut buttons: Vec<_> = live
            .buttons
            .values()
            .map(|target| {
                let key = FocusKey::Request(target.id.clone(), target.action);
                (key, target.button.clone())
            })
            .collect();
        if let Some(root) = &live.root {
            named_controls(root, &mut buttons);
        }
        buttons
    };
    let available: Vec<FocusKey> = buttons.iter().map(|(key, _)| key.clone()).collect();
    // Read before the grab: focusing a request button selects its request.
    let selected = model.borrow().selected_id();
    match focus_destination(before, &available) {
        FocusDestination::SelectedCard => return restore_selection(model, live),
        FocusDestination::Same(key) => {
            let button = buttons.iter().find(|(found, _)| *found == key);
            if button.is_some_and(|(_, button)| view::grab_focus_without_scroll(button)) {
                let selected =
                    selected.filter(|id| live.borrow().cards.iter().any(|(card, _)| card == id));
                model.borrow_mut().select(selected.clone());
                mark_selected(&live.borrow(), selected.as_deref());
                return;
            }
        }
        FocusDestination::Nowhere => {}
    }
    gtk4::prelude::GtkWindowExt::set_focus(window, None::<&gtk4::Widget>);
    model.borrow_mut().select(None);
    mark_selected(&live.borrow(), None);
}

/// After the tree was rebuilt, gives focus back to the selected card without
/// scrolling and marks it. When that is not possible the selection is dropped.
/// Focus only moves inside this window: the window is never activated.
fn restore_selection(model: &RefCell<Model>, live: &RefCell<LiveCards>) {
    let selected = model.borrow().selected_id();
    let selected = selected.filter(|id| {
        let card = live
            .borrow()
            .cards
            .iter()
            .find(|(card_id, _)| card_id == id)
            .map(|(_, card)| card.clone());
        card.is_some_and(|card| view::grab_focus_without_scroll(&card))
    });
    model.borrow_mut().select(selected.clone());
    mark_selected(&live.borrow(), selected.as_deref());
}

/// Whether the whole of `widget` is inside the visible area of the list.
fn fully_visible(widget: &gtk4::Widget, scroll: &gtk4::ScrolledWindow) -> bool {
    let Some(viewport) = scroll.child() else {
        return false;
    };
    let Some(bounds) = widget.compute_bounds(&viewport) else {
        return false;
    };
    // Half a pixel of slack for fractional allocations.
    bounds.width() > 0.0
        && bounds.height() > 0.0
        && bounds.x() >= -0.5
        && bounds.y() >= -0.5
        && bounds.x() + bounds.width() <= viewport.width() as f32 + 0.5
        && bounds.y() + bounds.height() <= viewport.height() as f32 + 0.5
}

/// Stops the list where it is. A wheel turned past an end leaves the scrolled
/// window decelerating there, and each of its frames would take the list back
/// from where it is put next.
fn stop_scrolling(scroll: &gtk4::ScrolledWindow) {
    if scroll.is_kinetic_scrolling() {
        // Turning kinetic scrolling off cancels the deceleration in progress.
        scroll.set_kinetic_scrolling(false);
        scroll.set_kinetic_scrolling(true);
    }
}

/// Puts the card of request `id` on screen: whole when it fits, otherwise with
/// its top at the top. The position is read inside the list content, so a scroll
/// that is not on screen yet does not change the answer.
fn show_card(id: &str, live: &RefCell<LiveCards>, scroll: &gtk4::ScrolledWindow) {
    // Even a card already on screen must not be taken off it afterwards.
    stop_scrolling(scroll);
    let (root, card) = {
        let live = live.borrow();
        let card = live.cards.iter().find(|(card_id, _)| card_id == id);
        let (Some(root), Some((_, card))) = (live.root.clone(), card) else {
            return;
        };
        (root, card.clone())
    };
    let (Some(bounds), Some(outer)) = (card.compute_bounds(&root), root.compute_bounds(&root))
    else {
        return;
    };
    let adjustment = scroll.vadjustment();
    // The bounds start inside the padding of the root; `outer` says where its
    // edge is from there.
    let top = f64::from(bounds.y() - outer.y()) + f64::from(root.margin_top());
    let bottom = top + f64::from(bounds.height());
    let (value, page) = (adjustment.value(), adjustment.page_size());
    if top < value || bottom - top > page {
        adjustment.set_value(top.floor());
    } else if bottom > value + page {
        adjustment.set_value((bottom - page).ceil());
    }
}

/// The permission card that `widget` is in.
fn card_of(widget: &gtk4::Widget) -> Option<gtk4::Widget> {
    let mut cursor = widget.parent();
    while let Some(current) = cursor {
        if current.has_css_class("request-card") {
            return Some(current);
        }
        cursor = current.parent();
    }
    None
}

/// Scrolls the list just enough to show the button `widget` together with the
/// band of its card, where the signal is, when both fit; otherwise the button.
fn scroll_to(widget: &gtk4::Widget, scroll: &gtk4::ScrolledWindow) {
    let Some(viewport) = scroll.child() else {
        return;
    };
    let Some(bounds) = widget.compute_bounds(&viewport) else {
        return;
    };
    let adjustment = scroll.vadjustment();
    let bottom = f64::from(bounds.y()) + f64::from(bounds.height());
    let page = f64::from(viewport.height());
    // The band is the top of the card.
    let top = card_of(widget)
        .and_then(|card| card.compute_bounds(&viewport))
        .map(|card| f64::from(card.y()))
        .filter(|card_top| bottom - card_top <= page)
        .unwrap_or_else(|| f64::from(bounds.y()));
    let delta = if top < 0.0 {
        top.floor()
    } else if bottom > page {
        (bottom - page).ceil()
    } else {
        return;
    };
    stop_scrolling(scroll);
    adjustment.set_value(adjustment.value() + delta);
}

/// The keyboard gate of an approval button: `true` when it is wholly on screen.
/// Otherwise the list scrolls to it, every card waits again and nothing may be
/// decided with this key press.
fn keyboard_may_approve(
    button: &gtk4::Widget,
    scroll: &gtk4::ScrolledWindow,
    guard: &RefCell<guard::RequestGuard>,
    now: Instant,
) -> bool {
    if fully_visible(button, scroll) {
        return true;
    }
    scroll_to(button, scroll);
    guard.borrow_mut().restart(now);
    false
}

/// Restarts the approval wait when a redraw left the list scrolled higher than
/// before because its content shrank. Called once the new cards are laid out.
fn restart_if_list_moved(
    before: &Cell<Option<f64>>,
    value: f64,
    guard: &RefCell<guard::RequestGuard>,
    now: Instant,
) {
    if before.take().is_some_and(|before| value < before - 0.5) {
        guard.borrow_mut().restart(now);
    }
}

/// Puts a newly built list in the scrolled window, keeping the scroll position,
/// the keyboard focus and the selected card.
fn replace_list(
    window: &gtk4::Window,
    scroll: &gtk4::ScrolledWindow,
    built: &view::BuiltView,
    model: &RefCell<Model>,
    guard: &RefCell<guard::RequestGuard>,
    live: &RefCell<LiveCards>,
    scroll_before_redraw: &Cell<Option<f64>>,
) {
    let saved_scroll = scroll.vadjustment().value();
    let focused = focus_before(window, &live.borrow());
    guard.borrow_mut().begin_paint(
        built.requests.iter().map(|request| request.id.as_str()),
        Instant::now(),
    );
    {
        let mut live = live.borrow_mut();
        live.root = Some(built.root.clone());
        live.cards = built
            .requests
            .iter()
            .map(|request| (request.id.clone(), request.card.clone()))
            .collect();
        live.buttons.clear();
        live.bands = built
            .requests
            .iter()
            .map(|request| (request.id.clone(), request.band.clone()))
            .collect();
        let gone = live
            .signal
            .as_ref()
            .is_some_and(|signal| !live.cards.iter().any(|(id, _)| *id == signal.id));
        if gone {
            drop_signal(&mut live);
        }
        paint_signal(&live);
        for request in &built.requests {
            for (action, button) in &request.buttons {
                live.buttons.insert(
                    button.as_ptr() as usize,
                    ActionTarget {
                        id: request.id.clone(),
                        action: *action,
                        button: button.clone().upcast(),
                    },
                );
            }
        }
    }
    // Clearing focus before replacing the tree keeps the header button from
    // taking focus again (and scrolling the list back to it).
    gtk4::prelude::GtkWindowExt::set_focus(window, None::<&gtk4::Widget>);
    scroll.set_child(Some(&built.root));
    let adjustment = scroll.vadjustment();
    if adjustment.page_size() > 0.0 {
        let lower = adjustment.lower();
        let upper = (adjustment.upper() - adjustment.page_size()).max(lower);
        adjustment.set_value(saved_scroll.clamp(lower, upper));
    }
    // The layout that may still clamp this has not run yet; two redraws before
    // it keep the older, higher position.
    let before = scroll_before_redraw.get().unwrap_or(saved_scroll);
    scroll_before_redraw.set(Some(before.max(saved_scroll)));
    restore_focus(window, &focused, model, live);
}

/// Measures every card for the guard. `false` while some card has no layout
/// yet; once all have one, a list that moved in the last redraw is noticed.
fn observe_cards(
    live: &RefCell<LiveCards>,
    guard: &RefCell<guard::RequestGuard>,
    scroll_before_redraw: &Cell<Option<f64>>,
    scroll_value: f64,
    now: Instant,
) -> bool {
    let (root, cards) = {
        let live = live.borrow();
        let Some(root) = live.root.clone() else {
            return true;
        };
        (root, live.cards.clone())
    };
    let mut all_settled = true;
    for (id, card) in cards {
        if let Some(rect) = card_bounds(&card, &root) {
            guard.borrow_mut().observe(&id, rect, now);
        } else {
            all_settled = false;
        }
    }
    if all_settled {
        restart_if_list_moved(scroll_before_redraw, scroll_value, guard, now);
    }
    all_settled
}

fn approve_button(live: &RefCell<LiveCards>, id: &str) -> Option<gtk4::Widget> {
    live.borrow()
        .buttons
        .values()
        .find(|target| target.id == id && target.action == model::ButtonAction::Approve)
        .map(|target| target.button.clone())
}

/// Whether Enter may approve request `id` now: its Approve button wholly on
/// screen, this key press new and the wait over. A button off screen is
/// scrolled to instead.
fn enter_may_approve(
    id: &str,
    live: &RefCell<LiveCards>,
    scroll: &gtk4::ScrolledWindow,
    guard: &RefCell<guard::RequestGuard>,
    new_press: bool,
    now: Instant,
) -> bool {
    let Some(button) = approve_button(live, id) else {
        return false;
    };
    if !new_press {
        return false;
    }
    if !keyboard_may_approve(&button, scroll, guard, now) {
        return false;
    }
    decide_request(&guard.borrow(), id, model::ButtonAction::Approve, now).is_some()
}

/// Applies one stream event. A snapshot also empties the guard, so a request
/// that comes back with the same id starts its wait over.
fn apply_event(
    model: &RefCell<Model>,
    guard: &RefCell<guard::RequestGuard>,
    event: sentinel::protocol::StreamEvent,
) {
    if matches!(event, sentinel::protocol::StreamEvent::Snapshot(_)) {
        guard.borrow_mut().clear();
    }
    model.borrow_mut().apply(event);
}

/// Keys that activate a focused button.
fn is_activation_key(key: gtk4::gdk::Key) -> bool {
    matches!(
        key.name().as_deref(),
        Some("Return") | Some("KP_Enter") | Some("ISO_Enter") | Some("space") | Some("KP_Space")
    )
}

/// Hardware codes of the keys that may approve, as the display maps them.
fn activation_codes(display: &gtk4::gdk::Display) -> Vec<u32> {
    use gtk4::gdk::Key as Gdk;
    [
        Gdk::Return,
        Gdk::KP_Enter,
        Gdk::ISO_Enter,
        Gdk::space,
        Gdk::KP_Space,
    ]
    .into_iter()
    .filter_map(|key| display.map_keyval(key))
    .flatten()
    .map(|mapped| mapped.keycode())
    .collect()
}

/// What the two key handlers of the window act on.
struct Keyboard {
    window: gtk4::Window,
    model: Rc<RefCell<Model>>,
    live: Rc<RefCell<LiveCards>>,
    scroll: gtk4::ScrolledWindow,
    guard: Rc<RefCell<guard::RequestGuard>>,
    held: Rc<RefCell<guard::HeldKeys>>,
    /// What the current press of an activation key is.
    press: Cell<guard::Press>,
    collapsed: Rc<Cell<bool>>,
    sample_cards: Rc<dyn Fn() -> bool>,
    /// Sends what a key decided.
    act: Box<dyn Fn(Action)>,
}

impl Keyboard {
    /// The capture phase: Enter or space on a focused button.
    fn button_key(&self, key: gtk4::gdk::Key, code: u32, now: Instant) -> gtk4::glib::Propagation {
        if !is_activation_key(key) {
            return gtk4::glib::Propagation::Proceed;
        }
        let press = self.held.borrow_mut().press(code);
        self.press.set(press);
        let Some(focused) = gtk4::prelude::GtkWindowExt::focus(&self.window) else {
            return gtk4::glib::Propagation::Proceed;
        };
        let approval = self
            .live
            .borrow()
            .buttons
            .get(&(focused.as_ptr() as usize))
            .filter(|target| {
                matches!(
                    target.action,
                    model::ButtonAction::Approve | model::ButtonAction::Always
                )
            })
            .map(|target| (target.id.clone(), target.action));
        let Some((id, action)) = approval else {
            return gtk4::glib::Propagation::Proceed;
        };
        if press != guard::Press::New {
            if press == guard::Press::Presumed {
                show_signal(&self.live, &id);
            }
            return gtk4::glib::Propagation::Stop;
        }
        (self.sample_cards)();
        // The button clicks a moment after the press, so the wait has to be
        // over already at the press.
        let visible = keyboard_may_approve(&focused, &self.scroll, &self.guard, now);
        let settled = self.held.borrow().settled(now);
        // Not visible: this press only scrolled the list to the button.
        if !visible || !settled {
            show_signal(&self.live, &id);
        }
        if !visible || !settled || decide_request(&self.guard.borrow(), &id, action, now).is_none()
        {
            return gtk4::glib::Propagation::Stop;
        }
        gtk4::glib::Propagation::Proceed
    }

    /// The bubble phase: the keys that act on the selected card.
    fn window_key(&self, key: gtk4::gdk::Key, now: Instant) -> gtk4::glib::Propagation {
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
        let expanded = !self.collapsed.get();
        (self.sample_cards)();
        let before = self.model.borrow().selected_id();
        let action = self
            .model
            .borrow_mut()
            .key_with_expanded(mapped, SystemTime::now(), expanded);
        if let Some(action) = action {
            if let Action::Approve(id) = &action {
                let press = self.press.get();
                // A new press on an off screen button only scrolls the list.
                let scrolls = press == guard::Press::New
                    && approve_button(&self.live, id)
                        .is_some_and(|button| !fully_visible(&button, &self.scroll));
                // Scrolls to an off screen button even inside the focus wait.
                let may = enter_may_approve(
                    id,
                    &self.live,
                    &self.scroll,
                    &self.guard,
                    press == guard::Press::New,
                    now,
                );
                let settled = self.held.borrow().settled(now);
                if !may || !settled {
                    if scrolls
                        || press == guard::Press::Presumed
                        || (press == guard::Press::New && !settled)
                    {
                        show_signal(&self.live, id);
                    }
                    return gtk4::glib::Propagation::Stop;
                }
            }
            // A selection is shown below, with the other effects of the arrows.
            if !matches!(action, Action::Select(_)) {
                if let Action::Approve(id) | Action::Deny(id) = &action {
                    clear_signal(&self.live, id);
                }
                (self.act)(action);
            }
        }
        if matches!(mapped, Key::Up | Key::Down) && expanded {
            self.show_selection(before);
        }
        // A selection the model dropped loses its mark with it.
        let selected = self.model.borrow().selected_id();
        mark_selected(&self.live.borrow(), selected.as_deref());
        gtk4::glib::Propagation::Stop
    }

    /// After an arrow: the selected card on screen, or the first request when
    /// none was selected. `before` is the selection the arrow started from.
    fn show_selection(&self, before: Option<String>) {
        let selected = self
            .model
            .borrow()
            .selected_id()
            .or_else(|| self.model.borrow().first_request(SystemTime::now()));
        let Some(id) = selected else {
            return;
        };
        // At an end of the list the selection stays, and so does the focus.
        if before.as_ref() != Some(&id) {
            self.model.borrow_mut().select(Some(id.clone()));
            let card = {
                let live = self.live.borrow();
                mark_selected(&live, Some(&id));
                live.cards
                    .iter()
                    .find(|(card_id, _)| *card_id == id)
                    .map(|(_, card)| card.clone())
            };
            if let Some(card) = card {
                view::grab_focus_without_scroll(&card);
            }
        }
        show_card(&id, &self.live, &self.scroll);
    }
}

pub fn run(renderer: WidgetRenderer) {
    let app = libadwaita::Application::builder()
        .application_id("com.sentinel.Widget")
        // One window, one widget: without this a second launch re-runs
        // `activate` in the same process and builds a second window on top of
        // the first, each with its own `pinned` cell writing `_NET_WM_STATE`.
        // The visible window then disagrees with `widget.json`.
        .flags(gtk4::gio::ApplicationFlags::FLAGS_NONE)
        .build();
    app.connect_activate(move |app| build(app, renderer));
    app.run();
}

fn build(app: &libadwaita::Application, renderer: WidgetRenderer) {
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
    // The expanded size the owner chose, kept as it was last seen so a redraw
    // does not resize the window under his hands (AJU-06, AJU-07).
    let expanded_size = Rc::new(Cell::new(geometry::clamp_size(
        persist::load_size(&paths),
        workarea_for((placement.x, placement.y)),
    )));
    // The mode the window was last resized for; `None` before the first paint.
    let last_mode = Rc::new(Cell::new(None::<bool>));
    // The pill size the window was last sized for, so a redraw that does not
    // change the pill does not touch the window either.
    let last_pill = Rc::new(Cell::new(None::<(i32, i32)>));
    // The pending size save: a change starts a 500 ms wait, and the last change
    // before it fires wins (AJU-07 AC 8). Kept as one slot so there is never
    // more than one save waiting.
    let size_pending: Rc<RefCell<Option<gtk4::glib::SourceId>>> = Rc::new(RefCell::new(None));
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
    // The palette lives in a second provider above the stylesheet, so a theme
    // switch swaps only the colours (V3-01).
    let theme_css = gtk4::CssProvider::new();
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &theme_css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    // `gtk-enable-animations` decides whether a new request pulses (V3NF-03).
    // Technique A needs no timer of ours: GTK runs the three keyframe cycles and
    // stops by itself, so nothing is left scheduled after the third pulse.
    let animations = Rc::new(Cell::new(animations_enabled()));
    let (replies_tx, replies_rx) = mpsc::channel::<(String, api::Outcome)>();
    let replies_rx = Rc::new(RefCell::new(replies_rx));
    let origin = Rc::new(Cell::new((placement.x, placement.y)));
    // The log goes to a file, not stderr: `sentinel install` opens the widget with
    // stdio on /dev/null, and where the autostart's stderr goes depends on the
    // desktop, so a stderr log could lose exactly the failures that matter (AD-037).
    let log = Log::new(&paths);
    log.write(&format!(
        "widget: started pid={} pinned={} collapsed={}",
        std::process::id(),
        placement.pinned,
        placement.collapsed
    ));
    // A palette that does not parse leaves the system theme in place; the log
    // is where that shows (design.md, Error Handling).
    {
        let log = log.clone();
        theme_css.connect_parsing_error(move |_, section, error| {
            log.write(&format!(
                "widget: palette css error at line {}: {error}",
                section.start_location().lines() + 1
            ));
        });
    }
    apply_theme(&theme_css, libadwaita::StyleManager::default().is_dark());
    let x11 = Rc::new(X11::new(log.clone()));

    let window = libadwaita::ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .default_width(if placement.collapsed {
            157
        } else {
            expanded_size.get().width
        })
        .default_height(if placement.collapsed {
            34
        } else {
            expanded_size.get().height
        })
        .title("Sentinel")
        .build();
    window.set_resizable(geometry::resizable(placement.pinned, placement.collapsed));
    view::apply_window_icon(&window);
    env::log_renderer_on_map(&window, renderer);
    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    body.set_vexpand(true);
    // No `GtkWindowHandle` wraps the body: a handle takes the press for its
    // whole width, which swallowed clicks meant for the header buttons. The
    // header itself provides a handle for the empty gap between its widgets.
    window.set_content(Some(&body));
    let scroll = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    scroll.add_css_class("sentinel-scroll");
    let guard = Rc::new(RefCell::new(guard::RequestGuard::new()));
    let live = Rc::new(RefCell::new(LiveCards::default()));
    let armed = Rc::new(RefCell::new(None::<ArmedClick>));
    let scroll_activity = Rc::new(Cell::new(0u64));
    // Scroll position held by the last redraw, until its layout is checked.
    let scroll_before_redraw = Rc::new(Cell::new(None::<f64>));
    let sample_cards: Rc<dyn Fn() -> bool> = Rc::new({
        let guard = Rc::clone(&guard);
        let live = Rc::clone(&live);
        let adjustment = scroll.vadjustment();
        let before = Rc::clone(&scroll_before_redraw);
        move || observe_cards(&live, &guard, &before, adjustment.value(), Instant::now())
    });
    {
        let activity = Rc::clone(&scroll_activity);
        scroll.vadjustment().connect_value_changed(move |_| {
            activity.set(activity.get().wrapping_add(1));
        });
    }
    {
        let sample_cards = Rc::clone(&sample_cards);
        scroll.vadjustment().connect_changed(move |_| {
            let sample_cards = Rc::clone(&sample_cards);
            gtk4::glib::idle_add_local_once(move || {
                let _ = sample_cards();
            });
        });
    }
    let dispatch_request: RequestDecision = Rc::new({
        let paths = paths.clone();
        let cfg = cfg.clone();
        let replies_tx = replies_tx.clone();
        let guard = Rc::clone(&guard);
        let sample_cards = Rc::clone(&sample_cards);
        let live = Rc::clone(&live);
        move |id, action| {
            sample_cards();
            let decision = decide_request(&guard.borrow(), id, action, Instant::now());
            if let Some(decision) = decision {
                clear_signal(&live, id);
                send_decision(&paths, &cfg, &replies_tx, id.to_string(), decision);
            }
        }
    });

    // Dragging an edge changes the size; write it once the drag stops, and
    // never while collapsed, where the size belongs to the pill (AJU-07 AC 13).
    for watch in 0..2 {
        let window_for_watch = window.clone();
        let paths = paths.clone();
        let collapsed_now = Rc::clone(&collapsed);
        let pinned_now = Rc::clone(&pinned);
        let origin_now = Rc::clone(&origin);
        let x11_now = Rc::clone(&x11);
        let expanded_size_for_watch = Rc::clone(&expanded_size);
        let size_pending_for_watch = Rc::clone(&size_pending);
        let log_for_watch = log.clone();
        let store = move || {
            if collapsed_now.get() {
                return;
            }
            // `width()`/`height()` are the content size, without the window's
            // own CSS inset; `set_default_size`, which restores the size, counts
            // that inset. Saving the content size made the window shrink by
            // 10 px per cycle (`geometry::WINDOW_INSET`, 5 px a side).
            let (width, height) = window_for_watch.default_size();
            let size = geometry::Size { width, height };
            if size.width <= 0 || size.height <= 0 {
                return;
            }
            // The window the owner drags is the chosen size from now on, so a
            // later expand returns to it (AJU-07 AC 7).
            expanded_size_for_watch.set(size);
            if let Some(source) = size_pending_for_watch.borrow_mut().take() {
                source.remove();
            }
            let window = window_for_watch.clone();
            let paths = paths.clone();
            let origin = Rc::clone(&origin_now);
            let x11 = Rc::clone(&x11_now);
            let pinned = Rc::clone(&pinned_now);
            let still_expanded = Rc::clone(&collapsed_now);
            let log = log_for_watch.clone();
            let slot = Rc::clone(&size_pending_for_watch);
            let source =
                gtk4::glib::timeout_add_local_once(Duration::from_millis(500), move || {
                    slot.borrow_mut().take();
                    // Collapsed in the meantime: the size now belongs to the
                    // pill and must not become the saved one (AJU-07 AC 13).
                    if still_expanded.get() {
                        return;
                    }
                    // Dragging the left or top edge moves the window too, so
                    // the position goes with the size (design.md).
                    let (x, y) = current_origin(&x11, &window).unwrap_or(origin.get());
                    origin.set((x, y));
                    let _ = persist::save(
                        &paths,
                        &persist::Placement {
                            x,
                            y,
                            collapsed: false,
                            pinned: pinned.get(),
                        },
                    );
                    let (width, height) = window.default_size();
                    let size = geometry::Size { width, height };
                    if let Err(err) = persist::save_size(&paths, &size) {
                        // stderr is /dev/null when the autostart opens the
                        // widget, so the log file is where this must go.
                        log.write(&format!("widget: could not save the size: {err}"));
                    }
                });
            *size_pending_for_watch.borrow_mut() = Some(source);
        };
        if watch == 0 {
            window.connect_default_width_notify(move |_| store());
        } else {
            window.connect_default_height_notify(move |_| store());
        }
    }

    // Writes a size that is still waiting for its 500 ms, used when the widget
    // collapses or closes before the timer fires (T13, design.md). The timer is
    // cancelled: the value it would write is the one being written now.
    let flush_size: Rc<dyn Fn()> = Rc::new({
        let window = window.clone();
        let paths = paths.clone();
        let origin = Rc::clone(&origin);
        let x11 = Rc::clone(&x11);
        let pinned = Rc::clone(&pinned);
        let slot = Rc::clone(&size_pending);
        let log = log.clone();
        move || {
            // Nothing pending means no resize is waiting to be saved.
            let Some(source) = slot.borrow_mut().take() else {
                return;
            };
            // The pending timer goes: this write replaces it.
            source.remove();
            let (width, height) = window.default_size();
            if width <= 0 || height <= 0 {
                return;
            }
            let (x, y) = current_origin(&x11, &window).unwrap_or(origin.get());
            origin.set((x, y));
            let _ = persist::save(
                &paths,
                &persist::Placement {
                    x,
                    y,
                    collapsed: false,
                    pinned: pinned.get(),
                },
            );
            let size = geometry::Size { width, height };
            if let Err(err) = persist::save_size(&paths, &size) {
                log.write(&format!("widget: could not save the size: {err}"));
            }
        }
    });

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
        let x11 = Rc::clone(&x11);
        let log = log.clone();
        let expanded_size = Rc::clone(&expanded_size);
        let last_mode = Rc::clone(&last_mode);
        let last_pill = Rc::clone(&last_pill);
        let flush_size = Rc::clone(&flush_size);
        let animations = Rc::clone(&animations);
        let scroll = scroll.clone();
        let guard_state = Rc::clone(&guard);
        let live = Rc::clone(&live);
        let sample_cards = Rc::clone(&sample_cards);
        let dispatch_request = Rc::clone(&dispatch_request);
        let scroll_before_redraw = Rc::clone(&scroll_before_redraw);
        // The source of the once a minute redraw of the time in state, while
        // there is one to show (ORINF-02).
        let clock: RefCell<Option<gtk4::glib::SourceId>> = RefCell::new(None);
        Rc::new(move || {
            // The `Ref` from `borrow` lasts the whole statement. Drop it before
            // `paint`, which borrows the model again to mark requests seen.
            let view = model.borrow().view_with(
                SystemTime::now(),
                !down.get(),
                pinned.get(),
                animations.get(),
            );
            paint(
                &body,
                &window,
                &scroll,
                &view,
                &collapsed,
                &pinned,
                &origin,
                &paths,
                &cfg,
                &model,
                &refresh,
                &replies_tx,
                &x11,
                &log,
                &expanded_size,
                &last_mode,
                &last_pill,
                &flush_size,
                &guard_state,
                &live,
                &sample_cards,
                &dispatch_request,
                &scroll_before_redraw,
            );
            // Read after the paint: the mode may just have changed. A tick asks
            // for a redraw through the same flag every other change uses.
            sync_clock(
                &clock,
                model::clock_interval(!collapsed.get(), view.sessions.len()),
                {
                    let refresh = Rc::clone(&refresh);
                    let log = log.clone();
                    move || {
                        log.write("widget: clock tick");
                        refresh.set(true);
                    }
                },
            );
        })
    };
    redraw();

    // A light/dark switch rebuilds the theme colours the code block resolved on
    // `map`; repainting the tree applies them again right away.
    {
        let redraw = Rc::clone(&redraw);
        let theme_css = theme_css.clone();
        libadwaita::StyleManager::default().connect_dark_notify(move |manager| {
            apply_theme(&theme_css, manager.is_dark());
            redraw();
        });
    }
    // Turning the system animations on or off repaints, so the pulse in progress
    // appears or goes away right away.
    if let Some(settings) = gtk4::Settings::default() {
        let redraw = Rc::clone(&redraw);
        let animations = Rc::clone(&animations);
        settings.connect_gtk_enable_animations_notify(move |_| {
            animations.set(animations_enabled());
            redraw();
        });
    }

    // Only a new press of Enter or space may approve: auto-repeat, and a key
    // that was already down when the wait ended, decide nothing. The keyboard
    // also waits after the window gains focus.
    let held_keys = Rc::new(RefCell::new(guard::HeldKeys::default()));
    let keyboard = Rc::new(Keyboard {
        window: window.clone().upcast(),
        model: Rc::clone(&model),
        live: Rc::clone(&live),
        scroll: scroll.clone(),
        guard: Rc::clone(&guard),
        held: Rc::clone(&held_keys),
        press: Cell::new(guard::Press::Repeat),
        collapsed: Rc::clone(&collapsed),
        sample_cards: Rc::clone(&sample_cards),
        act: Box::new({
            let paths = paths.clone();
            let cfg = cfg.clone();
            let replies_tx = replies_tx.clone();
            move |action| act(&paths, &cfg, &replies_tx, action)
        }),
    });
    // A focused button activates on Enter or space before the window sees the
    // key, so approvals are filtered on the way down.
    let button_keys = gtk4::EventControllerKey::new();
    button_keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let pressed = Rc::clone(&keyboard);
        button_keys.connect_key_pressed(move |_, key, code, _| {
            pressed.button_key(key, code, Instant::now())
        });
        let released = Rc::clone(&held_keys);
        button_keys.connect_key_released(move |_, _, code, _| {
            released.borrow_mut().release(code);
        });
    }
    window.add_controller(button_keys);
    // Coming back to the window: the keys already down belong to whoever had
    // focus. A plain X11 session can be asked which they are; otherwise all of
    // them count as down until released.
    window.connect_is_active_notify({
        let held_keys = Rc::clone(&held_keys);
        let x11 = Rc::clone(&x11);
        move |window| {
            if !window.is_active() {
                return;
            }
            let codes = activation_codes(&gtk4::prelude::WidgetExt::display(window));
            let session = std::env::var("XDG_SESSION_TYPE").ok();
            let wayland = std::env::var_os("WAYLAND_DISPLAY");
            let wayland = wayland.as_deref().map(|name| name.to_string_lossy());
            let down = guard::may_query_keyboard(session.as_deref(), wayland.as_deref())
                .then(|| x11_xid(window).and_then(|_| x11.keys_down(&codes)))
                .flatten();
            held_keys
                .borrow_mut()
                .gain_focus(&codes, down, Instant::now());
        }
    });

    let keys = gtk4::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, _| keyboard.window_key(key, Instant::now()));
    window.add_controller(keys);

    // A pointer press on a permission action is bound to the request under the
    // pointer at that moment. On release the hit-test is redone against the
    // current layout: the action only runs on the same request and button, and
    // Approve/Always also require the card rectangle and scroll to be unchanged.
    // Keyboard activation still goes through the button's own `clicked` handler.
    {
        let window_for_click = window.clone();
        let window_for_release = window.clone();
        let live_press = Rc::clone(&live);
        let live_release = Rc::clone(&live);
        let armed_press = Rc::clone(&armed);
        let armed_release = Rc::clone(&armed);
        let model = Rc::clone(&model);
        let dispatch_request = Rc::clone(&dispatch_request);
        let sample_cards = Rc::clone(&sample_cards);
        let sample_cards_release = Rc::clone(&sample_cards);
        let guard = Rc::clone(&guard);
        let guard_release = Rc::clone(&guard);
        let scroll_press = Rc::clone(&scroll_activity);
        let scroll_release = Rc::clone(&scroll_activity);
        let clicks = gtk4::GestureClick::new();
        clicks.set_propagation_phase(gtk4::PropagationPhase::Capture);
        clicks.connect_pressed(move |gesture, _, x, y| {
            if gesture.current_button() != 1 {
                return;
            }
            *armed_press.borrow_mut() = None;
            let target = {
                let live = live_press.borrow();
                hit_target(&window_for_click, &live, x, y)
            };
            let Some(target) = target else {
                // A press on the card body selects it. The card's own gesture
                // can miss it when the list was just rebuilt under a pointer
                // that has not moved.
                let found = hit_card(window_for_click.upcast_ref(), &live_press.borrow(), x, y);
                if let Some((id, card)) = found {
                    view::grab_focus_without_scroll(&card);
                    model.borrow_mut().select(Some(id.clone()));
                    mark_selected(&live_press.borrow(), Some(&id));
                }
                return;
            };
            let card = live_press
                .borrow()
                .cards
                .iter()
                .find(|(id, _)| id == &target.id)
                .map(|(_, card)| card.clone());
            // Focus first, without scrolling the card away from the pointer.
            if let Some(card) = &card {
                view::grab_focus_without_scroll(card);
            }
            model.borrow_mut().select(Some(target.id.clone()));
            mark_selected(&live_press.borrow(), Some(&target.id));
            // Reference geometry and scroll are taken after the focus change.
            sample_cards();
            let (allowed_at_press, card_version) = {
                let guard = guard.borrow();
                (
                    decide_request(&guard, &target.id, target.action, Instant::now()).is_some(),
                    guard.version(&target.id),
                )
            };
            let card_rect = {
                let live = live_press.borrow();
                live_card_rect(&live, &target.id)
            };
            *armed_press.borrow_mut() = Some(ArmedClick {
                id: target.id,
                action: target.action,
                card: card_rect,
                card_version,
                scroll_moves: scroll_press.get(),
                allowed_at_press,
            });
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        });
        clicks.connect_released(move |gesture, _, x, y| {
            if gesture.current_button() != 1 {
                return;
            }
            let armed = armed_release.borrow_mut().take();
            let Some(armed) = armed else {
                return;
            };
            sample_cards_release();
            let (target, card) = {
                let live = live_release.borrow();
                (
                    hit_target(&window_for_release, &live, x, y),
                    live_card_rect(&live, &armed.id),
                )
            };
            let decision = release_decision(
                &armed,
                target.as_ref(),
                card,
                scroll_release.get(),
                &guard_release.borrow(),
                Instant::now(),
            );
            if decision.is_some() {
                dispatch_request(&armed.id, armed.action);
            }
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        });
        window.add_controller(clicks);
    }

    // Resizing from the edges (AJU-06). The window is undecorated, so there is
    // no system border to grab: a press that starts in the 8 px margin around
    // the content asks the compositor to begin an interactive resize, and the
    // gesture only claims that press, so no button loses its click (C36).
    // With the pin on, or collapsed, `resizable` is false and the gesture does
    // nothing, which is what AJU-06 AC 2 and 3 ask for.
    {
        let window_for_gesture = window.clone();
        let pinned = Rc::clone(&pinned);
        let collapsed = Rc::clone(&collapsed);
        let gesture = gtk4::GestureClick::new();
        gesture.set_propagation_phase(gtk4::PropagationPhase::Capture);
        gesture.connect_pressed(move |gesture, _, x, y| {
            if !geometry::resizable(pinned.get(), collapsed.get()) {
                return;
            }
            let (w, h) = (
                f64::from(window_for_gesture.width()),
                f64::from(window_for_gesture.height()),
            );
            let Some(edge) = geometry::edge_at(w, h, x, y) else {
                return;
            };
            let time = gesture
                .current_event()
                .map(|event| event.time())
                .unwrap_or_default();
            let button = gesture.current_button() as i32;
            let device = gesture.current_event().and_then(|event| event.device());
            if let Some(toplevel) = window_for_gesture
                .surface()
                .and_then(|surface| surface.downcast::<gtk4::gdk::Toplevel>().ok())
            {
                toplevel.begin_resize(edge, device.as_ref(), button, x, y, time);
                // The press belongs to the resize, not to a button under it.
                gesture.set_state(gtk4::EventSequenceState::Claimed);
            }
        });
        window.add_controller(gesture);
    }

    // Set once the window manager has taken the window over: from then on the
    // pin is honoured and the saved position can stick.
    let managed = Rc::new(Cell::new(false));
    // The property selection goes in at realize, before the map is sent: a
    // `PropertyNotify` for a property we did not select never arrives, and the
    // first one that matters is the window manager writing `WM_STATE`.
    window.connect_realize({
        let x11 = Rc::clone(&x11);
        let log = log.clone();
        move |window| {
            let Some(xid) = x11_xid(window) else {
                log.write("pin: the window was realized without an X11 id; no state watch");
                return;
            };
            if !x11.watch_state(xid) {
                log.write(&format!("pin: could not watch _NET_WM_STATE on {xid:#x}"));
            }
        }
    });

    window.connect_map({
        let window = window.clone();
        let origin = Rc::clone(&origin);
        let pinned = Rc::clone(&pinned);
        let x11 = Rc::clone(&x11);
        let log = log.clone();
        let managed = Rc::clone(&managed);
        move |_| {
            let Some(xid) = x11_xid(&window) else {
                log.write("pin: the window is mapped but has no X11 id; the pin was not sent");
                return;
            };
            // The selection normally exists already (realize); this is the
            // belt-and-braces for a map that happened without a realize.
            x11.watch_state(xid);
            // The pin may only go out once the window manager has taken the
            // window over (ICCCM `WM_STATE`); before that it ignores the
            // request. A window that is already managed (a remap) is settled
            // here, because no new `WM_STATE` notification is coming.
            if x11::may_send_pin(x11.is_managed(xid)) {
                settle(&x11, &log, &origin, &managed, xid);
            } else {
                x11.note_unmanaged(xid);
            }
            apply_pin(&x11, &log, xid, pinned.get());
        }
    });
    // Once the window manager has taken the window over, the pin is honoured
    // and the saved position can finally be applied: a `place` sent before that
    // is dropped. Both are done here, once, on the `WM_STATE` notification.
    x11.on_state_changed(Rc::new({
        let window = window.clone();
        let pinned = Rc::clone(&pinned);
        let x11 = Rc::clone(&x11);
        let log = log.clone();
        let origin = Rc::clone(&origin);
        let managed = Rc::clone(&managed);
        move |changed| {
            let Some(xid) = x11_xid(&window) else {
                return;
            };
            if changed != xid {
                return;
            }
            if !managed.get() {
                // Still not managed: the request would be ignored, and the
                // `WM_STATE` notification that changes that comes back here.
                if !x11::may_send_pin(x11.is_managed(xid)) {
                    return;
                }
                settle(&x11, &log, &origin, &managed, xid);
            }
            apply_pin(&x11, &log, xid, pinned.get());
        }
    }));
    let focus = gtk4::EventControllerFocus::new();
    focus.connect_enter({
        let window = window.clone();
        let pinned = Rc::clone(&pinned);
        let x11 = Rc::clone(&x11);
        let log = log.clone();
        move |_| {
            let Some(xid) = x11_xid(&window) else {
                log.write("pin: focus entered a window with no X11 id");
                return;
            };
            apply_pin(&x11, &log, xid, pinned.get());
        }
    });
    window.add_controller(focus);
    // Mutter rewrites `_NET_WM_STATE` whenever the window changes focus, not
    // only on mouse enter: re-state the pin each time this window becomes
    // active, on or off, so a rewrite cannot leave the two out of step.
    window.connect_is_active_notify({
        let pinned = Rc::clone(&pinned);
        let x11 = Rc::clone(&x11);
        let log = log.clone();
        move |window| {
            if !window.is_active() {
                return;
            }
            let Some(xid) = x11_xid(window) else {
                log.write("pin: the window became active without an X11 id");
                return;
            };
            apply_pin(&x11, &log, xid, pinned.get());
        }
    });
    window.connect_close_request({
        let window = window.clone();
        let paths = paths.clone();
        let collapsed = Rc::clone(&collapsed);
        let pinned = Rc::clone(&pinned);
        let origin = Rc::clone(&origin);
        let x11 = Rc::clone(&x11);
        let flush_size = Rc::clone(&flush_size);
        move |_| {
            // A resize from the last 500 ms would be lost otherwise (T13).
            flush_size();
            let (x, y) = current_origin(&x11, &window).unwrap_or(origin.get());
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

    // The one expiry timeout (AJU-03, AJU-04): armed for the nearest deadline,
    // re-armed after every advance, and cleared while collapsed.
    let expiry_timeout: Rc<RefCell<Option<gtk4::glib::SourceId>>> = Rc::new(RefCell::new(None));
    let redraw_dyn: Rc<dyn Fn()> = Rc::clone(&redraw) as Rc<dyn Fn()>;
    advance_expiry(
        Rc::clone(&model),
        !collapsed.get(),
        Rc::clone(&redraw_dyn),
        Rc::clone(&expiry_timeout),
    );

    let (tx, rx) = mpsc::channel();
    let _connection = sse::connect(paths.clone(), cfg.clone(), tx, |port| {
        portcheck::check(port).unwrap_or(sentinel::portcheck::Ownership::Absent)
    });
    // The connection must live as long as the window.
    let connection = Rc::new(_connection);
    let rx = Rc::new(RefCell::new(rx));
    let (integrations_tx, integrations_rx) = mpsc::channel::<Option<Vec<IntegrationInfo>>>();
    let integrations_rx = Rc::new(RefCell::new(integrations_rx));
    let integrations_in_flight = Rc::new(Cell::new(false));
    let integrations_due = Rc::new(Cell::new(true));
    gtk4::glib::timeout_add_local(Duration::from_millis(50), {
        let _css = css;
        let model = Rc::clone(&model);
        let down = Rc::clone(&down);
        let redraw = Rc::clone(&redraw);
        let connection = Rc::clone(&connection);
        let refresh = Rc::clone(&refresh);
        let replies_rx = Rc::clone(&replies_rx);
        let collapsed = Rc::clone(&collapsed);
        let redraw_dyn = Rc::clone(&redraw_dyn);
        let expiry_timeout = Rc::clone(&expiry_timeout);
        let integrations_rx = Rc::clone(&integrations_rx);
        let integrations_in_flight = Rc::clone(&integrations_in_flight);
        let integrations_due = Rc::clone(&integrations_due);
        let integrations_tx = integrations_tx.clone();
        let paths = paths.clone();
        let cfg = cfg.clone();
        let guard = Rc::clone(&guard);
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
                        if matches!(event, sentinel::protocol::StreamEvent::Snapshot(_)) {
                            integrations_due.set(true);
                        }
                        apply_event(&model, &guard, event);
                    }
                }
            }
            while let Ok(list) = integrations_rx.borrow().try_recv() {
                integrations_in_flight.set(false);
                changed |= apply_integrations_answer(&mut model.borrow_mut(), list);
            }
            if integrations_due.replace(false) && !integrations_in_flight.get() {
                integrations_in_flight.set(true);
                let paths = paths.clone();
                let cfg = cfg.clone();
                let tx = integrations_tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(api::integrations(&paths, &cfg));
                });
            }
            if changed {
                // A stream event may have finished a session, so the count is
                // closed and the next deadline armed before the paint.
                advance_expiry(
                    Rc::clone(&model),
                    !collapsed.get(),
                    Rc::clone(&redraw_dyn),
                    Rc::clone(&expiry_timeout),
                );
            }
            if changed || down.get() != was_down {
                redraw();
            }
            gtk4::glib::ControlFlow::Continue
        }
    });
    // Only asks for the integrations: a list that did not change redraws nothing.
    gtk4::glib::timeout_add_local(Duration::from_secs(30), {
        let integrations_due = Rc::clone(&integrations_due);
        move || {
            integrations_due.set(true);
            gtk4::glib::ControlFlow::Continue
        }
    });

    window.present();
    // GTK focuses the first button of a window it shows. Nobody chose it, so a
    // redraw must not keep it.
    gtk4::prelude::GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>);
}

/// Applies one integrations answer from the 30 s poll: only a changed list
/// asks the widget loop for a redraw (ORINF-02).
fn apply_integrations_answer(model: &mut Model, list: Option<Vec<IntegrationInfo>>) -> bool {
    list.is_some_and(|list| model.set_integrations(list))
}

/// Arms or removes the clock. A clock already running is left alone, so stream
/// events never push its next tick away.
fn sync_clock(
    slot: &RefCell<Option<gtk4::glib::SourceId>>,
    interval: Option<Duration>,
    tick: impl Fn() + 'static,
) {
    let mut slot = slot.borrow_mut();
    match interval {
        Some(interval) if slot.is_none() => {
            *slot = Some(gtk4::glib::timeout_add_local(interval, move || {
                tick();
                gtk4::glib::ControlFlow::Continue
            }));
        }
        Some(_) => {}
        None => {
            if let Some(source) = slot.take() {
                source.remove();
            }
        }
    }
}

/// Loads the palette of the theme into its provider: the `@define-color` lines
/// of `palette::define_colors` for dark or light.
fn apply_theme(provider: &gtk4::CssProvider, dark: bool) {
    let theme = if dark {
        palette::Theme::Dark
    } else {
        palette::Theme::Light
    };
    provider.load_from_data(&palette::define_colors(theme));
}

/// The system's `gtk-enable-animations`; true when there are no settings.
fn animations_enabled() -> bool {
    gtk4::Settings::default().is_none_or(|s| s.is_gtk_enable_animations())
}

/// Closes the expanded stretch and arms the single expiry timeout for the
/// nearest deadline (AJU-03, AJU-04). Collapsed, no timeout is armed at all,
/// so an idle collapsed widget never wakes for this.
///
/// Called after each stream event, when the mode changes, and by the timeout
/// itself. Only a session that just crossed the 2 minutes asks for a redraw.
fn advance_expiry(
    model: Rc<RefCell<Model>>,
    expanded: bool,
    redraw: Rc<dyn Fn()>,
    slot: Rc<RefCell<Option<gtk4::glib::SourceId>>>,
) {
    let now = Instant::now();
    let expired = model.borrow_mut().advance(now, expanded);
    if expired {
        redraw();
    }
    // One timeout for the nearest deadline, replaced on every advance. A
    // deadline that already passed is not a deadline: `next_deadline` leaves
    // out sessions that have used up their time, so this does not re-arm a
    // timeout for a moment that is gone.
    if let Some(source) = slot.borrow_mut().take() {
        source.remove();
    }
    let Some(deadline) = model.borrow().next_deadline(now) else {
        return;
    };
    let next_model = Rc::clone(&model);
    let next_redraw = Rc::clone(&redraw);
    let next_slot = Rc::clone(&slot);
    let source =
        gtk4::glib::timeout_add_local_once(deadline.max(Duration::from_millis(1)), move || {
            // Cleared before the re-arm, so the call below does not try to
            // remove the source it is running in.
            next_slot.borrow_mut().take();
            advance_expiry(next_model, expanded, next_redraw, next_slot);
        });
    *slot.borrow_mut() = Some(source);
}

/// The work area of the monitor holding `origin`, in logical pixels, from the
/// X11 display (AJU-07 AC 11). Falls back to the primary monitor, and to the
/// initial size when even that is missing (only before the display is up).
fn workarea_for(origin: (i32, i32)) -> geometry::Rect {
    use gdk4_x11::X11Monitor;
    let fallback = geometry::Rect {
        x: 0,
        y: 0,
        width: geometry::INITIAL.width,
        height: geometry::INITIAL.height,
    };
    let Some(display) = gtk4::gdk::Display::default() else {
        return fallback;
    };

    let workarea = |monitor: &gtk4::gdk::Monitor| {
        let rect = monitor
            .downcast_ref::<X11Monitor>()
            .map(X11Monitor::workarea)
            .unwrap_or_else(|| monitor.geometry());
        geometry::Rect {
            x: rect.x(),
            y: rect.y(),
            width: rect.width(),
            height: rect.height(),
        }
    };

    let gdk_monitors: Vec<gtk4::gdk::Monitor> = display
        .monitors()
        .into_iter()
        .flatten()
        .filter_map(|object| object.downcast::<gtk4::gdk::Monitor>().ok())
        .collect();
    let monitors: Vec<geometry::Monitor> = gdk_monitors
        .iter()
        .map(|monitor| geometry::Monitor {
            workarea: workarea(monitor),
            scale: f64::from(monitor.scale_factor()),
        })
        .collect();

    // The X11 primary monitor is what GDK reports when no monitor holds the
    // point; without it, the first monitor listed.
    let primary = display
        .downcast_ref::<gdk4_x11::X11Display>()
        .map(gdk4_x11::X11Display::primary_monitor)
        .and_then(|monitor| monitor.downcast::<gtk4::gdk::Monitor>().ok())
        .or_else(|| gdk_monitors.first().cloned())
        .map(|monitor| workarea(&monitor))
        .unwrap_or(fallback);
    geometry::pick_workarea(origin, &monitors, primary)
}

/// Sends the decision of a key press; a selection is handled by the caller.
fn act(
    paths: &Paths,
    cfg: &Config,
    replies: &mpsc::Sender<(String, api::Outcome)>,
    action: Action,
) {
    match action {
        Action::Select(_) => {}
        Action::Approve(id) => send_decision(paths, cfg, replies, id, "approve"),
        Action::Deny(id) => send_decision(paths, cfg, replies, id, "deny"),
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
    scroll: &gtk4::ScrolledWindow,
    view_model: &model::ViewModel,
    collapsed_flag: &Rc<Cell<bool>>,
    pinned_flag: &Rc<Cell<bool>>,
    origin: &Rc<Cell<(i32, i32)>>,
    paths: &Paths,
    cfg: &Config,
    model: &Rc<RefCell<Model>>,
    refresh: &Rc<Cell<bool>>,
    replies: &mpsc::Sender<(String, api::Outcome)>,
    x11: &Rc<X11>,
    log: &Log,
    expanded_size: &Rc<Cell<geometry::Size>>,
    last_mode: &Rc<Cell<Option<bool>>>,
    last_pill: &Rc<Cell<Option<(i32, i32)>>>,
    flush_size: &Rc<dyn Fn()>,
    guard_state: &Rc<RefCell<guard::RequestGuard>>,
    live: &Rc<RefCell<LiveCards>>,
    sample_cards: &Rc<dyn Fn() -> bool>,
    dispatch_request: &RequestDecision,
    scroll_before_redraw: &Cell<Option<f64>>,
) {
    let collapsed = collapsed_flag.get();
    // Only a change of mode resizes the window: doing it on every redraw undid
    // the size the owner chose (AJU-06, T11).
    let mode_changed = last_mode.replace(Some(collapsed)) != Some(collapsed);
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
        x11,
        log,
        flush_size,
        dispatch_request,
        live,
    );
    if collapsed {
        scroll_before_redraw.set(None);
        while let Some(child) = body.first_child() {
            body.remove(&child);
        }
        guard_state.borrow_mut().clear();
        live.borrow_mut().forget();
        let pill = view::build_pill(view_model, &handlers);
        // The collapsed window has no header, so the pill itself is the drag
        // area (WID-42). Its click gesture still expands on release. The rule
        // lives in the model, the same one the header reads.
        let area = view::drag_area(pill.upcast_ref(), model::draggable(pinned_flag.get()));
        area.add_css_class("pill-surface");
        body.append(&area);
        // The window takes the pill's own width and height, so the collapsed
        // state never keeps the 340 px column or a stretched pill — and never
        // grows past the expanded width, whatever the system font measures
        // (AD-036).
        let (_, natural_width, _, _) = pill.measure(gtk4::Orientation::Horizontal, -1);
        let (_, natural_height, _, _) = pill.measure(gtk4::Orientation::Vertical, -1);
        let width = natural_width.clamp(1, view::PILL_MAX_WIDTH);
        let height = natural_height.max(1);
        window.set_size_request(-1, -1);
        // The pill's own size, when it changes (AD-036: it follows the text),
        // and always when the mode flipped: coming back from expanded there is
        // no previous pill size to compare, and without this the first collapse
        // after an expand kept the expanded size. Resizing on every paint made
        // `resize` unlock the window for 50 ms each turn, and the window manager
        // could widen it in that gap; a click on the empty part then did nothing
        // because the gesture sits on the pill, not on the window.
        let previous_pill = last_pill.replace(Some((width, height)));
        if geometry::needs_resize(mode_changed, previous_pill, (width, height)) {
            resize(window, width, height, false);
        }
        return;
    }
    // Expanded, the content may not be squeezed below the minimum that keeps
    // the card buttons whole; collapsed, the pill sets its own size (AJU-10).
    if mode_changed || scroll.parent().is_none() {
        while let Some(child) = body.first_child() {
            body.remove(&child);
        }
    }
    window.set_size_request(geometry::MIN.width, geometry::MIN.height);
    if mode_changed {
        let size = expanded_size.get();
        let resizable = geometry::resizable(pinned_flag.get(), collapsed);
        resize(window, size.width, size.height, resizable);
    }
    let integration_notices = model.borrow().integration_notice();
    let built = view::build_with_cards(view_model, &handlers, &integration_notices);
    if scroll.parent().is_none() {
        body.append(scroll);
    }
    replace_list(
        window.upcast_ref(),
        scroll,
        &built,
        model,
        guard_state,
        live,
        scroll_before_redraw,
    );
    schedule_sample(sample_cards, live);
    let _ = confirm_shown(paths, cfg, model, replies);
}

fn schedule_sample(sample_cards: &Rc<dyn Fn() -> bool>, live: &Rc<RefCell<LiveCards>>) {
    let idle = Rc::clone(sample_cards);
    gtk4::glib::idle_add_local_once(move || {
        let _ = idle();
    });
    poll_settled(sample_cards, live, 0);
}

fn poll_settled(sample_cards: &Rc<dyn Fn() -> bool>, live: &Rc<RefCell<LiveCards>>, attempts: u32) {
    if attempts >= 120 {
        return;
    }
    let sample = Rc::clone(sample_cards);
    let live = Rc::clone(live);
    gtk4::glib::timeout_add_local_once(Duration::from_millis(16), move || {
        if !sample() {
            poll_settled(&sample, &live, attempts + 1);
        }
    });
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
    x11: &Rc<X11>,
    log: &Log,
    flush_size: &Rc<dyn Fn()>,
    dispatch_request: &RequestDecision,
    live: &Rc<RefCell<LiveCards>>,
) -> view::Handlers {
    let request_decide = Rc::clone(dispatch_request);
    let session_paths = paths.clone();
    let session_cfg = cfg.clone();
    let session_replies = replies.clone();
    view::Handlers {
        request: Rc::new(move |id, action| request_decide(id, action.action)),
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
            let x11 = Rc::clone(x11);
            let log = log.clone();
            move || {
                let next = !pinned_flag.get();
                pinned_flag.set(next);
                save_placement(&x11, &window, &paths, &origin, collapsed_flag.get(), next);
                // The pin locks and frees the size with the position, right
                // away and without changing the current size (AJU-06 AC 3).
                window.set_resizable(geometry::resizable(next, collapsed_flag.get()));
                // The property watch re-states the pin if the window manager
                // rewrites the state after the click focuses the window, so a
                // single request here is enough (AD-037).
                let Some(xid) = x11_xid(&window) else {
                    log.write("pin: the click came before the window had an X11 id");
                    refresh.set(true);
                    return;
                };
                apply_pin(&x11, &log, xid, next);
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
            let x11 = Rc::clone(x11);
            let model = Rc::clone(model);
            let flush_size = Rc::clone(flush_size);
            move || {
                // Close the expanded stretch before the mode flips, so the time
                // up to this click is counted and nothing after it is (AJU-04).
                model.borrow_mut().advance(Instant::now(), false);
                // A size from the last 500 ms is written now, while the window
                // still has the expanded size (T13).
                flush_size();
                collapsed_flag.set(true);
                save_placement(&x11, &window, &paths, &origin, true, pinned_flag.get());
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
            let x11 = Rc::clone(x11);
            move || {
                collapsed_flag.set(false);
                save_placement(&x11, &window, &paths, &origin, false, pinned_flag.get());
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
            let live = Rc::clone(live);
            move |id| {
                if model.borrow().selected_id().as_deref() == Some(id) {
                    return;
                }
                // Selection only marks the card Enter/Esc act on. Repainting
                // here would rebuild the tree while a press is still in flight, destroying the button under
                // the pointer before its release could emit `clicked`; that is
                // why Approve needed a second click.
                model.borrow_mut().select(Some(id.to_string()));
                mark_selected(&live.borrow(), Some(id));
            }
        }),
    }
}

fn save_placement(
    x11: &X11,
    window: &libadwaita::ApplicationWindow,
    paths: &Paths,
    origin: &Rc<Cell<(i32, i32)>>,
    collapsed: bool,
    pinned: bool,
) {
    let (x, y) = current_origin(x11, window).unwrap_or(origin.get());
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

/// Resizes the X11 window in this turn, so the frame that already holds the new
/// content is presented at the new size instead of the previous allocation.
/// Resizes through GTK so the toolkit's buffer and the X11 window never
/// disagree. A raw `ConfigureWindow` changed the window under GTK's feet: GTK
/// kept drawing at the previous allocation and the compositor showed that
/// larger buffer inside the new window as vertical stripes.
///
/// `resizable` is switched on around the resize because it pins the WM's min and
/// max size: leaving it off while the new size is negotiated would clamp the
/// window to the previous one. It is then restored to `resizable_after`, which
/// is the value the pin and the mode call for (AJU-06 AC 3) — never blindly to
/// `false`, which used to lock the window even with the pin off. One main-loop
/// turn later, so GTK has applied and drawn the new allocation.
fn resize(window: &libadwaita::ApplicationWindow, width: i32, height: i32, resizable_after: bool) {
    window.set_resizable(true);
    window.set_default_size(width, height);
    window.queue_resize();
    let window = window.clone();
    gtk4::glib::timeout_add_local_once(std::time::Duration::from_millis(50), move || {
        window.set_resizable(resizable_after);
        // While unlocked, anything can widen the window: the manager, or a
        // resize from an earlier paint landing late. Once it is locked again
        // (min == max), put the requested size back if it drifted, or the pill
        // keeps a window wider than its content and a click on the empty part
        // does nothing (the gesture sits on the pill). Only when it will be
        // locked: with the pin off and expanded the owner may size it himself.
        if !resizable_after && window.default_size() != (width, height) {
            window.set_default_size(width, height);
            window.queue_resize();
        }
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

/// Marks the window as taken over by the window manager and moves it to the
/// saved position, once. The move is read-then-act (`position_needs_restore`),
/// so a window already in place is left alone, and it happens only here so the
/// owner can move the window freely afterwards.
fn settle(x11: &X11, log: &Log, origin: &Rc<Cell<(i32, i32)>>, managed: &Rc<Cell<bool>>, xid: u32) {
    if !managed.replace(true) {
        log.write(&format!("pin: the window manager took {xid:#x} over"));
    }
    // Also on a remap, where the window was managed before but may have lost
    // its position.
    let saved = origin.get();
    let Some(now) = x11.origin(xid) else {
        return;
    };
    if x11::position_needs_restore(saved, now) {
        log.write(&format!(
            "pin: the window is at {now:?}, not {saved:?}; restoring"
        ));
        x11.place(xid, saved);
    }
}

/// Asks for the pin's state, reading `_NET_WM_STATE` first so a rewrite by the
/// window manager is repaired instead of blindly re-sent. Every path (realize,
/// map, focus, `notify::is-active`, the pin click, a property change) comes
/// here.
///
/// A window the manager has not taken over yet ignores `_NET_WM_STATE` (EWMH):
/// sending then would be lost without a trace. So nothing is sent until
/// `WM_STATE` says the window is managed; the `WM_STATE` notification brings
/// the caller back here, which is why no delay or timer is needed (AD-037).
fn apply_pin(x11: &X11, log: &Log, xid: u32, pinned: bool) {
    let managed = x11.is_managed(xid);
    if !x11::may_send_pin(managed) {
        match managed {
            Some(_) => x11.note_unmanaged(xid),
            None => log.write(&format!(
                "pin: couldn't read WM_STATE on {xid:#x}; leaving the pin alone"
            )),
        }
        return;
    }
    let current = x11.read_above(xid);
    if current.is_none() {
        log.write(&format!(
            "pin: could not read _NET_WM_STATE on {xid:#x}; leaving it alone"
        ));
        return;
    }
    match x11::pin_action(current, pinned) {
        PinAction::Nothing => {}
        PinAction::Add => {
            if x11.set_above(xid, true) {
                log.write(&format!("pin: asked for _NET_WM_STATE_ABOVE on {xid:#x}"));
            }
        }
        PinAction::Remove => {
            if x11.set_above(xid, false) {
                log.write(&format!("pin: removed _NET_WM_STATE_ABOVE on {xid:#x}"));
            }
        }
    }
}

fn current_origin(x11: &X11, window: &libadwaita::ApplicationWindow) -> Option<(i32, i32)> {
    let xid = x11_xid(window)?;
    x11.origin(xid)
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
                can_decide: true,
                can_approve: true,
                can_always: false,
                always_rule: None,
                created_at: "2026-11-29T12:00:00.000Z".into(),
            }],
            state: "rodando".into(),
            state_since: "2026-11-29T12:00:00.000Z".into(),
            snippet: None,
            agent: "claude".into(),
            observe_only: false,
            observe_reason: None,
            workspace: None,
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

    #[test]
    fn unchanged_integrations_do_not_redraw_in_the_widget_loop() {
        let list = vec![IntegrationInfo {
            agent: "opencode".into(),
            since: "2026-11-29T12:00:00.000Z".into(),
        }];
        let mut model = Model::new();
        assert!(!apply_integrations_answer(&mut model, None));
        assert!(apply_integrations_answer(&mut model, Some(list.clone())));
        assert!(!apply_integrations_answer(&mut model, Some(list)));
        assert_eq!(model.integration_notice().len(), 1);
    }

    #[test]
    fn decide_request_allows_deny_immediately() {
        let t0 = Instant::now();
        let mut guard = guard::RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe(
            "r1",
            guard::CardRect {
                x: 0,
                y: 0,
                width: 300,
                height: 180,
            },
            t0,
        );
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Deny, t0),
            Some("deny")
        );
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Approve, t0),
            None
        );
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Always, t0),
            None
        );
        // Unknown cards also deny immediately: only approval waits.
        assert_eq!(
            decide_request(&guard, "r2", model::ButtonAction::Deny, t0),
            Some("deny")
        );
        assert_eq!(
            decide_request(&guard, "r2", model::ButtonAction::Approve, t0),
            None
        );
    }

    #[test]
    fn decide_request_blocks_approve_and_always_for_500_ms() {
        let t0 = Instant::now();
        let mut guard = guard::RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe(
            "r1",
            guard::CardRect {
                x: 0,
                y: 0,
                width: 300,
                height: 180,
            },
            t0,
        );
        let almost = t0 + Duration::from_millis(499);
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Approve, almost),
            None
        );
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Always, almost),
            None
        );
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Deny, almost),
            Some("deny")
        );
        let settled = t0 + Duration::from_millis(500);
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Approve, settled),
            Some("approve")
        );
        assert_eq!(
            decide_request(&guard, "r1", model::ButtonAction::Always, settled),
            Some("always")
        );
    }

    fn test_guard(t0: Instant) -> guard::RequestGuard {
        let mut guard = guard::RequestGuard::new();
        guard.begin_paint(["r1", "r2", "r3"], t0);
        for id in ["r1", "r2", "r3"] {
            guard.observe(
                id,
                guard::CardRect {
                    x: 0,
                    y: 0,
                    width: 300,
                    height: 180,
                },
                t0,
            );
        }
        guard
    }

    fn test_card(y: i32, height: i32) -> guard::CardRect {
        guard::CardRect {
            x: 0,
            y,
            width: 300,
            height,
        }
    }

    fn test_press(
        guard: &guard::RequestGuard,
        id: &str,
        action: model::ButtonAction,
        card: guard::CardRect,
        allowed_at_press: bool,
    ) -> ArmedClick {
        ArmedClick {
            id: id.into(),
            action,
            card: Some(card),
            card_version: guard.version(id),
            scroll_moves: 0,
            allowed_at_press,
        }
    }

    fn test_target(id: &str, action: model::ButtonAction) -> ClickTarget {
        ClickTarget {
            id: id.into(),
            action,
        }
    }

    #[test]
    fn armed_click_requires_both_press_and_release_to_be_settled() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let target = test_target("r1", model::ButtonAction::Approve);
        let card = test_card(0, 180);
        let early_press = ArmedClick {
            id: "r1".into(),
            action: model::ButtonAction::Approve,
            card: Some(card),
            card_version: guard.version("r1"),
            scroll_moves: 0,
            allowed_at_press: decide_request(&guard, "r1", model::ButtonAction::Approve, t0)
                .is_some(),
        };
        assert_eq!(
            release_decision(
                &early_press,
                Some(&target),
                Some(card),
                0,
                &guard,
                t0 + Duration::from_secs(1)
            ),
            None
        );
        let settled_press = ArmedClick {
            allowed_at_press: true,
            ..early_press
        };
        assert_eq!(
            release_decision(
                &settled_press,
                Some(&target),
                Some(card),
                0,
                &guard,
                t0 + Duration::from_millis(499)
            ),
            None
        );
        assert_eq!(
            release_decision(
                &settled_press,
                Some(&target),
                Some(card),
                0,
                &guard,
                t0 + Duration::from_millis(500)
            ),
            Some("approve")
        );
        let deny = ArmedClick {
            id: "r1".into(),
            action: model::ButtonAction::Deny,
            card: Some(card),
            card_version: guard.version("r1"),
            scroll_moves: 0,
            allowed_at_press: true,
        };
        let deny_target = test_target("r1", model::ButtonAction::Deny);
        assert_eq!(
            release_decision(&deny, Some(&deny_target), Some(card), 0, &guard, t0),
            Some("deny")
        );
    }

    #[test]
    fn release_cancels_approval_when_card_grows_and_pointer_ends_on_text() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let card = test_card(0, 180);
        let press = test_press(&guard, "r1", model::ButtonAction::Approve, card, true);
        let grown = test_card(0, 360);
        assert_eq!(
            release_decision(
                &press,
                None,
                Some(grown),
                0,
                &guard,
                t0 + Duration::from_secs(1)
            ),
            None
        );
    }

    #[test]
    fn release_cancels_approval_when_list_scrolls_during_press() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let card = test_card(0, 180);
        let target = test_target("r1", model::ButtonAction::Approve);
        let press = test_press(&guard, "r1", model::ButtonAction::Approve, card, true);
        assert_eq!(
            release_decision(
                &press,
                Some(&target),
                Some(card),
                1,
                &guard,
                t0 + Duration::from_secs(1)
            ),
            None
        );
    }

    #[test]
    fn release_with_top_request_removed_neither_approves_second_nor_third() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let second_card = test_card(200, 180);
        let press = test_press(
            &guard,
            "r2",
            model::ButtonAction::Approve,
            second_card,
            true,
        );
        // The top request left; the release is over the third request's Approve.
        let third = test_target("r3", model::ButtonAction::Approve);
        assert_eq!(
            release_decision(
                &press,
                Some(&third),
                Some(test_card(0, 180)),
                0,
                &guard,
                t0 + Duration::from_secs(1)
            ),
            None
        );
    }

    #[test]
    fn release_cancels_approval_when_card_moves_even_over_same_button() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let card = test_card(0, 180);
        let moved = test_card(40, 180);
        let target = test_target("r1", model::ButtonAction::Approve);
        let press = test_press(&guard, "r1", model::ButtonAction::Approve, card, true);
        assert_eq!(
            release_decision(
                &press,
                Some(&target),
                Some(moved),
                0,
                &guard,
                t0 + Duration::from_secs(1)
            ),
            None
        );
    }

    #[test]
    fn deny_requires_the_same_current_button_without_the_approval_wait() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let card = test_card(0, 180);
        let moved = test_card(20, 180);
        let deny = test_target("r1", model::ButtonAction::Deny);
        let press = test_press(&guard, "r1", model::ButtonAction::Deny, card, true);
        assert_eq!(
            release_decision(&press, Some(&deny), Some(moved), 3, &guard, t0),
            Some("deny")
        );
        let other = test_target("r2", model::ButtonAction::Deny);
        assert_eq!(
            release_decision(&press, Some(&other), Some(moved), 3, &guard, t0),
            None
        );
        let approve = test_target("r1", model::ButtonAction::Approve);
        assert_eq!(
            release_decision(&press, Some(&approve), Some(card), 0, &guard, t0),
            None
        );
        assert_eq!(
            release_decision(&press, None, Some(card), 0, &guard, t0),
            None
        );
    }

    #[test]
    fn normal_click_repeated_on_stationary_card_is_never_lost() {
        let t0 = Instant::now();
        let mut guard = guard::RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe(
            "r1",
            guard::CardRect {
                x: -2,
                y: -2,
                width: 4,
                height: 4,
            },
            t0 + Duration::from_millis(10),
        );
        let settled = test_card(20, 180);
        let real_measured_at = t0 + Duration::from_millis(400);
        guard.observe("r1", settled, real_measured_at);
        let target = test_target("r1", model::ButtonAction::Approve);
        let press = test_press(&guard, "r1", model::ButtonAction::Approve, settled, true);
        assert_eq!(
            release_decision(
                &press,
                Some(&target),
                Some(settled),
                0,
                &guard,
                real_measured_at + Duration::from_millis(499)
            ),
            None
        );
        let now = real_measured_at + Duration::from_millis(500);
        for _ in 0..150 {
            assert_eq!(
                release_decision(&press, Some(&target), Some(settled), 0, &guard, now),
                Some("approve")
            );
        }
    }

    #[test]
    fn approval_before_a_real_card_measurement_is_ignored() {
        let t0 = Instant::now();
        let mut guard = guard::RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe(
            "r1",
            guard::CardRect {
                x: -2,
                y: -2,
                width: 4,
                height: 4,
            },
            t0 + Duration::from_millis(10),
        );
        assert_eq!(
            decide_request(
                &guard,
                "r1",
                model::ButtonAction::Approve,
                t0 + Duration::from_secs(2)
            ),
            None
        );
        assert_eq!(
            decide_request(
                &guard,
                "r1",
                model::ButtonAction::Always,
                t0 + Duration::from_secs(2)
            ),
            None
        );
        assert_eq!(
            decide_request(
                &guard,
                "r1",
                model::ButtonAction::Deny,
                t0 + Duration::from_secs(2)
            ),
            Some("deny")
        );
    }

    #[test]
    fn normal_press_and_release_works_for_approve_always_and_deny() {
        let t0 = Instant::now();
        let guard = test_guard(t0);
        let card = test_card(0, 180);
        let now = t0 + Duration::from_secs(1);
        for (action, expected) in [
            (model::ButtonAction::Approve, "approve"),
            (model::ButtonAction::Always, "always"),
            (model::ButtonAction::Deny, "deny"),
        ] {
            let target = test_target("r1", action);
            let press = test_press(&guard, "r1", action, card, true);
            assert_eq!(
                release_decision(&press, Some(&target), Some(card), 0, &guard, now),
                Some(expected)
            );
        }
    }

    #[test]
    fn a_snapshot_with_the_same_id_starts_the_wait_over() {
        let t0 = Instant::now();
        let guard = RefCell::new(test_guard(t0));
        let model = RefCell::new(Model::new());
        let settled = t0 + Duration::from_secs(1);
        assert!(guard.borrow().approval_allowed("r1", settled));
        apply_event(&model, &guard, snapshot(&["r1"], "ls"));
        assert!(!guard.borrow().approval_allowed("r1", settled));
        // The same id measured at the same place waits the whole time again.
        let mut guard = guard.borrow_mut();
        guard.begin_paint(["r1"], settled);
        guard.observe("r1", test_card(0, 180), settled);
        assert!(!guard.approval_allowed("r1", settled + Duration::from_millis(499)));
        assert!(guard.approval_allowed("r1", settled + Duration::from_millis(500)));
    }

    fn snapshot(ids: &[&str], body: &str) -> StreamEvent {
        let sessions = ids
            .iter()
            .map(|id| SessionInfo {
                id: format!("s-{id}"),
                name: (*id).into(),
                cwd: format!("/work/{id}"),
                last_event: "PermissionRequest".into(),
                pending: vec![PendingInfo {
                    id: (*id).into(),
                    tool: "Bash".into(),
                    subject: "ls".into(),
                    title: "Bash".into(),
                    body: body.into(),
                    can_decide: true,
                    can_approve: true,
                    can_always: true,
                    always_rule: None,
                    created_at: "2026-11-29T12:00:00.000Z".into(),
                }],
                state: "pede_permissao".into(),
                state_since: "2026-11-29T12:00:00.000Z".into(),
                snippet: None,
                agent: "claude".into(),
                observe_only: false,
                observe_reason: None,
                workspace: None,
            })
            .collect();
        StreamEvent::Snapshot(sentinel::protocol::SessionsResponse { sessions })
    }

    /// The widget's own stylesheet and colours: without its paddings and borders
    /// the list does not have the geometry the owner sees.
    fn load_style() {
        thread_local!(static LOADED: Cell<bool> = const { Cell::new(false) });
        if LOADED.replace(true) {
            return;
        }
        let display = gtk4::gdk::Display::default().expect("a display");
        let css = gtk4::CssProvider::new();
        css.load_from_data(include_str!("style.css"));
        let theme = gtk4::CssProvider::new();
        apply_theme(&theme, false);
        for (provider, above) in [(css, 0), (theme, 1)] {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + above,
            );
        }
    }

    /// The expanded list in a small window, redrawn and measured by the same
    /// functions the widget uses.
    struct Screen {
        window: gtk4::Window,
        scroll: gtk4::ScrolledWindow,
        model: Rc<RefCell<Model>>,
        live: Rc<RefCell<LiveCards>>,
        /// What the buttons and Enter asked for, as `verb:id`.
        asked: Rc<RefCell<Vec<String>>>,
        guard: Rc<RefCell<guard::RequestGuard>>,
        before: Cell<Option<f64>>,
    }

    impl Screen {
        fn new(ids: &[&str], body: &str) -> Screen {
            load_style();
            let window = gtk4::Window::builder()
                .default_width(340)
                .default_height(400)
                .build();
            let scroll = gtk4::ScrolledWindow::builder()
                .vexpand(true)
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .build();
            window.set_child(Some(&scroll));
            window.present();
            let screen = Screen {
                window,
                scroll,
                model: Rc::new(RefCell::new(Model::new())),
                live: Rc::new(RefCell::new(LiveCards::default())),
                asked: Rc::default(),
                guard: Rc::new(RefCell::new(guard::RequestGuard::new())),
                before: Cell::new(None),
            };
            screen.model.borrow_mut().apply(snapshot(ids, body));
            screen.redraw();
            screen
        }

        fn redraw(&self) {
            self.redraw_with(|_| {});
        }

        /// A redraw where `change` edits the new tree before it goes on screen.
        fn redraw_with(&self, change: impl FnOnce(&view::BuiltView)) {
            let view = self
                .model
                .borrow()
                .view_with(SystemTime::now(), false, false, false);
            let asked = Rc::clone(&self.asked);
            let asked_session = Rc::clone(&self.asked);
            let model = Rc::clone(&self.model);
            let live = Rc::clone(&self.live);
            let handlers = view::Handlers {
                request: Rc::new(move |id, action| {
                    let ask = format!("{:?}:{id}", action.action);
                    asked.borrow_mut().push(ask);
                }),
                session: Rc::new(move |id, action| {
                    let ask = format!("{:?}:{id}", action.action);
                    asked_session.borrow_mut().push(ask);
                }),
                pin: Rc::new(|| {}),
                collapse: Rc::new(|| {}),
                expand: Rc::new(|| {}),
                close: Rc::new(|| {}),
                // As in the widget: focusing a card or its buttons selects it.
                select: Rc::new(move |id| {
                    model.borrow_mut().select(Some(id.to_string()));
                    mark_selected(&live.borrow(), Some(id));
                }),
            };
            let built = view::build_with_cards(&view, &handlers, &[]);
            change(&built);
            replace_list(
                &self.window,
                &self.scroll,
                &built,
                &self.model,
                &self.guard,
                &self.live,
                &self.before,
            );
        }

        /// Lets GTK lay the list out, then measures it at `now`.
        fn settle(&self, now: Instant) {
            let context = gtk4::glib::MainContext::default();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                gtk4::test_widget_wait_for_draw(&self.window);
                while context.iteration(false) {}
                let value = self.scroll.vadjustment().value();
                if observe_cards(&self.live, &self.guard, &self.before, value, now) {
                    return;
                }
                assert!(Instant::now() < deadline, "the cards never got a layout");
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        fn select(&self, id: &str) {
            self.model.borrow_mut().select(Some(id.into()));
            mark_selected(&self.live.borrow(), Some(id));
        }

        fn enter(&self, id: &str, now: Instant) -> bool {
            enter_may_approve(id, &self.live, &self.scroll, &self.guard, true, now)
        }

        fn card(&self, id: &str) -> gtk4::Widget {
            let live = self.live.borrow();
            let (_, card) = live.cards.iter().find(|(card, _)| card == id).unwrap();
            card.clone()
        }

        fn approve_button(&self, id: &str) -> gtk4::Widget {
            self.button(id, model::ButtonAction::Approve)
        }

        fn button(&self, id: &str, action: model::ButtonAction) -> gtk4::Widget {
            let live = self.live.borrow();
            live.buttons
                .values()
                .find(|t| t.id == id && t.action == action)
                .map(|t| t.button.clone())
                .unwrap()
        }

        fn focused(&self) -> Option<gtk4::Widget> {
            gtk4::prelude::GtkWindowExt::focus(&self.window)
        }

        /// Enter as GTK routes it: a focused button activates itself; anywhere
        /// else the window acts on the selected card.
        fn press_enter(&self, now: Instant) {
            let button = self
                .focused()
                .and_then(|w| w.downcast::<gtk4::Button>().ok());
            if let Some(button) = button {
                assert!(button.activate());
                // A button clicks a moment after it is activated.
                let context = gtk4::glib::MainContext::default();
                let until = Instant::now() + Duration::from_millis(400);
                while Instant::now() < until {
                    while context.iteration(false) {}
                    std::thread::sleep(Duration::from_millis(10));
                }
                return;
            }
            let action = self.model.borrow_mut().key(Key::Enter, SystemTime::now());
            if let Some(Action::Approve(id)) = action {
                if self.enter(&id, now) {
                    self.asked.borrow_mut().push(format!("Approve:{id}"));
                }
            }
        }

        fn marked(&self) -> Vec<String> {
            let live = self.live.borrow();
            live.cards
                .iter()
                .filter(|(_, card)| card.has_css_class(SELECTED_CLASS))
                .map(|(id, _)| id.clone())
                .collect()
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            self.window.destroy();
        }
    }

    const SECOND: Duration = Duration::from_secs(1);

    const RETURN: u32 = 36;
    const SPACE: u32 = 65;

    /// The widget's own key handlers over a `Screen`. What they decide is added
    /// to `asked`.
    fn keyboard(screen: &Screen) -> Keyboard {
        let asked = Rc::clone(&screen.asked);
        Keyboard {
            window: screen.window.clone(),
            model: Rc::clone(&screen.model),
            live: Rc::clone(&screen.live),
            scroll: screen.scroll.clone(),
            guard: Rc::clone(&screen.guard),
            held: Rc::default(),
            press: Cell::new(guard::Press::Repeat),
            collapsed: Rc::default(),
            // `Screen::settle` measures the cards, at the time the test picks.
            sample_cards: Rc::new(|| true),
            act: Box::new(move |action| asked.borrow_mut().push(format!("{action:?}"))),
        }
    }

    /// A key press as GTK routes it through the two handlers, then the release.
    /// `true` when a focused button would be left to activate.
    fn tap(keyboard: &Keyboard, key: gtk4::gdk::Key, code: u32, now: Instant) -> bool {
        use gtk4::glib::Propagation;
        let focused_button = keyboard.live.borrow().buttons.contains_key(
            &gtk4::prelude::GtkWindowExt::focus(&keyboard.window)
                .map_or(0, |w| w.as_ptr() as usize),
        );
        let passed = keyboard.button_key(key, code, now) == Propagation::Proceed;
        if passed && !focused_button {
            keyboard.window_key(key, now);
        }
        keyboard.held.borrow_mut().release(code);
        passed && focused_button
    }

    fn enter_key(keyboard: &Keyboard, now: Instant) -> bool {
        tap(keyboard, gtk4::gdk::Key::Return, RETURN, now)
    }

    /// The text of the band of card `id`.
    fn band(screen: &Screen, id: &str) -> String {
        let live = screen.live.borrow();
        let (_, label) = live.bands.iter().find(|(card, _)| card == id).unwrap();
        label.label().to_string()
    }

    fn signalled(screen: &Screen) -> Vec<String> {
        let live = screen.live.borrow();
        live.cards
            .iter()
            .filter(|(_, card)| card.has_css_class(SIGNAL_CLASS))
            .map(|(id, _)| id.clone())
            .inspect(|id| assert_eq!(band(screen, id), SIGNAL_TEXT))
            .collect()
    }

    /// Two cards laid out and measured a second ago, `r1` selected and focused.
    fn settled_screen() -> (Screen, Instant) {
        let screen = Screen::new(&["r1", "r2"], "ls");
        let t0 = Instant::now();
        screen.settle(t0 - SECOND);
        screen.select("r1");
        assert!(view::grab_focus_without_scroll(&screen.card("r1")));
        (screen, t0)
    }

    /// Runs the main loop for `time`, so timers fire.
    fn run_for(time: Duration) {
        let context = gtk4::glib::MainContext::default();
        let until = Instant::now() + time;
        while Instant::now() < until {
            while context.iteration(false) {}
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The ways a press may approve: Enter on the selected card, and Enter or
    /// space on a focused Approve or Always button.
    fn approving_presses() -> [(Option<model::ButtonAction>, gtk4::gdk::Key, u32); 5] {
        use model::ButtonAction::{Always, Approve};
        let (enter, space) = (gtk4::gdk::Key::Return, gtk4::gdk::Key::space);
        [
            (None, enter, RETURN),
            (Some(Approve), enter, RETURN),
            (Some(Approve), space, SPACE),
            (Some(Always), enter, RETURN),
            (Some(Always), space, SPACE),
        ]
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_on_presumed_key() {
        crate::gtk_test::with_gtk(|| {
            for (button, key, code) in approving_presses() {
                let (screen, t0) = settled_screen();
                if let Some(action) = button {
                    assert!(screen.button("r1", action).grab_focus());
                }
                let keyboard = keyboard(&screen);
                keyboard
                    .held
                    .borrow_mut()
                    .gain_focus(&[RETURN, SPACE], None, t0 - SECOND);
                assert!(!tap(&keyboard, key, code, t0), "{button:?}");
                assert!(screen.asked.borrow().is_empty(), "{button:?}");
                assert_eq!(signalled(&screen), ["r1"], "{button:?} {key:?}");
                assert_eq!(band(&screen, "r2"), view::BAND_TEXT);
            }
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_inside_focus_wait() {
        crate::gtk_test::with_gtk(|| {
            for (button, key, code) in approving_presses() {
                let (screen, t0) = settled_screen();
                if let Some(action) = button {
                    assert!(screen.button("r1", action).grab_focus());
                }
                let keyboard = keyboard(&screen);
                keyboard
                    .held
                    .borrow_mut()
                    .gain_focus(&[], Some(Vec::new()), t0);
                let almost = t0 + Duration::from_millis(499);
                assert!(!tap(&keyboard, key, code, almost), "{button:?}");
                assert!(screen.asked.borrow().is_empty(), "{button:?}");
                assert_eq!(signalled(&screen), ["r1"], "{button:?} {key:?}");
            }
            // The card's own wait, with the window long focused, says nothing.
            let screen = Screen::new(&["r1"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            screen.select("r1");
            let keyboard = keyboard(&screen);
            enter_key(&keyboard, t0 + Duration::from_millis(100));
            assert!(screen.asked.borrow().is_empty());
            assert!(signalled(&screen).is_empty());
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_keeps_card_rects() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2"], "ls");
            screen
                .window
                .set_default_size(geometry::MIN.width, geometry::MIN.height);
            let t0 = Instant::now();
            screen.settle(t0);
            let rects = || {
                let live = screen.live.borrow();
                ["r1", "r2"].map(|id| live_card_rect(&live, id).expect("laid out"))
            };
            let before = rects();
            show_signal(&screen.live, "r1");
            screen.settle(t0);
            assert_eq!(signalled(&screen), ["r1"]);
            assert_eq!(rects(), before);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_survives_redraw() {
        crate::gtk_test::with_gtk(|| {
            let (screen, t0) = settled_screen();
            show_signal(&screen.live, "r1");
            run_for(Duration::from_millis(800));
            screen.redraw();
            screen.settle(t0);
            assert_eq!(signalled(&screen), ["r1"]);
            // The 1500 ms count from the signal, not from the redraw.
            run_for(Duration::from_millis(900));
            assert!(signalled(&screen).is_empty());
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_clears() {
        crate::gtk_test::with_gtk(|| {
            let (screen, t0) = settled_screen();
            show_signal(&screen.live, "r1");
            run_for(Duration::from_millis(1300));
            assert_eq!(signalled(&screen), ["r1"]);
            run_for(Duration::from_millis(400));
            assert!(signalled(&screen).is_empty());
            assert_eq!(band(&screen, "r1"), view::BAND_TEXT);

            show_signal(&screen.live, "r1");
            enter_key(&keyboard(&screen), t0);
            assert_eq!(*screen.asked.borrow(), [r#"Approve("r1")"#]);
            assert!(signalled(&screen).is_empty());
            assert_eq!(band(&screen, "r1"), view::BAND_TEXT);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_does_not_change_approval() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            screen.select("r1");
            let keyboard = keyboard(&screen);
            show_signal(&screen.live, "r1");
            enter_key(&keyboard, t0 + Duration::from_millis(499));
            assert!(screen.asked.borrow().is_empty());
            enter_key(&keyboard, t0 + Duration::from_millis(500));
            assert_eq!(*screen.asked.borrow(), [r#"Approve("r1")"#]);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_leaves_with_its_request_and_with_the_pill() {
        crate::gtk_test::with_gtk(|| {
            let (screen, _) = settled_screen();
            show_signal(&screen.live, "r1");
            screen
                .model
                .borrow_mut()
                .apply(StreamEvent::SessionGone { id: "s-r1".into() });
            screen.redraw();
            assert!(screen.live.borrow().signal.is_none());
            assert!(signalled(&screen).is_empty());

            show_signal(&screen.live, "r2");
            screen.live.borrow_mut().forget();
            assert!(screen.live.borrow().signal.is_none());
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn signal_shows_on_an_off_screen_card_without_more_scrolling() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2", "r3", "r4"], "ls");
            let t0 = Instant::now();
            screen.settle(t0 - SECOND);
            screen.select("r1");
            let adjustment = screen.scroll.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
            screen.settle(t0 - SECOND);
            let scrolled = adjustment.value();
            let keyboard = keyboard(&screen);
            keyboard
                .held
                .borrow_mut()
                .gain_focus(&[RETURN], None, t0 - SECOND);
            // As in PR 127: a key presumed held does not move the list.
            enter_key(&keyboard, t0);
            assert_eq!(adjustment.value(), scrolled);
            assert_eq!(signalled(&screen), ["r1"]);
        });
    }

    /// Real wheel steps down over the list of `screen`, through XTEST.
    fn wheel(screen: &Screen, steps: usize) {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{self, ConnectionExt};
        use x11rb::protocol::xtest::ConnectionExt as _;
        let surface = screen.window.surface().unwrap();
        let xid = surface.downcast::<X11Surface>().unwrap().xid() as u32;
        let (connection, number) = x11rb::connect(None).unwrap();
        let root = connection.setup().roots[number].root;
        let at = connection
            .translate_coordinates(xid, root, 170, 200)
            .unwrap()
            .reply()
            .unwrap();
        let send = |kind: u8, detail: u8, x: i16, y: i16| {
            connection
                .xtest_fake_input(kind, detail, 0, root, x, y, 0)
                .unwrap();
        };
        // A pointer left here by an earlier test has to move for the new
        // window to learn that it is under it.
        send(xproto::MOTION_NOTIFY_EVENT, 0, at.dst_x + 1, at.dst_y);
        send(xproto::MOTION_NOTIFY_EVENT, 0, at.dst_x, at.dst_y);
        for _ in 0..steps {
            send(xproto::BUTTON_PRESS_EVENT, 5, 0, 0);
            send(xproto::BUTTON_RELEASE_EVENT, 5, 0, 0);
        }
        // A round trip: the server has taken every event before this returns.
        connection.get_input_focus().unwrap().reply().unwrap();
    }

    /// Eight cards, measured a second ago, with `r1` selected and focused.
    fn long_list() -> (Screen, Instant) {
        let ids: Vec<String> = (1..=8).map(|n| format!("r{n}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let screen = Screen::new(&ids, "ls");
        let t0 = Instant::now();
        screen.settle(t0 - SECOND);
        screen.select("r1");
        assert!(view::grab_focus_without_scroll(&screen.card("r1")));
        run_for(Duration::from_millis(100));
        (screen, t0)
    }

    /// Turns the wheel past the end of the list, so that it is still moving
    /// there when the test goes on.
    fn wheel_to_the_end(screen: &Screen) {
        let adjustment = screen.scroll.vadjustment();
        wheel(screen, 100);
        let end = adjustment.upper() - adjustment.page_size();
        let deadline = Instant::now() + Duration::from_secs(5);
        while adjustment.value() < end - 0.5 {
            assert!(Instant::now() < deadline, "the wheel never moved the list");
            run_for(Duration::from_millis(10));
        }
        // Until the frame with that position is laid out, the screen and the
        // geometry still show the one before.
        run_for(Duration::from_millis(50));
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn enter_during_wheel_reaches_button() {
        crate::gtk_test::with_gtk(|| {
            for round in 0..10 {
                let (screen, _) = long_list();
                let keyboard = keyboard(&screen);
                wheel_to_the_end(&screen);
                let button = screen.approve_button("r1");
                assert!(!fully_visible(&button, &screen.scroll));
                enter_key(&keyboard, Instant::now());
                run_for(Duration::from_millis(500));
                assert!(fully_visible(&button, &screen.scroll), "round {round}");
                assert!(screen.asked.borrow().is_empty(), "round {round}");
            }
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focused_button_during_wheel() {
        use model::ButtonAction::{Always, Approve};
        crate::gtk_test::with_gtk(|| {
            for action in [Approve, Always] {
                for (key, code) in [
                    (gtk4::gdk::Key::Return, RETURN),
                    (gtk4::gdk::Key::space, SPACE),
                ] {
                    let (screen, _) = long_list();
                    let button = screen.button("r1", action);
                    assert!(view::grab_focus_without_scroll(&button));
                    let keyboard = keyboard(&screen);
                    wheel_to_the_end(&screen);
                    assert!(!fully_visible(&button, &screen.scroll));
                    assert!(!tap(&keyboard, key, code, Instant::now()), "{action:?}");
                    run_for(Duration::from_millis(500));
                    assert!(fully_visible(&button, &screen.scroll), "{action:?} {key:?}");
                    assert!(screen.asked.borrow().is_empty());
                    assert_eq!(signalled(&screen), ["r1"]);
                }
            }
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn scroll_only_press_decides_nothing() {
        crate::gtk_test::with_gtk(|| {
            let (screen, _) = long_list();
            let keyboard = keyboard(&screen);
            wheel_to_the_end(&screen);
            enter_key(&keyboard, Instant::now());
            assert!(screen.asked.borrow().is_empty());
            assert_eq!(signalled(&screen), ["r1"]);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn new_wheel_cancels_reposition() {
        crate::gtk_test::with_gtk(|| {
            let (screen, _) = long_list();
            let keyboard = keyboard(&screen);
            wheel_to_the_end(&screen);
            enter_key(&keyboard, Instant::now());
            run_for(Duration::from_millis(100));
            let button = screen.approve_button("r1");
            assert!(fully_visible(&button, &screen.scroll));
            wheel_to_the_end(&screen);
            let end = screen.scroll.vadjustment().value();
            run_for(Duration::from_millis(600));
            assert_eq!(screen.scroll.vadjustment().value(), end);
            assert!(!fully_visible(&button, &screen.scroll));
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn enter_waits_from_last_move() {
        crate::gtk_test::with_gtk(|| {
            let (screen, t0) = long_list();
            let keyboard = keyboard(&screen);
            wheel_to_the_end(&screen);
            enter_key(&keyboard, t0);
            screen.settle(t0);
            // A second move, later: the wait counts from this one.
            wheel_to_the_end(&screen);
            enter_key(&keyboard, t0 + SECOND);
            screen.settle(t0 + SECOND);
            enter_key(&keyboard, t0 + SECOND + Duration::from_millis(499));
            assert!(screen.asked.borrow().is_empty());
            enter_key(&keyboard, t0 + SECOND + Duration::from_millis(500));
            assert_eq!(*screen.asked.borrow(), [r#"Approve("r1")"#]);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn click_waits_from_last_move() {
        crate::gtk_test::with_gtk(|| {
            let (screen, t0) = long_list();
            let keyboard = keyboard(&screen);
            wheel_to_the_end(&screen);
            enter_key(&keyboard, t0);
            screen.settle(t0);
            // What the window's click gesture does at press and release.
            let click = |at: Instant| {
                let guard = screen.guard.borrow();
                let card = live_card_rect(&screen.live.borrow(), "r1");
                let action = model::ButtonAction::Approve;
                let press = ArmedClick {
                    id: "r1".into(),
                    action,
                    card,
                    card_version: guard.version("r1"),
                    scroll_moves: 0,
                    allowed_at_press: decide_request(&guard, "r1", action, at).is_some(),
                };
                let target = test_target("r1", action);
                release_decision(&press, Some(&target), card, 0, &guard, at)
            };
            assert_eq!(click(t0 + Duration::from_millis(499)), None);
            assert_eq!(click(t0 + Duration::from_millis(500)), Some("approve"));
        });
    }

    fn arrow(keyboard: &Keyboard, key: gtk4::gdk::Key) {
        keyboard.window_key(key, Instant::now());
        // The frame that puts the new position on screen.
        run_for(Duration::from_millis(50));
    }

    const UP: gtk4::gdk::Key = gtk4::gdk::Key::Up;
    const DOWN: gtk4::gdk::Key = gtk4::gdk::Key::Down;

    /// Where the top of card `id` is, in the visible area of the list.
    fn card_top(screen: &Screen, id: &str) -> f32 {
        let viewport = screen.scroll.child().unwrap();
        screen.card(id).compute_bounds(&viewport).unwrap().y()
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn arrow_shows_selected_card() {
        crate::gtk_test::with_gtk(|| {
            let (screen, _) = long_list();
            let keyboard = keyboard(&screen);
            for (key, n) in (2..=8)
                .map(|n| (DOWN, n))
                .chain((1..=7).rev().map(|n| (UP, n)))
            {
                let id = format!("r{n}");
                arrow(&keyboard, key);
                assert_eq!(screen.marked(), [id.as_str()]);
                assert_eq!(screen.focused(), Some(screen.card(&id)));
                assert!(fully_visible(&screen.card(&id), &screen.scroll), "{id}");
            }
            assert!(screen.asked.borrow().is_empty());

            let body = vec!["echo line"; 60].join("\n");
            let screen = Screen::new(&["r1", "r2", "r3"], &body);
            screen.settle(Instant::now());
            screen.select("r1");
            let keyboard = self::keyboard(&screen);
            for (key, id) in [(DOWN, "r2"), (DOWN, "r3"), (UP, "r2")] {
                arrow(&keyboard, key);
                assert!(screen.card(id).height() > screen.scroll.height());
                assert!(card_top(&screen, id).abs() <= 1.0, "{key:?} to {id}");
            }
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn arrow_at_end_scrolls_back() {
        crate::gtk_test::with_gtk(|| {
            for (selected, key) in [("r1", UP), ("r8", DOWN), ("r1", DOWN)] {
                // With the list still, and with the wheel taking it away.
                for moving in [false, true] {
                    let (screen, _) = long_list();
                    screen.select(selected);
                    let adjustment = screen.scroll.vadjustment();
                    let keyboard = keyboard(&screen);
                    let want = match (selected, key) {
                        ("r1", DOWN) => "r2",
                        _ => selected,
                    };
                    if moving {
                        wheel_to_the_end(&screen);
                    } else if selected == "r8" {
                        adjustment.set_value(0.0);
                    } else {
                        adjustment.set_value(adjustment.upper() - adjustment.page_size());
                    }
                    run_for(Duration::from_millis(50));
                    // `r8` is on screen at the end the wheel leaves the list.
                    if !(moving && selected == "r8") {
                        assert!(!fully_visible(&screen.card(selected), &screen.scroll));
                    }
                    arrow(&keyboard, key);
                    run_for(Duration::from_millis(500));
                    assert_eq!(screen.marked(), [want], "{selected} {key:?}");
                    assert!(
                        fully_visible(&screen.card(want), &screen.scroll),
                        "{selected} {key:?} moving={moving}"
                    );
                    assert!(screen.asked.borrow().is_empty());
                }
            }
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn arrow_without_selection_picks_first() {
        crate::gtk_test::with_gtk(|| {
            for key in [UP, DOWN] {
                let (screen, _) = long_list();
                screen.model.borrow_mut().select(None);
                mark_selected(&screen.live.borrow(), None);
                gtk4::prelude::GtkWindowExt::set_focus(&screen.window, None::<&gtk4::Widget>);
                let adjustment = screen.scroll.vadjustment();
                adjustment.set_value(adjustment.upper() - adjustment.page_size());
                run_for(Duration::from_millis(50));
                arrow(&keyboard(&screen), key);
                assert_eq!(screen.model.borrow().selected_id().as_deref(), Some("r1"));
                assert_eq!(screen.marked(), ["r1"]);
                assert_eq!(screen.focused(), Some(screen.card("r1")));
                assert!(fully_visible(&screen.card("r1"), &screen.scroll));
                assert!(screen.asked.borrow().is_empty());
            }
        });
    }

    /// Twelve cards, as QA measured, laid out and measured a second ago.
    fn twelve_cards() -> (Screen, Instant) {
        let ids: Vec<String> = (1..=12).map(|n| format!("r{n}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let screen = Screen::new(&ids, "ls");
        let t0 = Instant::now();
        screen.settle(t0 - SECOND);
        run_for(Duration::from_millis(100));
        (screen, t0)
    }

    fn band_widget(screen: &Screen, id: &str) -> gtk4::Widget {
        let live = screen.live.borrow();
        let (_, label) = live.bands.iter().find(|(card, _)| card == id).unwrap();
        label.clone().upcast()
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn arrows_show_whole_cards_in_both_directions() {
        crate::gtk_test::with_gtk(|| {
            let (screen, _) = twelve_cards();
            screen.select("r1");
            assert!(view::grab_focus_without_scroll(&screen.card("r1")));
            let keyboard = keyboard(&screen);
            let mut cut = Vec::new();
            for (key, n) in (2..=12)
                .map(|n| (DOWN, n))
                .chain((1..=11).rev().map(|n| (UP, n)))
            {
                let id = format!("r{n}");
                arrow(&keyboard, key);
                assert_eq!(screen.marked(), [id.as_str()]);
                assert!(screen.card(&id).height() <= screen.scroll.height());
                if !fully_visible(&screen.card(&id), &screen.scroll) {
                    cut.push((key, id));
                }
            }
            assert!(cut.is_empty(), "cut cards: {cut:?}");

            // At each end, with the card taken off screen, and with the wheel.
            let adjustment = screen.scroll.vadjustment();
            for (id, key, away) in [("r1", UP, f64::MAX), ("r12", DOWN, 0.0)] {
                screen.select(id);
                adjustment.set_value(away.min(adjustment.upper() - adjustment.page_size()));
                run_for(Duration::from_millis(50));
                arrow(&keyboard, key);
                run_for(Duration::from_millis(500));
                assert!(fully_visible(&screen.card(id), &screen.scroll), "{id}");
            }
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn scroll_only_press_shows_the_button_and_the_signal() {
        use model::ButtonAction::{Always, Approve};
        crate::gtk_test::with_gtk(|| {
            let mut hidden = Vec::new();
            // The first card is reached going up, the last going down.
            for (id, upwards) in [("r1", true), ("r12", false)] {
                for focused in [None, Some(Approve), Some(Always)] {
                    for wheel_moving in [false, true] {
                        // The helper only turns the wheel down.
                        if wheel_moving && !upwards {
                            continue;
                        }
                        let (screen, _) = twelve_cards();
                        screen.select(id);
                        let target = match focused {
                            Some(action) => screen.button(id, action),
                            None => screen.card(id),
                        };
                        assert!(view::grab_focus_without_scroll(&target));
                        let adjustment = screen.scroll.vadjustment();
                        if wheel_moving {
                            wheel_to_the_end(&screen);
                        } else {
                            let end = adjustment.upper() - adjustment.page_size();
                            adjustment.set_value(if upwards { end } else { 0.0 });
                            run_for(Duration::from_millis(50));
                        }
                        let button = screen.button(id, focused.unwrap_or(Approve));
                        assert!(!fully_visible(&button, &screen.scroll));
                        enter_key(&keyboard(&screen), Instant::now());
                        run_for(Duration::from_millis(500));
                        assert!(screen.asked.borrow().is_empty());
                        assert_eq!(signalled(&screen), [id]);
                        let seen = (
                            fully_visible(&button, &screen.scroll),
                            fully_visible(&band_widget(&screen, id), &screen.scroll),
                        );
                        if seen != (true, true) {
                            hidden.push((id, focused, wheel_moving, seen));
                        }
                    }
                }
            }
            assert!(hidden.is_empty(), "(button, signal) seen: {hidden:?}");
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn enter_with_the_selected_card_scrolled_away_only_scrolls_to_it() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2", "r3", "r4"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            screen.select("r1");
            let adjustment = screen.scroll.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
            screen.settle(t0);
            let button = screen.approve_button("r1");
            assert!(!fully_visible(&button, &screen.scroll));

            let now = t0 + SECOND;
            assert!(!screen.enter("r1", now), "Enter approved a card off screen");
            screen.settle(now);
            assert!(fully_visible(&button, &screen.scroll));
            assert!(!screen.enter("r1", now + Duration::from_millis(499)));
            assert!(screen.enter("r1", now + Duration::from_millis(500)));
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn a_repeated_enter_approves_nothing_and_a_new_press_does() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2", "r3", "r4"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            let adjustment = screen.scroll.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
            screen.settle(t0);
            assert!(!screen.enter("r1", t0 + SECOND));
            screen.settle(t0 + SECOND);
            assert!(!enter_may_approve(
                "r1",
                &screen.live,
                &screen.scroll,
                &screen.guard,
                false,
                t0 + SECOND * 3,
            ));
            assert!(screen.enter("r1", t0 + SECOND * 3));
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn a_new_enter_inside_the_wait_approves_nothing() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            assert!(!screen.enter("r1", t0 + Duration::from_millis(499)));
            assert!(screen.enter("r1", t0 + SECOND));
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn a_redraw_keeps_the_selected_card_focused_and_marked() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2", "r3", "r4"], "ls");
            screen.settle(Instant::now());
            screen.select("r1");
            let adjustment = screen.scroll.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
            let scrolled = adjustment.value();
            screen.redraw();
            screen.settle(Instant::now());
            assert_eq!(screen.marked(), ["r1"]);
            assert_eq!(
                gtk4::prelude::GtkWindowExt::focus(&screen.window),
                Some(screen.card("r1"))
            );
            assert_eq!(adjustment.value(), scrolled, "focusing scrolled the list");
            let later = Instant::now() + SECOND;
            screen.press_enter(later);
            screen.settle(later);
            screen.press_enter(later + SECOND);
            assert_eq!(*screen.asked.borrow(), ["Approve:r1"]);

            // The selected request leaves: nothing stays selected or marked.
            screen
                .model
                .borrow_mut()
                .apply(StreamEvent::SessionGone { id: "s-r1".into() });
            screen.redraw();
            assert_eq!(screen.model.borrow().selected_id(), None);
            assert!(screen.marked().is_empty());
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn a_command_taller_than_the_window_is_approved_with_its_button_on_screen() {
        crate::gtk_test::with_gtk(|| {
            let body = vec!["echo line"; 60].join("\n");
            let screen = Screen::new(&["r1"], &body);
            let t0 = Instant::now();
            screen.settle(t0);
            screen.select("r1");
            assert!(screen.card("r1").height() > screen.scroll.height());
            let button = screen.approve_button("r1");
            assert!(!fully_visible(&button, &screen.scroll));

            let now = t0 + SECOND;
            assert!(!screen.enter("r1", now), "Enter approved an unseen button");
            screen.settle(now);
            assert!(fully_visible(&button, &screen.scroll));
            assert!(screen.enter("r1", now + SECOND));
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn a_list_that_shrinks_restarts_the_wait() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2", "r3", "r4"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            let adjustment = screen.scroll.vadjustment();
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
            screen.settle(t0);
            let scrolled = adjustment.value();
            // Cards above keep their rectangle; only the scroll moves them.
            screen
                .model
                .borrow_mut()
                .apply(StreamEvent::SessionGone { id: "s-r4".into() });
            screen.redraw();
            let now = t0 + SECOND;
            screen.settle(now);
            assert!(adjustment.value() < scrolled, "the list did not move");
            let guard = screen.guard.borrow();
            assert!(!guard.approval_allowed("r3", now + Duration::from_millis(499)));
            assert!(guard.approval_allowed("r3", now + Duration::from_millis(500)));
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn a_point_on_a_card_body_finds_that_card_after_a_redraw() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2"], "ls");
            screen.settle(Instant::now());
            screen.redraw();
            screen.settle(Instant::now());
            let bounds = screen.card("r1").compute_bounds(&screen.window).unwrap();
            let found = hit_card(
                &screen.window,
                &screen.live.borrow(),
                f64::from(bounds.x() + bounds.width() / 2.0),
                f64::from(bounds.y() + 10.0),
            );
            assert_eq!(found.map(|(id, _)| id).as_deref(), Some("r1"));
        });
    }

    /// Focuses one request button, redraws `redraws` times before any layout
    /// and presses Enter: the same button must have the focus and answer.
    fn focus_redraw_enter(action: model::ButtonAction, redraws: usize) {
        crate::gtk_test::with_gtk(move || {
            let screen = Screen::new(&["r1", "r2"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            assert!(screen.button("r1", action).grab_focus());
            for _ in 0..redraws {
                screen.redraw();
            }
            screen.settle(t0);
            assert_eq!(screen.focused(), Some(screen.button("r1", action)));
            assert_eq!(screen.model.borrow().selected_id().as_deref(), Some("r1"));
            assert_eq!(screen.marked(), ["r1"]);
            screen.press_enter(t0 + SECOND);
            assert_eq!(*screen.asked.borrow(), [format!("{action:?}:r1")]);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_deny_returns_to_it_after_a_redraw() {
        focus_redraw_enter(model::ButtonAction::Deny, 1);
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_always_returns_to_it_after_a_redraw() {
        focus_redraw_enter(model::ButtonAction::Always, 1);
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_approve_returns_to_it_after_a_redraw() {
        focus_redraw_enter(model::ButtonAction::Approve, 1);
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_a_button_survives_two_redraws_before_the_layout() {
        focus_redraw_enter(model::ButtonAction::Deny, 2);
    }

    /// Nothing focused, nothing selected, and Enter asks for nothing.
    fn assert_focus_dropped(screen: &Screen, now: Instant) {
        assert_eq!(screen.focused(), None);
        assert_eq!(screen.model.borrow().selected_id(), None);
        assert!(screen.marked().is_empty());
        screen.press_enter(now);
        assert!(screen.asked.borrow().is_empty());
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_a_request_that_left_goes_nowhere() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            assert!(screen.button("r1", model::ButtonAction::Deny).grab_focus());
            screen
                .model
                .borrow_mut()
                .apply(StreamEvent::SessionGone { id: "s-r1".into() });
            screen.redraw();
            screen.settle(t0);
            assert_focus_dropped(&screen, t0 + SECOND);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_a_button_that_refuses_it_goes_nowhere() {
        crate::gtk_test::with_gtk(|| {
            let screen = Screen::new(&["r1", "r2"], "ls");
            let t0 = Instant::now();
            screen.settle(t0);
            assert!(screen.button("r1", model::ButtonAction::Deny).grab_focus());
            screen.redraw_with(|built| {
                for request in &built.requests {
                    for (_, button) in &request.buttons {
                        button.set_sensitive(false);
                    }
                }
            });
            screen.settle(t0);
            assert_focus_dropped(&screen, t0 + SECOND);
        });
    }

    /// A list with request r1 selected and a finished session, `done`, whose
    /// `Abrir` has the focus.
    fn screen_with_open_focused(t0: Instant) -> Screen {
        let screen = Screen::new(&["r1"], "ls");
        let StreamEvent::Snapshot(mut body) = snapshot(&["done"], "ls") else {
            unreachable!()
        };
        let mut done = body.sessions.remove(0);
        done.pending.clear();
        done.state = "terminou".into();
        done.last_event = "Stop".into();
        screen.model.borrow_mut().apply(StreamEvent::Session(done));
        screen.redraw();
        screen.settle(t0);
        screen.select("r1");
        assert!(open_button(&screen).grab_focus());
        screen
    }

    fn open_button(screen: &Screen) -> gtk4::Widget {
        fn find(widget: &gtk4::Widget) -> Option<gtk4::Widget> {
            if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
                if button.label().as_deref() == Some("Abrir") {
                    return Some(widget.clone());
                }
            }
            let mut child = widget.first_child();
            while let Some(current) = child {
                if let Some(found) = find(&current) {
                    return Some(found);
                }
                child = current.next_sibling();
            }
            None
        }
        find(screen.window.upcast_ref()).expect("an Abrir button")
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_open_returns_to_it_after_a_redraw() {
        crate::gtk_test::with_gtk(|| {
            let t0 = Instant::now();
            let screen = screen_with_open_focused(t0);
            screen.redraw();
            screen.settle(t0);
            assert_eq!(screen.focused(), Some(open_button(&screen)));
            assert_eq!(screen.marked(), ["r1"]);
            screen.press_enter(t0 + SECOND);
            assert_eq!(*screen.asked.borrow(), ["Open:s-done"]);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn focus_on_the_open_of_a_session_that_left_goes_nowhere() {
        crate::gtk_test::with_gtk(|| {
            let t0 = Instant::now();
            let screen = screen_with_open_focused(t0);
            screen.model.borrow_mut().apply(StreamEvent::SessionGone {
                id: "s-done".into(),
            });
            screen.redraw();
            screen.settle(t0);
            assert_focus_dropped(&screen, t0 + SECOND);
        });
    }

    #[test]
    fn a_redraw_sends_focus_only_to_what_held_it() {
        let deny = FocusKey::Request("r1".into(), model::ButtonAction::Deny);
        let approve = FocusKey::Request("r1".into(), model::ButtonAction::Approve);
        let other = FocusKey::Request("r2".into(), model::ButtonAction::Deny);
        let pin = FocusKey::Control("sentinel-pin".into());
        let held = |key: &FocusKey| FocusBefore::Control(Some(key.clone()));
        let all = [deny.clone(), approve.clone(), other.clone(), pin.clone()];

        assert_eq!(
            focus_destination(&held(&deny), &all),
            FocusDestination::Same(deny.clone())
        );
        assert_eq!(
            focus_destination(&held(&pin), &all),
            FocusDestination::Same(pin.clone())
        );
        // Neither another button of the request nor the same one elsewhere.
        for available in [&[approve, other, pin][..], &[]] {
            assert_eq!(
                focus_destination(&held(&deny), available),
                FocusDestination::Nowhere
            );
        }
        assert_eq!(
            focus_destination(&FocusBefore::Control(None), &all),
            FocusDestination::Nowhere
        );
        assert_eq!(
            focus_destination(&FocusBefore::CardOrNothing, &all),
            FocusDestination::SelectedCard
        );
    }

    #[test]
    fn the_clock_is_armed_once_and_removed_without_an_interval() {
        let slot = RefCell::new(None);
        let armed = || slot.borrow().as_ref().map(|source| format!("{source:?}"));
        let minute = Some(Duration::from_secs(60));

        sync_clock(&slot, None, || {});
        assert_eq!(armed(), None);
        sync_clock(&slot, minute, || {});
        let first = armed();
        assert!(first.is_some());
        // Another redraw with a card on screen keeps the running clock.
        sync_clock(&slot, minute, || {});
        assert_eq!(armed(), first);
        sync_clock(&slot, None, || {});
        assert_eq!(armed(), None);
    }
}
