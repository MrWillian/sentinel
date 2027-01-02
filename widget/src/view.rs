//! GTK tree for a [`ViewModel`](crate::model::ViewModel). No display rules live here.

use crate::agents;
use crate::model::{self, ActionButton, ButtonStyle, CodeLine, Tone, ViewModel};
use gtk4::accessible::Property;
use gtk4::prelude::*;
use std::rc::Rc;

pub type Click = Rc<dyn Fn(&str, &ActionButton)>;
pub type Tap = Rc<dyn Fn()>;
pub type Pick = Rc<dyn Fn(&str)>;

/// Clicks the view reports. The caller decides what each click does.
pub struct Handlers {
    pub request: Click,
    pub session: Click,
    pub pin: Tap,
    pub collapse: Tap,
    pub expand: Tap,
    pub close: Tap,
    pub select: Pick,
}

/// The permission card and its action buttons, kept so the window can track
/// where each card sits and which request a pointer press belongs to.
pub struct RequestCardWidgets {
    pub id: String,
    pub card: gtk4::Widget,
    pub buttons: Vec<(model::ButtonAction, gtk4::Button)>,
}

/// The expanded view tree and its permission cards.
pub struct BuiltView {
    pub root: gtk4::Widget,
    pub requests: Vec<RequestCardWidgets>,
}

fn ancestor_viewport(widget: &gtk4::Widget) -> Option<gtk4::Viewport> {
    let mut parent = widget.parent();
    while let Some(current) = parent {
        if let Some(viewport) = current.downcast_ref::<gtk4::Viewport>() {
            return Some(viewport.clone());
        }
        parent = current.parent();
    }
    None
}

/// Start of the widget name of each header and session button. The name is what
/// finds the same control again in a rebuilt tree.
pub const CONTROL_PREFIX: &str = "sentinel-";

/// Moves keyboard focus without letting the scrolled list jump to the widget.
/// Clicking a partly visible card should not scroll the button away from the
/// pointer before the release.
pub fn grab_focus_without_scroll(widget: &gtk4::Widget) -> bool {
    let viewport = ancestor_viewport(widget);
    let previous = viewport
        .as_ref()
        .map(|viewport| viewport.is_scroll_to_focus());
    if let Some(viewport) = &viewport {
        viewport.set_scroll_to_focus(false);
    }
    let focused = widget.grab_focus();
    if let (Some(viewport), Some(previous)) = (viewport, previous) {
        viewport.set_scroll_to_focus(previous);
    }
    focused
}

pub fn app_icon() -> gtk4::gdk::Texture {
    gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from_static(include_bytes!(
        "../assets/sentinel-128.png"
    )))
    .expect("ícone do app")
}

/// The drawing for 32 px or less (AD-066), for the collapsed pill.
fn app_icon_small() -> gtk4::gdk::Texture {
    gtk4::gdk::Texture::from_bytes(&gtk4::glib::Bytes::from_static(include_bytes!(
        "../assets/sentinel-small-64.png"
    )))
    .expect("ícone pequeno do app")
}

pub fn apply_window_icon(window: &libadwaita::ApplicationWindow) {
    let icon = app_icon();
    let apply = {
        let icon = icon.clone();
        move |window: &libadwaita::ApplicationWindow| {
            if let Some(surface) = window.surface() {
                if let Ok(toplevel) = surface.downcast::<gtk4::gdk::Toplevel>() {
                    toplevel.set_icon_list(std::slice::from_ref(&icon));
                }
            }
        }
    };
    apply(window);
    window.connect_realize(apply);
}

pub fn build(vm: &ViewModel, handlers: &Handlers, _selected: Option<&str>) -> gtk4::Widget {
    build_with_notices(vm, handlers, _selected, &[])
}

/// [`Self::build`] with the integration notice lines of the expanded header.
pub fn build_with_notices(
    vm: &ViewModel,
    handlers: &Handlers,
    _selected: Option<&str>,
    integration_notices: &[String],
) -> gtk4::Widget {
    build_with_cards(vm, handlers, integration_notices).root
}

/// Builds the expanded view and returns its permission cards for hit testing
/// and position tracking.
pub fn build_with_cards(
    vm: &ViewModel,
    handlers: &Handlers,
    integration_notices: &[String],
) -> BuiltView {
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    root.add_css_class("sentinel");
    root.set_hexpand(true);
    let header_block = header(&vm.header, handlers);
    append_integration_notices(&header_block, integration_notices);
    root.append(&header_block);
    root.append(&summary_row(&vm.header.summary));
    let mut requests = Vec::new();
    if let Some(title) = vm.empty {
        root.append(&empty_page(title));
    } else {
        for group in &vm.groups {
            root.append(&group_block_with(group, handlers, &mut requests));
        }
    }
    BuiltView {
        root: root.upcast(),
        requests,
    }
}

/// Widest the collapsed pill may be: the expanded window's width (AD-024,
/// AD-036). The window shrinks to the pill, so the pill itself has to stop here
/// and end in `…` instead of widening the window past the expanded one.
pub const PILL_MAX_WIDTH: i32 = 340;

/// Characters the pill text may take before it ellipsizes. The model already
/// drops whole parts to fit [`model::PILL_BUDGET_CHARS`] (AD-036), so this is
/// the last resort for the two parts that never drop, and it matches the budget
/// measured against the 340 px of the expanded window.
///
/// Measured on this host with the stylesheet loaded (the `.pill` padding and
/// border are part of the width): 39 characters gave 362 px, 38 → 354, 37 → 346,
/// 36 → 340 or less. Without the stylesheet the same pill under-reports by
/// ~26 px, which is why the host test loads `style.css`.
const PILL_MAX_CHARS: i32 = model::PILL_BUDGET_CHARS as i32;
/// Width cap for a session name or place, so a long one cannot widen the window.
const NAME_MAX_CHARS: i32 = 24;
const AGENT_MAX_CHARS: i32 = 12;

pub fn build_pill(vm: &ViewModel, handlers: &Handlers) -> gtk4::Widget {
    // A click expands the widget, so assistive tech sees a button.
    let pill = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .accessible_role(gtk4::AccessibleRole::Button)
        .build();
    pill.add_css_class("pill");
    // The pill keeps the width of its own content, but never past the expanded
    // window: the window shrinks to it, so this is what keeps it under 340.
    pill.set_halign(gtk4::Align::Start);
    pill.set_hexpand(false);
    // Amber only with a pending request (AD-051): `.hot` paints it.
    if vm.pill.tone == Tone::Warning {
        pill.add_css_class("hot");
    }
    // The pulse resumes where it was when the pill is rebuilt (V3-04).
    if let Some(ms) = vm.pill.pulse_ms {
        arriving(&pill, ms);
    }
    let icon = gtk4::Image::from_paintable(Some(&app_icon_small()));
    icon.set_pixel_size(32);
    icon.add_css_class("pill-icon");
    icon.set_valign(gtk4::Align::Center);
    pill.append(&icon);

    // One label for the whole text, so the ellipsis can land anywhere in it,
    // and the pending part stays bold through markup.
    let mut markup = String::new();
    for (index, (part, bold)) in vm.pill.text_parts.iter().enumerate() {
        if index > 0 {
            markup.push_str(" · ");
        }
        if *bold {
            markup.push_str("<b>");
            markup.push_str(&escape_markup(part));
            markup.push_str("</b>");
        } else {
            markup.push_str(&escape_markup(part));
        }
    }
    let label = gtk4::Label::new(None);
    label.set_markup(&markup);
    label.set_valign(gtk4::Align::Center);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_max_width_chars(PILL_MAX_CHARS);
    label.set_single_line_mode(true);
    // Only finished sessions: the icon alone, without text (AD-051).
    if vm.pill.icon_only {
        // No text to name it, so the pill is named for the screen reader.
        pill.update_property(&[Property::Label("Sentinel")]);
    } else {
        pill.append(&label);
        let plain: Vec<&str> = vm.pill.text_parts.iter().map(|(t, _)| t.as_str()).collect();
        pill.update_property(&[Property::Label(&plain.join(", "))]);
    }
    // When the ladder dropped a part, the tooltip carries the full text, so the
    // hidden count is still reachable (AD-036).
    if let Some(full) = &vm.pill.tooltip {
        pill.set_tooltip_text(Some(full));
    }

    let click = gtk4::GestureClick::new();
    let on_expand = Rc::clone(&handlers.expand);
    click.connect_released(move |_, _, _, _| on_expand());
    pill.add_controller(click);
    pill.upcast()
}

/// The drag area of the collapsed window, which has no header: the pill itself
/// (WID-42). It moves with the pin on or off (AD-075), and its click still
/// expands.
pub fn pill_area(pill: &gtk4::Widget, pinned: bool) -> gtk4::Widget {
    let area = drag_area(pill, model::window_draggable(pinned, true));
    area.add_css_class("pill-surface");
    area
}

fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Whether a region can be dragged to move the window. The decision is the
/// model's ([`model::HeaderView::draggable`]); the view only reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    Moves,
    Locked,
}

/// The pin keeps the window above others (`_NET_WM_STATE_ABOVE`, in `ui.rs`)
/// and locks the expanded window's position, so this decides which widget wraps
/// the draggable region.
pub fn drag(draggable: bool) -> Drag {
    if draggable {
        Drag::Moves
    } else {
        Drag::Locked
    }
}

/// Wraps `child` in a drag area, or in a plain box when the pin locks the
/// window. Both look the same; only the draggable one responds to a drag.
pub fn drag_area(child: &gtk4::Widget, draggable: bool) -> gtk4::Widget {
    match drag(draggable) {
        Drag::Moves => {
            let handle = gtk4::WindowHandle::new();
            handle.set_hexpand(true);
            handle.set_child(Some(child));
            handle.upcast()
        }
        Drag::Locked => {
            let boxed = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            boxed.set_hexpand(true);
            boxed.append(child);
            boxed.upcast()
        }
    }
}

fn header(header: &model::HeaderView, handlers: &Handlers) -> gtk4::Box {
    let block = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    block.add_css_class("sentinel-header");

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);

    // The dot, title and count are the drag area. A handle takes the press for
    // the whole width it covers, so the buttons stay outside it. With the pin on
    // this is a plain box instead, which keeps the window where it is.
    let drag = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    drag.set_hexpand(true);
    // Same texture as the window icon and the empty page (AD-066), at 34 px.
    let icon = gtk4::Image::from_paintable(Some(&app_icon()));
    icon.set_pixel_size(34);
    icon.set_valign(gtk4::Align::Center);
    icon.set_accessible_role(gtk4::AccessibleRole::Presentation);
    drag.append(&icon);

    let title = gtk4::Label::new(Some("Sentinel"));
    title.add_css_class("heading");
    title.set_halign(gtk4::Align::Start);
    // The row is as tall as the buttons; centring the text keeps it on their line.
    title.set_valign(gtk4::Align::Center);
    drag.append(&title);

    let dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    dot.add_css_class("dot");
    dot.add_css_class(if header.connected { "accent" } else { "dim" });
    dot.set_valign(gtk4::Align::Center);
    drag.append(&dot);

    row.append(&drag_area(drag.upcast_ref(), header.draggable));

    let pin = gtk4::Button::builder()
        .icon_name("view-pin-symbolic")
        .tooltip_text("Fixar: trava a posição e mantém no topo")
        .build();
    pin.set_widget_name(&format!("{CONTROL_PREFIX}pin"));
    pin.add_css_class("flat");
    pin.set_valign(gtk4::Align::Center);
    pin.update_property(&[Property::Label("Fixar: trava a posição e mantém no topo")]);
    if header.pinned {
        pin.add_css_class("accent");
    }
    let on_pin = Rc::clone(&handlers.pin);
    pin.connect_clicked(move |_| on_pin());
    row.append(&pin);

    let collapse = gtk4::Button::builder()
        .icon_name("pan-down-symbolic")
        .tooltip_text("Recolher")
        .build();
    collapse.set_widget_name(&format!("{CONTROL_PREFIX}collapse"));
    collapse.add_css_class("flat");
    collapse.set_valign(gtk4::Align::Center);
    collapse.update_property(&[Property::Label("Recolher")]);
    let on_collapse = Rc::clone(&handlers.collapse);
    collapse.connect_clicked(move |_| on_collapse());
    row.append(&collapse);

    // Ends the widget for good. Distinct from the session card's `×`, which
    // only dismisses that session.
    let close = gtk4::Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text("Fechar o widget")
        .build();
    close.set_widget_name(&format!("{CONTROL_PREFIX}close"));
    close.add_css_class("flat");
    close.set_valign(gtk4::Align::Center);
    close.update_property(&[Property::Label("Fechar o widget")]);
    let on_close = Rc::clone(&handlers.close);
    close.connect_clicked(move |_| on_close());
    row.append(&close);
    block.append(&row);

    if let Some(down) = header.down_text {
        let label = gtk4::Label::new(Some(down));
        label.add_css_class("warning");
        label.set_halign(gtk4::Align::Start);
        block.append(&label);
    }
    block
}

fn append_integration_notices(block: &gtk4::Box, integration_notices: &[String]) {
    for notice in integration_notices {
        let label = gtk4::Label::new(Some(notice));
        label.add_css_class("integration-notice");
        label.set_halign(gtk4::Align::Start);
        label.set_wrap(true);
        label.set_xalign(0.0);
        block.append(&label);
    }
}

/// The agent label beside a card name, with the observe reason as tooltip when present.
fn agent_label_widget(session: &model::SessionView) -> Option<gtk4::Label> {
    let text = session.agent.as_deref()?;
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("agent-label");
    label.set_valign(gtk4::Align::Center);
    label.set_single_line_mode(true);
    // Only a name the widget does not know can be long enough to be cut.
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_max_width_chars(AGENT_MAX_CHARS);
    if let Some(reason) = &session.observe_reason {
        label.set_tooltip_text(Some(reason));
    }
    Some(label)
}

/// The name the symbol carries as its accessible label and tooltip (ORI-05).
fn symbol_accessible_name(session: &model::SessionView) -> &str {
    model::symbol_name(session).unwrap_or_default()
}

/// The agent's symbol (ORI-01), named for the tooltip and the screen reader,
/// with the state in a dot on its corner when `tone` is given. A system that
/// cannot decode the drawing shows the name instead.
fn symbol_widget(session: &model::SessionView, size: i32, tone: Option<Tone>) -> gtk4::Widget {
    symbol_widget_on(session, size, tone, agents::Surface::Card)
}

/// The symbol drawn on the surface that holds it: the card or the amber
/// request band, which needs the high-contrast tile in the dark theme.
fn symbol_widget_on(
    session: &model::SessionView,
    size: i32,
    tone: Option<Tone>,
    surface: agents::Surface,
) -> gtk4::Widget {
    let name = symbol_accessible_name(session);
    let dark = libadwaita::StyleManager::default().is_dark();
    let drawing: gtk4::Widget = match session
        .symbol
        .and_then(|s| agents::texture_on(s, dark, surface))
    {
        Some(texture) => {
            let image = gtk4::Image::from_paintable(Some(&texture));
            image.set_pixel_size(size);
            image.update_property(&[Property::Label(name)]);
            image.upcast()
        }
        None => {
            let label = gtk4::Label::new(Some(name));
            label.add_css_class("agent-label");
            label.upcast()
        }
    };
    drawing.set_tooltip_text(Some(name));
    let symbol = gtk4::Overlay::new();
    symbol.add_css_class("symbol");
    symbol.set_child(Some(&drawing));
    symbol.set_halign(gtk4::Align::Start);
    symbol.set_valign(gtk4::Align::Start);
    if let Some(tone) = tone {
        let dot = gtk4::Box::builder()
            .accessible_role(gtk4::AccessibleRole::Img)
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::End)
            .tooltip_text(&session.label)
            .build();
        dot.add_css_class("dot");
        if tone != Tone::Neutral {
            dot.add_css_class(tone_class(tone));
        }
        dot.update_property(&[Property::Label(&session.label)]);
        symbol.add_overlay(&dot);
    }
    symbol.upcast()
}

/// Not libadwaita's `.dim-label`: that one fades the text to 55% and takes it
/// below the approved `Dim` token.
const SECOND_LINE_CLASS: &str = "second-line";

/// `<lugar> · <tempo>` (ORI-06): the place is cut with `…`, the time never is.
fn second_line_widget(session: &model::SessionView) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let (place, time) = model::second_line(session);
    if let Some(place) = place {
        row.append(&place_label(place));
    }
    let time = gtk4::Label::new(Some(&time));
    time.add_css_class(SECOND_LINE_CLASS);
    time.set_single_line_mode(true);
    row.append(&time);
    row
}

fn place_label(place: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(place));
    label.add_css_class(SECOND_LINE_CLASS);
    label.set_halign(gtk4::Align::Start);
    label.set_xalign(0.0);
    label.set_single_line_mode(true);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_max_width_chars(NAME_MAX_CHARS);
    label
}

/// `Só observação neste agente` in the place of the decision buttons, with the reason as tooltip.
fn observe_line_widget(session: &model::SessionView) -> Option<gtk4::Label> {
    if !session.observe_only {
        return None;
    }
    let label = gtk4::Label::new(Some(model::OBSERVE_LINE));
    label.add_css_class("observe-line");
    label.set_halign(gtk4::Align::Start);
    label.set_xalign(0.0);
    label.set_wrap(true);
    if let Some(reason) = &session.observe_reason {
        label.set_tooltip_text(Some(reason));
    }
    Some(label)
}

/// The three counters under the header (V3-03). Amber only while someone waits.
fn summary_row(summary: &model::SummaryView) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.add_css_class("summary");
    row.set_homogeneous(true);
    let chips = [
        (
            summary.attention,
            summary.attention_label(),
            summary.attention_highlighted(),
        ),
        (summary.running, summary.running_label(), false),
        (summary.ready, summary.ready_label(), false),
    ];
    for (count, label, attention) in chips {
        let chip = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        chip.add_css_class("summary-chip");
        if attention {
            chip.add_css_class("attention");
        }
        let number = gtk4::Label::new(Some(&count.to_string()));
        number.add_css_class("count");
        number.set_halign(gtk4::Align::Start);
        let text = gtk4::Label::new(Some(label));
        text.set_halign(gtk4::Align::Start);
        text.set_wrap(true);
        text.set_xalign(0.0);
        chip.append(&number);
        chip.append(&text);
        row.append(&chip);
    }
    row
}

fn empty_page(title: &str) -> libadwaita::StatusPage {
    libadwaita::StatusPage::builder()
        .paintable(&app_icon())
        .title(title)
        .build()
}

/// A session whose only card is its permission request: the session is asking
/// (the amber group), so the request card already carries its name and state in
/// the band and there is no row above it. A request held after it was answered
/// sits on a session in another state; that one keeps its normal card.
fn request_only(session: &model::SessionView, tone: Tone) -> bool {
    tone == Tone::Warning && !session.requests.is_empty()
}

/// A group made only of permission cards has no title: the amber band of each
/// card already says `Pede permissão`, as in the mockup.
fn group_has_title(group: &model::GroupView) -> bool {
    group
        .sessions
        .iter()
        .any(|session| !request_only(session, group.tone))
}

// Frozen tests still call the old signatures; production uses the `_with` forms.
#[cfg(test)]
fn group_block(
    group: &model::GroupView,
    handlers: &Handlers,
    _selected: Option<&str>,
) -> gtk4::Box {
    let mut requests = Vec::new();
    group_block_with(group, handlers, &mut requests)
}

fn group_block_with(
    group: &model::GroupView,
    handlers: &Handlers,
    requests: &mut Vec<RequestCardWidgets>,
) -> gtk4::Box {
    let block = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    block.add_css_class("group");
    if group_has_title(group) {
        let title = gtk4::Label::new(Some(group.title));
        title.add_css_class("caption-heading");
        title.add_css_class(tone_class(group.tone));
        title.set_halign(gtk4::Align::Start);
        block.append(&title);
    }
    for session in &group.sessions {
        block.append(&session_card_with(session, group.tone, handlers, requests));
    }
    block
}

fn session_card_with(
    session: &model::SessionView,
    tone: Tone,
    handlers: &Handlers,
    requests: &mut Vec<RequestCardWidgets>,
) -> gtk4::Box {
    if session.layout == model::CardLayout::Compact {
        // A finished session never holds a pending request (the model puts it
        // in the amber group), so the early return drops no request card.
        debug_assert!(session.requests.is_empty());
        return done_card(session, tone, handlers);
    }
    if request_only(session, tone) {
        // The request card already carries the session name and the state in
        // its amber band (V3-04), as in the mockup: no session row above it.
        // Nothing is lost: a session that is asking has no actions (only
        // `esperando` and `terminou` have them) and its subtitle is the band.
        debug_assert!(session.actions.is_empty());
        let stack = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        if let Some(line) = observe_line_widget(session) {
            stack.append(&line);
        }
        for request in &session.requests {
            stack.append(&request_card_with(request, session, handlers, requests));
        }
        return stack;
    }
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    card.add_css_class("card");
    card.add_css_class("session");

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    row.append(&symbol_widget(session, 32, Some(tone)));

    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    text.set_hexpand(true);
    let name_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    name_row.set_hexpand(true);
    let name = gtk4::Label::new(Some(&session.name));
    name.add_css_class("heading");
    name.set_halign(gtk4::Align::Start);
    name.set_hexpand(true);
    name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    name.set_max_width_chars(NAME_MAX_CHARS);
    name_row.append(&name);
    if let Some(agent) = agent_label_widget(session) {
        name_row.append(&agent);
    }
    text.append(&name_row);
    text.append(&second_line_widget(session));
    // The excerpt always takes two lines on the card width (AD-045). Without
    // output the two lines above say enough: the state is in the group title
    // and in the dot.
    if let Some(excerpt) = &session.excerpt {
        text.append(&crate::tail_text::TailText::new(
            excerpt,
            if tone == Tone::Warning {
                "warning"
            } else {
                "dim-label"
            },
        ));
    }
    row.append(&text);

    // The actions split by place: `×` sits in the top-right corner beside the
    // name, flat and aligned to the top so it reads as a corner control and not
    // as a block the height of the text; `Abrir` gets a row of its own below
    // (AD-040 keeps `×` off the waiting card, and the model decides that).
    let mut below: Vec<&model::ActionButton> = Vec::new();
    for action in &session.actions {
        if action.action == model::ButtonAction::Dismiss {
            let button = card_action_button(session, action, handlers);
            button.add_css_class("flat");
            button.set_valign(gtk4::Align::Start);
            row.append(&button);
        } else {
            below.push(action);
        }
    }
    card.append(&row);
    if let Some(line) = observe_line_widget(session) {
        card.append(&line);
    }

    for action in below {
        let button = card_action_button(session, action, handlers);
        button.set_hexpand(true);
        button.set_halign(gtk4::Align::Fill);
        card.append(&button);
    }
    for request in &session.requests {
        card.append(&request_card_with(request, session, handlers, requests));
    }
    card
}

/// The finished card (V3-02, ORI-11): the symbol, the name cut with `…` over the
/// second line, then `Abrir` and `×`, which go through the same handler as before.
fn done_card(session: &model::SessionView, tone: Tone, handlers: &Handlers) -> gtk4::Box {
    let card = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    card.add_css_class("card");
    card.add_css_class("session");
    card.add_css_class("done");

    let symbol = symbol_widget(session, 32, Some(tone));
    symbol.set_valign(gtk4::Align::Center);
    card.append(&symbol);

    // The actions share the line of the name only, so the second line has the
    // card's width and the workspace stays readable beside them.
    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    text.set_hexpand(true);
    text.set_valign(gtk4::Align::Center);
    let name_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    name_row.set_hexpand(true);
    name_row.append(&done_name_label(session));
    if let Some(agent) = agent_label_widget(session) {
        name_row.append(&agent);
    }
    for action in &session.actions {
        let button = card_action_button(session, action, handlers);
        button.add_css_class("flat");
        button.set_valign(gtk4::Align::Center);
        name_row.append(&button);
    }
    text.append(&name_row);
    text.append(&second_line_widget(session));
    if let Some(line) = observe_line_widget(session) {
        text.append(&line);
    }
    card.append(&text);
    card
}

fn done_name_label(session: &model::SessionView) -> gtk4::Label {
    let name = gtk4::Label::new(Some(&session.name));
    name.add_css_class("heading");
    name.set_halign(gtk4::Align::Start);
    name.set_hexpand(true);
    name.set_xalign(0.0);
    name.set_single_line_mode(true);
    name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    name.set_max_width_chars(NAME_MAX_CHARS);
    name
}

/// The permission card (V3-04): an amber band with `Pede permissão` and the
/// time, the session name, the whole body in a mono block (AD-020) and the three
/// buttons. The border and glow come from `.request-card` in the stylesheet.
// Frozen tests still call the old signature; production uses `request_card_with`.
#[cfg(test)]
fn request_card(
    request: &model::RequestView,
    session: &model::SessionView,
    handlers: &Handlers,
    _selected: Option<&str>,
) -> gtk4::Box {
    let mut requests = Vec::new();
    request_card_with(request, session, handlers, &mut requests)
}

fn request_card_with(
    request: &model::RequestView,
    session: &model::SessionView,
    handlers: &Handlers,
    requests: &mut Vec<RequestCardWidgets>,
) -> gtk4::Box {
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    card.add_css_class("request-card");
    card.set_focusable(true);
    card.set_focus_on_click(false);
    // Clip the band to the rounded corners.
    card.set_overflow(gtk4::Overflow::Hidden);
    let id = request.id.clone();
    let on_select = Rc::clone(&handlers.select);
    let focus = gtk4::EventControllerFocus::new();
    focus.connect_enter(move |_| on_select(&id));
    card.add_controller(focus);
    let id = request.id.clone();
    let on_select = Rc::clone(&handlers.select);
    let click = gtk4::GestureClick::new();
    click.connect_pressed(move |gesture, _, _, _| {
        let card = gesture.widget();
        grab_focus_without_scroll(&card);
        on_select(&id);
    });
    card.add_controller(click);
    if let Some(ms) = request.pulse_ms {
        arriving(&card, ms);
    }

    let band = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    band.add_css_class("request-band");
    let symbol = symbol_widget_on(session, 28, None, agents::Surface::Amber);
    symbol.set_valign(gtk4::Align::Center);
    band.append(&symbol);
    let label = gtk4::Label::new(Some("⚠ Pede permissão"));
    label.set_halign(gtk4::Align::Start);
    label.set_hexpand(true);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    band.append(&label);
    if !request.request_time.is_empty() {
        let time = gtk4::Label::new(Some(&request.request_time));
        time.set_halign(gtk4::Align::End);
        band.append(&time);
    }
    card.append(&band);

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    body.add_css_class("request-body");
    let name_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let name = gtk4::Label::new(Some(&session.name));
    name.add_css_class("heading");
    name.set_halign(gtk4::Align::Start);
    name.set_hexpand(true);
    name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    name.set_max_width_chars(NAME_MAX_CHARS);
    name_row.append(&name);
    if let Some(agent) = agent_label_widget(session) {
        name_row.append(&agent);
    }
    body.append(&name_row);
    // The time is in the band; only the place goes under the name.
    if let Some(place) = &session.place {
        body.append(&place_label(place));
    }
    if let Some(notice) = request.notice {
        let label = gtk4::Label::new(Some(notice));
        label.set_halign(gtk4::Align::Start);
        body.append(&label);
    }
    if !request.lines.is_empty() {
        body.append(&code_block(&request.lines));
    }
    let mut button_widgets = Vec::new();
    if !request.buttons.is_empty() {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        row.set_homogeneous(true);
        row.set_margin_top(8);
        for action in &request.buttons {
            let button = action_button(action);
            let request_id = request.id.clone();
            let focus_id = request.id.clone();
            let on_select = Rc::clone(&handlers.select);
            let button_focus = gtk4::EventControllerFocus::new();
            button_focus.connect_enter(move |_| on_select(&focus_id));
            button.add_controller(button_focus);
            let action_kind = action.action;
            let action = action.clone();
            let on_request = Rc::clone(&handlers.request);
            button.connect_clicked(move |_| on_request(&request_id, &action));
            button_widgets.push((action_kind, button.clone()));
            row.append(&button);
        }
        body.append(&row);
    }
    card.append(&body);
    requests.push(RequestCardWidgets {
        id: request.id.clone(),
        card: card.clone().upcast(),
        buttons: button_widgets,
    });
    card
}

/// Technique A (spike): `.arriving` plays the `arrive` keyframes three times,
/// and a negative `animation-delay` equal to the time already elapsed resumes
/// the pulse where it was when the card is rebuilt. After the third pulse GTK
/// stops by itself; the model returns `None` by then and the class is not set.
#[allow(deprecated)]
fn arriving(card: &impl IsA<gtk4::Widget>, elapsed_ms: u32) {
    card.add_css_class("arriving");
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&format!(
        ".arriving {{ animation-delay: -{elapsed_ms}ms; }}"
    ));
    card.style_context()
        .add_provider(&provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
}

fn code_block(lines: &[CodeLine]) -> gtk4::Box {
    let block = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    block.add_css_class("code-block");
    // Take the card's whole useful width; the card grows downwards instead.
    block.set_hexpand(true);
    for line in lines {
        block.append(&code_line(line));
    }
    block
}

/// The palette colour of the tool name in a code block. It has to be one of
/// `sentinel_*` (so a theme switch resolves the other theme's cyan) and keep
/// at least 4.5:1 as text on the code surface in both themes.
const CODE_TOOL_COLOR: &str = "sentinel_cyan";

/// One body line. Tool and text share a single wrapping label so the tool can
/// never take room from the text: the label always gets the full block width,
/// breaks on word (and on character when a word does not fit) and never
/// ellipsizes (AD-020).
fn code_line(line: &CodeLine) -> gtk4::Label {
    let (tone, spans) = code_line_style(line);
    let text = if line.warning || line.tool.is_none() {
        line.text.clone()
    } else {
        match &line.tool {
            Some(tool) if !line.text.is_empty() => format!("{tool} · {}", line.text),
            Some(tool) => tool.clone(),
            None => line.text.clone(),
        }
    };
    let expand = line.warning || line.tool.is_none() || !line.text.is_empty();
    mono_label(&text, tone, expand, &spans)
}

/// The CSS classes and Pango colour spans a code line uses. The tool name
/// takes the palette cyan, both when it is alone (`tool` class, resolved by
/// `style.css`) and when it shares the label with the command (`spans`).
fn code_line_style(line: &CodeLine) -> (&'static str, Vec<(usize, usize, &'static str)>) {
    if line.warning {
        return ("warning", Vec::new());
    }
    match &line.tool {
        Some(tool) if !line.text.is_empty() => ("none", vec![(0, tool.len(), CODE_TOOL_COLOR)]),
        Some(_) => ("tool", Vec::new()),
        None => ("none", Vec::new()),
    }
}

/// `spans` are byte ranges painted with a theme colour name.
fn mono_label(text: &str, tone: &str, expand: bool, spans: &[(usize, usize, &str)]) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("monospace");
    label.add_css_class("code-line");
    if tone != "none" {
        label.add_css_class(tone);
    }
    label.set_valign(gtk4::Align::Start);
    label.set_hexpand(expand);
    if expand {
        // Fill, not Start: a Start-aligned label only gets its natural width,
        // so a wrapping line broke long before the block's edge.
        label.set_halign(gtk4::Align::Fill);
        label.set_wrap(true);
        label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        label.set_xalign(0.0);
    } else {
        label.set_halign(gtk4::Align::Start);
    }
    if !spans.is_empty() {
        // The theme colours only resolve once the label is attached to a
        // displayed tree, so the span attributes are applied on `map`. A theme
        // switch rebuilds the tree, which maps the label again, so the tool
        // takes the other theme's palette cyan without a second hook here.
        let spans: Vec<(u32, u32, String)> = spans
            .iter()
            .map(|(start, end, color)| (*start as u32, *end as u32, (*color).to_string()))
            .collect();
        label.connect_map(move |label| {
            let attrs = gtk4::pango::AttrList::new();
            for (start, end, color) in &spans {
                let rgba = theme_color(label.upcast_ref(), color);
                let mut attr = gtk4::pango::AttrColor::new_foreground(
                    (rgba.red() * 65535.0) as u16,
                    (rgba.green() * 65535.0) as u16,
                    (rgba.blue() * 65535.0) as u16,
                );
                attr.set_start_index(*start);
                attr.set_end_index(*end);
                attrs.insert(attr);
            }
            label.set_attributes(Some(&attrs));
        });
    }
    label
}

/// Resolves a theme colour (`accent_color`, `warning_color`…) for Pango markup,
/// falling back to the widget's current colour when the theme lacks that name.
fn theme_color(widget: &gtk4::Widget, name: &str) -> gtk4::gdk::RGBA {
    let context = widget.style_context();
    context
        .lookup_color(name)
        .unwrap_or_else(|| gtk4::prelude::StyleContextExt::color(&context))
}

fn action_button(action: &ActionButton) -> gtk4::Button {
    let button = gtk4::Button::with_label(action.label);
    button.set_tooltip_text(Some(&action.tooltip));
    button.update_property(&[Property::Label(&action.tooltip)]);
    match action.style {
        ButtonStyle::Suggested => {
            button.add_css_class("suggested-action");
        }
        ButtonStyle::Destructive => {
            button.add_css_class("destructive-action");
        }
        ButtonStyle::Plain => {}
    }
    button
}

/// An action button wired to the session it belongs to, so a click on `Abrir`
/// or `×` reaches the same handler the card always used.
fn card_action_button(
    session: &model::SessionView,
    action: &model::ActionButton,
    handlers: &Handlers,
) -> gtk4::Button {
    let button = action_button(action);
    button.set_widget_name(&format!(
        "{CONTROL_PREFIX}{:?}-{}",
        action.action, session.id
    ));
    let session_id = session.id.clone();
    let action = action.clone();
    let on_session = Rc::clone(&handlers.session);
    button.connect_clicked(move |_| on_session(&session_id, &action));
    button
}

fn tone_class(tone: Tone) -> &'static str {
    match tone {
        Tone::Warning => "warning",
        Tone::Accent => "accent",
        Tone::Success => "success",
        Tone::Neutral => "dim-label",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_of(state: &str, with_request: bool) -> model::SessionView {
        let mut session = model::SessionView {
            id: state.to_string(),
            name: state.to_string(),
            label: String::new(),
            elapsed: String::new(),
            snippet: None,
            requests: Vec::new(),
            subtitle: String::new(),
            excerpt: None,
            layout: model::CardLayout::Output,
            actions: Vec::new(),
            running: false,
            rank: 0,
            since: std::time::SystemTime::UNIX_EPOCH,
            agent: None,
            observe_only: false,
            observe_reason: None,
            symbol: None,
            place: None,
        };
        if with_request {
            session.requests.push(model::RequestView {
                id: "r".to_string(),
                title: String::new(),
                body: String::new(),
                lines: Vec::new(),
                subtitle: String::new(),
                request_time: String::new(),
                buttons: Vec::new(),
                notice: None,
                pulse_ms: None,
            });
        }
        session
    }

    fn group_of(tone: Tone, sessions: Vec<model::SessionView>) -> model::GroupView {
        model::GroupView {
            title: "GRUPO",
            tone,
            sessions,
        }
    }

    #[test]
    fn a_group_of_only_permission_cards_has_no_title() {
        let only = group_of(Tone::Warning, vec![view_of("a", true), view_of("b", true)]);
        assert!(!group_has_title(&only));
        let mixed = group_of(Tone::Warning, vec![view_of("a", true), view_of("b", false)]);
        assert!(group_has_title(&mixed));
        assert!(group_has_title(&group_of(
            Tone::Neutral,
            vec![view_of("c", false)]
        )));
        assert!(!group_has_title(&group_of(Tone::Warning, Vec::new())));
    }

    #[test]
    fn only_an_asking_session_drops_its_row_above_the_request() {
        // Asking with a request: the card alone, no session row.
        assert!(request_only(&view_of("a", true), Tone::Warning));
        // A request held after the answer sits on a running or waiting session,
        // which keeps its row (and its `Abrir`), so its group keeps the title.
        assert!(!request_only(&view_of("r", true), Tone::Neutral));
        assert!(!request_only(&view_of("w", true), Tone::Accent));
        assert!(group_has_title(&group_of(
            Tone::Neutral,
            vec![view_of("r", true)]
        )));
        assert!(!request_only(&view_of("a", false), Tone::Warning));
    }

    /// The structural proof of the same rules on the built tree: the asking
    /// session is the request card and nothing else, and the group has no title.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn the_asking_session_is_only_the_request_card() {
        crate::gtk_test::with_gtk(|| {
            let handlers = Handlers {
                request: Rc::new(|_, _| {}),
                session: Rc::new(|_, _| {}),
                pin: Rc::new(|| {}),
                collapse: Rc::new(|| {}),
                expand: Rc::new(|| {}),
                close: Rc::new(|| {}),
                select: Rc::new(|_| {}),
            };
            let group = group_of(Tone::Warning, vec![view_of("a", true)]);
            let block = group_block(&group, &handlers, None);
            let first = block.first_child().expect("a child");
            assert!(
                first
                    .first_child()
                    .is_some_and(|card| card.has_css_class("request-card")),
                "the first child holds the request card"
            );
            assert!(!first.has_css_class("caption-heading"), "no group title");
            assert!(!first.has_css_class("session"), "no session row");
            assert_eq!(block.observe_children().n_items(), 1);
        });
    }

    #[test]
    fn the_drag_decision_comes_from_the_model() {
        // The view maps the model's flag: `draggable: false` (the pin on) locks
        // the window, and the model is what decides that (AD-029).
        assert_eq!(drag(model::draggable(true)), Drag::Locked);
        assert_eq!(drag(model::draggable(false)), Drag::Moves);
    }

    /// Walks the tree built for a header and reports whether it holds a
    /// `GtkWindowHandle`. This is the structural proof for the screen test:
    /// with the pin on the widget has no drag handle at all.
    fn has_window_handle(widget: &gtk4::Widget) -> bool {
        if widget.type_().name() == "GtkWindowHandle" {
            return true;
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if has_window_handle(&current) {
                return true;
            }
            child = current.next_sibling();
        }
        false
    }

    fn header_for(pinned: bool) -> gtk4::Widget {
        let header = model::HeaderView {
            connected: true,
            summary: model::SummaryView::default(),
            down_text: None,
            pinned,
            draggable: model::draggable(pinned),
        };
        let handlers = Handlers {
            request: Rc::new(|_, _| {}),
            session: Rc::new(|_, _| {}),
            pin: Rc::new(|| {}),
            collapse: Rc::new(|| {}),
            expand: Rc::new(|| {}),
            close: Rc::new(|| {}),
            select: Rc::new(|_| {}),
        };
        super::header(&header, &handlers).upcast()
    }

    /// Building a widget tree needs an initialised GTK and a display, so this
    /// cannot run in the container build; on the host it is the check that the
    /// tree really drops the handle when the pin is on.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn a_pinned_header_has_no_window_handle() {
        // On the shared GTK thread, so it can run beside the pill test.
        crate::gtk_test::with_gtk(|| {
            assert!(
                has_window_handle(&header_for(false)),
                "the unpinned header must be draggable"
            );
            assert!(
                !has_window_handle(&header_for(true)),
                "the pinned header must not be draggable"
            );
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored under Xvfb"]
    fn the_pinned_pill_has_a_drag_handle_and_the_pinned_header_has_none() {
        crate::gtk_test::with_gtk(|| {
            for pinned in [true, false] {
                let pill = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                let area = pill_area(pill.upcast_ref(), pinned);
                assert!(has_window_handle(&area), "pill with pinned={pinned}");
                assert!(area.has_css_class("pill-surface"));
            }
            assert!(!has_window_handle(&header_for(true)), "pinned header");
        });
    }

    /// AD-036: the collapsed window shrinks to the pill, so the pill itself has
    /// to stay inside the expanded width. Needs a display for the font metrics.
    ///
    /// The stylesheet is loaded here because `.pill` carries the padding and the
    /// border: measuring without it under-reports the width by ~26 px, which is
    /// the difference between a passing and a failing window.
    ///
    /// Runs on the shared GTK thread (see `crate::gtk_test`), so it can run in
    /// the same `cargo test` invocation as the other GTK tests.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn the_pill_stays_within_the_expanded_width() {
        crate::gtk_test::with_gtk(|| {
            let css = gtk4::CssProvider::new();
            css.load_from_data(include_str!("style.css"));
            gtk4::style_context_add_provider_for_display(
                &gtk4::gdk::Display::default().expect("display"),
                &css,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            let handlers = Handlers {
                request: Rc::new(|_, _| {}),
                session: Rc::new(|_, _| {}),
                pin: Rc::new(|| {}),
                collapse: Rc::new(|| {}),
                expand: Rc::new(|| {}),
                close: Rc::new(|| {}),
                select: Rc::new(|_| {}),
            };
            // The widest case: all four parts, two digits each. Built through the
            // model, so the parts the ladder drops are the ones actually measured.
            let vm = ViewModel {
                header: model::HeaderView {
                    connected: true,
                    summary: model::SummaryView::default(),
                    down_text: None,
                    pinned: true,
                    draggable: model::draggable(true),
                },
                groups: Vec::new(),
                sessions: Vec::new(),
                empty: None,
                pill: model::pill_view(12, 10, 11, true),
            };
            let pill = build_pill(&vm, &handlers);
            let (_, natural, _, _) = pill.measure(gtk4::Orientation::Horizontal, -1);
            assert!(
                natural <= PILL_MAX_WIDTH,
                "pill measured {natural} px, over the {PILL_MAX_WIDTH} px of the expanded window"
            );
            // And the two parts that never drop still fit on their own.
            assert!(vm.pill.text_parts.len() >= 2);
            assert!(
                vm.pill
                    .text_parts
                    .iter()
                    .any(|(t, _)| t.ends_with("esperando")),
                "waiting must never be dropped: {:?}",
                vm.pill.text_parts
            );
            // AD-036: the full text, including what was dropped, reaches the widget
            // as the pill's tooltip, so the hidden count is still reachable.
            assert_eq!(
                pill.tooltip_text().as_deref(),
                Some("12 pendentes · 10 rodando · 11 esperando"),
                "the dropped parts must survive in the tooltip"
            );
        });
    }

    /// ORI-10: with a second line, long names still fit the 340 px of the
    /// widget, in every kind of card. Needs a display for the font metrics.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn cards_with_long_names_stay_within_340_px() {
        crate::gtk_test::with_gtk(|| {
            use sentinel::protocol::{PendingInfo, SessionInfo, StreamEvent};
            let css = gtk4::CssProvider::new();
            css.load_from_data(include_str!("style.css"));
            gtk4::style_context_add_provider_for_display(
                &gtk4::gdk::Display::default().expect("display"),
                &css,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            let long = "nome-muito-comprido-".repeat(6);
            let mut model = model::Model::new();
            for (id, agent, state) in [
                ("a", "claude", "pede_permissao"),
                ("b", "cursor", "esperando"),
                ("c", "opencode", "rodando"),
                ("d", "agente-que-o-widget-nao-conhece", "terminou"),
            ] {
                let pending = (state == "pede_permissao").then(|| PendingInfo {
                    id: "r-1".into(),
                    tool: "Bash".into(),
                    body: "Bash: ls".into(),
                    ..PendingInfo::default()
                });
                model.apply(StreamEvent::Session(SessionInfo {
                    id: id.into(),
                    name: long.clone(),
                    state: state.into(),
                    state_since: "2026-11-29T12:00:00.000Z".into(),
                    agent: agent.into(),
                    workspace: Some(long.clone()),
                    snippet: Some("trecho da saída ".repeat(20)),
                    pending: pending.into_iter().collect(),
                    ..SessionInfo::default()
                }));
            }
            let handlers = Handlers {
                request: Rc::new(|_, _| {}),
                session: Rc::new(|_, _| {}),
                pin: Rc::new(|| {}),
                collapse: Rc::new(|| {}),
                expand: Rc::new(|| {}),
                close: Rc::new(|| {}),
                select: Rc::new(|_| {}),
            };
            let vm = model.view(std::time::SystemTime::now());
            assert_eq!(vm.sessions.len(), 4);
            // The window never scrolls sideways, so what would widen it is the
            // minimum of its content: the natural width is only a wish that the
            // ellipses give up.
            for group in &vm.groups {
                let block = group_block(group, &handlers, None);
                let (minimum, _, _, _) = block.measure(gtk4::Orientation::Horizontal, -1);
                assert!(
                    minimum <= PILL_MAX_WIDTH,
                    "{} needs {minimum} px, over {PILL_MAX_WIDTH} px",
                    group.title
                );
            }
            let (minimum, _, _, _) =
                build(&vm, &handlers, None).measure(gtk4::Orientation::Horizontal, -1);
            assert!(minimum <= PILL_MAX_WIDTH, "the widget needs {minimum} px");
        });
    }

    /// The drawing follows the theme in use: the redraw `ui` asks for on a theme
    /// change picks the other file.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn the_symbol_follows_the_theme() {
        crate::gtk_test::with_gtk(|| {
            let manager = libadwaita::StyleManager::default();
            let drawn = || {
                let mut session = view_of("a", false);
                session.symbol = Some(agents::Symbol::Claude);
                let widget = symbol_widget(&session, 32, None);
                let overlay = widget.downcast::<gtk4::Overlay>().expect("overlay");
                let image = overlay
                    .child()
                    .and_downcast::<gtk4::Image>()
                    .expect("image");
                image.paintable().expect("paintable")
            };
            for (scheme, dark) in [
                (libadwaita::ColorScheme::ForceLight, false),
                (libadwaita::ColorScheme::ForceDark, true),
            ] {
                manager.set_color_scheme(scheme);
                let expected = agents::texture(agents::Symbol::Claude, dark).expect("svg");
                assert_eq!(drawn(), expected.upcast::<gtk4::gdk::Paintable>(), "{dark}");
            }
            manager.set_color_scheme(libadwaita::ColorScheme::Default);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn focusing_a_partial_card_without_scroll_keeps_the_list_in_place() {
        crate::gtk_test::with_gtk(|| {
            let window = gtk4::Window::builder()
                .default_width(300)
                .default_height(200)
                .build();
            let scroll = gtk4::ScrolledWindow::builder()
                .vexpand(true)
                .hexpand(true)
                .build();
            let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let top = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            top.set_size_request(-1, 180);
            column.append(&top);
            let target = gtk4::Button::with_label("target");
            target.set_size_request(-1, 60);
            column.append(&target);
            scroll.set_child(Some(&column));
            window.set_child(Some(&scroll));
            window.present();
            gtk4::test_widget_wait_for_draw(&window);
            let before = scroll.vadjustment().value();
            let viewport = ancestor_viewport(target.upcast_ref::<gtk4::Widget>())
                .expect("the scrolled window wraps its child in a viewport");
            grab_focus_without_scroll(target.upcast_ref());
            gtk4::test_widget_wait_for_draw(&window);
            assert_eq!(scroll.vadjustment().value(), before);
            assert_eq!(
                window.focus_widget().as_ref(),
                Some(target.upcast_ref::<gtk4::Widget>())
            );
            assert!(
                viewport.is_scroll_to_focus(),
                "keyboard focus navigation still scrolls to the selected card"
            );
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn keyboard_focus_scrolls_a_partly_visible_card_into_view() {
        crate::gtk_test::with_gtk(|| {
            let window = gtk4::Window::builder()
                .default_width(300)
                .default_height(200)
                .build();
            let scroll = gtk4::ScrolledWindow::builder()
                .vexpand(true)
                .hexpand(true)
                .build();
            let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let top = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            top.set_size_request(-1, 260);
            column.append(&top);
            let target = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            target.set_focusable(true);
            target.set_size_request(-1, 60);
            column.append(&target);
            scroll.set_child(Some(&column));
            window.set_child(Some(&scroll));
            window.present();
            gtk4::test_widget_wait_for_draw(&window);
            let before = scroll.vadjustment().value();
            target.grab_focus();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while scroll.vadjustment().value() <= before && std::time::Instant::now() < deadline {
                gtk4::test_widget_wait_for_draw(&window);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(
                scroll.vadjustment().value() > before,
                "keyboard focus must still scroll the selected card into view"
            );
            assert_eq!(
                window.focus_widget().as_ref(),
                Some(target.upcast_ref::<gtk4::Widget>())
            );
        });
    }

    #[test]
    fn the_symbol_name_is_the_agent_name_on_the_card() {
        for (symbol, agent, name) in [
            (agents::Symbol::Claude, None, "Claude"),
            (agents::Symbol::Cursor, None, "Cursor"),
            (agents::Symbol::Opencode, None, "opencode"),
            (agents::Symbol::Outro, Some("outro-agente"), "outro-agente"),
        ] {
            let mut session = view_of("a", false);
            session.symbol = Some(symbol);
            session.agent = agent.map(str::to_string);
            assert_eq!(symbol_accessible_name(&session), name, "{symbol:?}");
        }
    }

    /// True when GTK's own accessibility check reports the Label value equals
    /// `expected`; it fails with the actual value in the message otherwise.
    fn accessible_label_is(widget: &gtk4::Widget, expected: &str) -> bool {
        use gtk4::glib::translate::ToGlibPtr;
        let accessible: &gtk4::Accessible = widget.upcast_ref();
        let expected = std::ffi::CString::new(expected).unwrap();
        // SAFETY: a plain GTK test query; the vararg is the expected string
        // for an accessible property of type string. The returned string (on
        // mismatch) is freed with g_free.
        let mismatch = unsafe {
            gtk4::ffi::gtk_test_accessible_check_property(
                accessible.to_glib_none().0,
                gtk4::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                expected.as_ptr(),
            )
        };
        if mismatch.is_null() {
            true
        } else {
            unsafe { gtk4::glib::ffi::g_free(mismatch as *mut std::ffi::c_void) };
            false
        }
    }

    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn the_symbol_has_the_agent_name_as_label_and_tooltip() {
        crate::gtk_test::with_gtk(|| {
            let manager = libadwaita::StyleManager::default();
            manager.set_color_scheme(libadwaita::ColorScheme::ForceLight);
            for (symbol, agent, name) in [
                (agents::Symbol::Claude, None, "Claude"),
                (agents::Symbol::Cursor, None, "Cursor"),
                (agents::Symbol::Opencode, None, "opencode"),
                (agents::Symbol::Outro, Some("outro-agente"), "outro-agente"),
            ] {
                let mut session = view_of("a", false);
                session.symbol = Some(symbol);
                session.agent = agent.map(str::to_string);
                let widget = symbol_widget(&session, 32, None);
                let overlay = widget.downcast::<gtk4::Overlay>().expect("overlay");
                let child = overlay.child().expect("drawing");
                assert_eq!(
                    child.tooltip_text().as_deref(),
                    Some(name),
                    "tooltip {symbol:?}"
                );
                assert!(
                    accessible_label_is(&child, name),
                    "accessible label value is not {name:?} for {symbol:?}"
                );
            }
            manager.set_color_scheme(libadwaita::ColorScheme::Default);
        });
    }

    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn the_request_band_uses_the_amber_surface_texture_in_the_dark_theme() {
        crate::gtk_test::with_gtk(|| {
            let manager = libadwaita::StyleManager::default();
            manager.set_color_scheme(libadwaita::ColorScheme::ForceDark);
            let mut session = view_of("a", true);
            session.symbol = Some(agents::Symbol::Claude);
            let handlers = Handlers {
                request: Rc::new(|_, _| {}),
                session: Rc::new(|_, _| {}),
                pin: Rc::new(|| {}),
                collapse: Rc::new(|| {}),
                expand: Rc::new(|| {}),
                close: Rc::new(|| {}),
                select: Rc::new(|_| {}),
            };
            let card = request_card(&session.requests[0], &session, &handlers, None);
            let band = card
                .first_child()
                .and_downcast::<gtk4::Box>()
                .expect("band");
            let symbol = band
                .first_child()
                .and_downcast::<gtk4::Overlay>()
                .expect("symbol");
            let image = symbol.child().and_downcast::<gtk4::Image>().expect("image");
            let drawn = image.paintable().expect("paintable");
            let amber = agents::texture_on(agents::Symbol::Claude, true, agents::Surface::Amber)
                .expect("amber svg");
            let card = agents::texture_on(agents::Symbol::Claude, true, agents::Surface::Card)
                .expect("card svg");
            assert_eq!(
                drawn,
                amber.upcast::<gtk4::gdk::Paintable>(),
                "the request band must draw the Surface::Amber texture"
            );
            assert_ne!(
                drawn,
                card.upcast::<gtk4::gdk::Paintable>(),
                "the request band must not draw the card texture"
            );
            manager.set_color_scheme(libadwaita::ColorScheme::Default);
        });
    }

    #[test]
    #[ignore = "needs a display"]
    fn the_second_line_is_not_faded() {
        crate::gtk_test::with_gtk(|| {
            let mut session = view_of("a", false);
            session.place = Some("workspace guia".to_string());
            let row = second_line_widget(&session);
            let mut labels = 0;
            let mut child = row.first_child();
            while let Some(widget) = child {
                assert!(widget.has_css_class(SECOND_LINE_CLASS));
                assert!(!widget.has_css_class("dim-label"));
                labels += 1;
                child = widget.next_sibling();
            }
            assert_eq!(labels, 2);
        });
    }

    #[test]
    fn the_code_tool_uses_the_palette_cyan_at_4_5_to_1_in_both_themes() {
        use crate::palette::{colors, contrast, define_colors, Theme};
        let line = CodeLine {
            tool: Some("Bash".into()),
            text: "ls -la".into(),
            warning: false,
        };
        let (_, spans) = code_line_style(&line);
        assert_eq!(spans, vec![(0, 4, CODE_TOOL_COLOR)]);
        let alone = code_line_style(&CodeLine {
            tool: Some("Bash".into()),
            text: String::new(),
            warning: false,
        });
        assert_eq!(alone.0, "tool");
        assert_eq!(spans[0].2, "sentinel_cyan");
        for theme in [Theme::Light, Theme::Dark] {
            let palette = colors(theme);
            assert!(
                define_colors(theme).contains(&format!(
                    "@define-color sentinel_cyan {};",
                    palette.cyan.to_hex()
                )),
                "{theme:?} does not define sentinel_cyan"
            );
            let ratio = contrast(palette.cyan, palette.code);
            assert!(
                ratio >= 4.5,
                "{theme:?}: tool on code = {ratio:.2}, below 4.5:1"
            );
        }
        assert_ne!(colors(Theme::Light).cyan, colors(Theme::Dark).cyan);
    }
}
