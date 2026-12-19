//! Session list the widget shows (WID-01, WID-06, WID-09, WID-11, WID-15, WID-49, WID-51, WID-52).

use sentinel::protocol::{PendingInfo, RequestEvent, SessionInfo, StreamEvent};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use crate::expiry::Expiry;
use crate::pulse;

pub const APPROVE: &str = "Aprovar";
pub const DENY: &str = "Negar";
pub const ALWAYS: &str = "Sempre permitir";
pub const OPEN_SESSION: &str = "Abrir sessão";
pub const DISMISS: &str = "Dispensar";
pub const SHORT_OPEN: &str = "Abrir";
pub const SHORT_ALWAYS: &str = "Sempre";
pub const DISMISS_ICON: &str = "×";
pub const EMPTY: &str = "Nenhuma sessão ativa";
pub const RESOLVED: &str = "Já resolvido";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Approve(String),
    Deny(String),
    Select(String),
}

#[derive(Debug, Default)]
pub struct Model {
    sessions: Vec<SessionInfo>,
    selected: Option<String>,
    /// Removed by the stream, so a later 409 can still show `Já resolvido`.
    departed: Vec<(String, PendingInfo)>,
    /// Shown without buttons until `until`.
    held: Vec<Held>,
    /// Pending ids already confirmed on this connection. A snapshot clears it.
    seen: HashSet<String>,
    /// Expanded time per finished session; only the widget knows it (AD-043).
    expiry: Expiry,
    /// When a request arrived by a `request` event after the snapshot (V3-04).
    /// Snapshot and reconnect register nothing, so they never pulse. The entry
    /// leaves when the request resolves.
    arrivals: HashMap<String, SystemTime>,
}

#[derive(Debug)]
struct Held {
    session_id: String,
    pending: PendingInfo,
    until: SystemTime,
}

impl Model {
    pub fn new() -> Model {
        Model::default()
    }

    /// Counts expanded time for the sessions in `Terminou` (AJU-03, AJU-04).
    ///
    /// Called after each stream event, when the widget collapses or expands,
    /// and when the expiry timeout fires. Returns true when a session crossed
    /// the 2 minutes with this call, so the caller knows to redraw.
    pub fn advance(&mut self, now: Instant, expanded: bool) -> bool {
        let finished: Vec<(String, String)> = self
            .sessions
            .iter()
            .filter(|session| session.pending.is_empty() && session.state == "terminou")
            .map(|session| (session.id.clone(), session.state_since.clone()))
            .collect();
        self.expiry.advance(now, expanded, &finished)
    }

    /// How long until the nearest finished session expires, or `None` when the
    /// widget is collapsed or nothing is counting (AJU-04).
    pub fn next_deadline(&self, now: Instant) -> Option<Duration> {
        self.expiry.next_deadline(now)
    }

    /// `snapshot` replaces the list. `session` inserts or replaces one session.
    /// `gone` removes it. A `request` with `status` other than `pending` leaves
    /// the list, unless `mark_resolved` is still showing it.
    pub fn apply(&mut self, event: StreamEvent) {
        self.apply_at(event, SystemTime::now());
    }

    /// [`Self::apply`] with the clock given, which is when a new request arrived.
    pub fn apply_at(&mut self, event: StreamEvent, now: SystemTime) {
        match event {
            StreamEvent::Snapshot(body) => {
                self.sessions = body.sessions;
                self.seen.clear();
                self.arrivals.clear();
            }
            StreamEvent::Session(info) => {
                if let Some(slot) = self.sessions.iter_mut().find(|s| s.id == info.id) {
                    *slot = info;
                } else {
                    self.sessions.push(info);
                }
            }
            StreamEvent::SessionGone { id } => {
                if let Some(gone) = self.sessions.iter().find(|s| s.id == id) {
                    for pending in &gone.pending {
                        self.arrivals.remove(&pending.id);
                    }
                }
                self.sessions.retain(|s| s.id != id);
                self.departed.retain(|(session_id, _)| session_id != &id);
                self.held.retain(|held| held.session_id != id);
            }
            StreamEvent::Request(req) => self.apply_request(req, now),
        }
    }

    fn apply_request(&mut self, req: RequestEvent, now: SystemTime) {
        if req.status != "pending" {
            self.seen.remove(&req.id);
            self.arrivals.remove(&req.id);
            let removed = self
                .sessions
                .iter_mut()
                .find(|session| session.id == req.session_id)
                .and_then(|session| {
                    let pos = session
                        .pending
                        .iter()
                        .position(|pending| pending.id == req.id)?;
                    Some(session.pending.remove(pos))
                });
            if let Some(pending) = removed {
                if !self.held.iter().any(|held| held.pending.id == pending.id) {
                    self.departed.push((req.session_id, pending));
                    if self.departed.len() > 32 {
                        let extra = self.departed.len() - 32;
                        self.departed.drain(0..extra);
                    }
                }
            }
            return;
        }
        self.departed.retain(|(_, pending)| pending.id != req.id);
        self.held.retain(|held| held.pending.id != req.id);
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == req.session_id) else {
            return;
        };
        let pending = PendingInfo {
            tool: req.tool,
            subject: req.subject,
            id: req.id,
            created_at: req.created_at,
            can_always: req.can_always,
            title: req.title,
            body: req.body,
        };
        if let Some(slot) = session.pending.iter_mut().find(|p| p.id == pending.id) {
            *slot = pending;
        } else {
            self.arrivals.entry(pending.id.clone()).or_insert(now);
            session.pending.push(pending);
        }
    }

    /// Pending request ids shown and not yet confirmed on this connection.
    pub fn unseen(&self) -> Vec<String> {
        self.sessions
            .iter()
            .flat_map(|session| session.pending.iter())
            .filter(|pending| !self.seen.contains(&pending.id))
            .map(|pending| pending.id.clone())
            .collect()
    }

    pub fn mark_seen(&mut self, id: &str) {
        self.seen.insert(id.to_string());
    }

    pub fn view(&self, now: SystemTime) -> ViewModel {
        self.view_with(now, true, true, true)
    }

    /// `connected` paints the header dot and `Daemon parado`. `pinned` is the pin.
    /// `animations` is `gtk-enable-animations`: off, nothing pulses (V3NF-03).
    pub fn view_with(
        &self,
        now: SystemTime,
        connected: bool,
        pinned: bool,
        animations: bool,
    ) -> ViewModel {
        let mut rows: Vec<SessionView> = self
            .sessions
            .iter()
            .filter_map(|session| self.session_view(session, now, animations))
            .collect();
        rows.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.since.cmp(&b.since)));
        let pending = rows
            .iter()
            .flat_map(|row| &row.requests)
            .filter(|request| request.notice.is_none())
            .count();
        let pill_pulse = self.newest_pulse(&rows, now, animations);
        let running = rows.iter().filter(|row| row.running).count();
        let waiting = rows
            .iter()
            .filter(|row| row.rank == state_rank("esperando"))
            .count();
        let finished = rows
            .iter()
            .filter(|row| row.rank == state_rank("terminou"))
            .count();
        let empty = rows.is_empty().then_some(EMPTY);
        let summary = SummaryView {
            attention: rows
                .iter()
                .filter(|row| {
                    row.rank == state_rank("pede_permissao") || row.rank == state_rank("esperando")
                })
                .count() as u32,
            running: running as u32,
            ready: finished as u32,
        };
        ViewModel {
            header: HeaderView {
                connected,
                summary,
                down_text: if connected {
                    None
                } else {
                    Some("Daemon parado")
                },
                pinned,
                draggable: draggable(pinned),
            },
            groups: group_views(&rows),
            sessions: rows,
            empty,
            pill: PillView {
                pulse_ms: pill_pulse,
                ..pill_view(pending, running, waiting, finished)
            },
        }
    }

    /// The pulse point of the newest request still waiting for an answer.
    fn newest_pulse(&self, rows: &[SessionView], now: SystemTime, animations: bool) -> Option<u32> {
        let arrived = rows
            .iter()
            .flat_map(|row| &row.requests)
            .filter(|request| request.notice.is_none())
            .filter_map(|request| self.arrivals.get(&request.id))
            .max()?;
        pulse::elapsed(*arrived, now, animations)
    }

    /// Enter aprova, Esc nega, setas trocam o pedido selecionado.
    /// Sem um pedido visível selecionado, nenhuma tecla faz nada (WID-18, WID-46).
    pub fn key(&mut self, key: Key, now: SystemTime) -> Option<Action> {
        self.sweep(now);
        let ids = self.visible_request_ids(now);
        let current = self.selected.clone()?;
        if !ids.iter().any(|id| id == &current) {
            self.selected = None;
            return None;
        }
        match key {
            Key::Enter => Some(Action::Approve(current)),
            Key::Escape => Some(Action::Deny(current)),
            Key::Up => self.shift(&ids, &current, -1),
            Key::Down => self.shift(&ids, &current, 1),
        }
    }

    pub fn select(&mut self, id: Option<String>) {
        self.selected = id;
    }

    pub fn selected_id(&self) -> Option<String> {
        self.selected.clone()
    }

    pub fn select_next(&mut self, now: SystemTime) -> Option<Action> {
        self.key(Key::Down, now)
    }

    pub fn select_prev(&mut self, now: SystemTime) -> Option<Action> {
        self.key(Key::Up, now)
    }

    /// Shows `Já resolvido` in place of the buttons for 2 seconds (WID-17).
    /// The row stays even after the stream reports the request resolved.
    pub fn mark_resolved(&mut self, id: &str, now: SystemTime) {
        self.sweep(now);
        let until = now + Duration::from_secs(2);
        if let Some(slot) = self.held.iter_mut().find(|held| held.pending.id == id) {
            slot.until = until;
            return;
        }
        if let Some((session_id, pending)) = self.take_pending(id) {
            self.held.push(Held {
                session_id,
                pending,
                until,
            });
        }
    }

    fn sweep(&mut self, now: SystemTime) {
        self.held.retain(|held| now < held.until);
    }

    fn take_pending(&mut self, id: &str) -> Option<(String, PendingInfo)> {
        for session in &mut self.sessions {
            if let Some(pos) = session.pending.iter().position(|pending| pending.id == id) {
                return Some((session.id.clone(), session.pending.remove(pos)));
            }
        }
        let pos = self
            .departed
            .iter()
            .position(|(_, pending)| pending.id == id)?;
        Some(self.departed.remove(pos))
    }

    fn shift(&mut self, ids: &[String], current: &str, delta: isize) -> Option<Action> {
        let index = ids.iter().position(|id| id == current)?;
        let next = index as isize + delta;
        if next < 0 || next >= ids.len() as isize {
            return None;
        }
        let id = ids[next as usize].clone();
        self.selected = Some(id.clone());
        Some(Action::Select(id))
    }

    fn visible_request_ids(&self, now: SystemTime) -> Vec<String> {
        self.view(now)
            .sessions
            .into_iter()
            .flat_map(|row| row.requests)
            .filter(|request| request.notice.is_none())
            .map(|request| request.id)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    Warning,
    Accent,
    Success,
    Neutral,
}

pub fn icon_name(tone: Tone) -> &'static str {
    match tone {
        Tone::Warning => "dialog-warning-symbolic",
        Tone::Accent => "dialog-question-symbolic",
        Tone::Success => "object-select-symbolic",
        Tone::Neutral => "process-working-symbolic",
    }
}

/// Sessions asking for you, running and finished, one count per session
/// (V3-03, AD-052). Built from the rows on screen, so expiry, dismissal and
/// leaving the stream update it in the same redraw.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SummaryView {
    /// `Pede permissão` plus `Esperando você`.
    pub attention: u32,
    pub running: u32,
    /// `Terminou` still in the list.
    pub ready: u32,
}

impl SummaryView {
    pub fn attention_label(&self) -> &'static str {
        if self.attention == 1 {
            "precisa de você"
        } else {
            "precisam de você"
        }
    }

    pub fn running_label(&self) -> &'static str {
        "rodando"
    }

    pub fn ready_label(&self) -> &'static str {
        if self.ready == 1 {
            "terminou"
        } else {
            "terminaram"
        }
    }

    /// The amber style only while someone is waiting; at 0 it is neutral.
    pub fn attention_highlighted(&self) -> bool {
        self.attention > 0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct HeaderView {
    pub connected: bool,
    /// The three counters; they replace the `N sessões` badge (AD-052).
    pub summary: SummaryView,
    /// `Daemon parado` while the stream is down.
    pub down_text: Option<&'static str>,
    pub pinned: bool,
    /// `false` with the pin on: it locks the window where it is, so no drag
    /// area is wrapped in a `WindowHandle` (AD-029). The view only reads this.
    pub draggable: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GroupView {
    pub title: &'static str,
    pub tone: Tone,
    pub sessions: Vec<SessionView>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ViewModel {
    pub header: HeaderView,
    pub groups: Vec<GroupView>,
    pub sessions: Vec<SessionView>,
    /// `Nenhuma sessão ativa` when nothing is left to show.
    pub empty: Option<&'static str>,
    pub pill: PillView,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PillView {
    /// Each part is `(texto, negrito)`. Zero counts are omitted. Pending is bold.
    /// Parts may be dropped to fit the width (AD-036); see `pill_text`.
    pub text_parts: Vec<(String, bool)>,
    /// The full text, with every non-zero part, for the tooltip. `None` when
    /// nothing was dropped, so the tooltip is not redundant.
    pub tooltip: Option<String>,
    pub tone: Tone,
    /// Milliseconds into the pulse of the newest request, `None` when still.
    pub pulse_ms: Option<u32>,
}

/// Character budget for the pill text. Measured on the host with the stylesheet
/// loaded (the `.pill` padding and border are part of the width): 39 characters
/// gave 362 px, 38 → 354, 37 → 346, and 36 stays within the 340 px of the
/// expanded window. See `view::tests::the_pill_stays_within_the_expanded_width`.
///
/// AD-036 names 40; measured against the real stylesheet on this host, 37
/// characters already measure 346 px, so the ladder uses 36 to respect the
/// 340 px. Reported to the Tech Lead, since it tightens the decision.
pub const PILL_BUDGET_CHARS: usize = 36;

/// The collapsed pill: only the non-zero counts, in the order the list shows
/// them — pending, running, waiting, finished (AD-036).
///
/// Only `pendente` inflects for plural; `rodando`, `esperando` and `terminou`
/// are state names and stay the same for any count. `Nenhuma sessão` shows only
/// when no session is visible at all (dismissed ones never reach here).
///
/// When the full text is over [`PILL_BUDGET_CHARS`], whole parts are dropped,
/// never a part cut in the middle: `terminou` first, then `rodando`. `pendente`
/// and `esperando` stay, because they are the ones asking for action. The full
/// text goes to the tooltip; the view only ellipsizes when those two alone still
/// do not fit.
/// Visible to the crate so the width test in `view.rs` measures the pill the
/// model actually builds, with the parts it drops (AD-036).
pub(crate) fn pill_view(
    pending: usize,
    running: usize,
    waiting: usize,
    finished: usize,
) -> PillView {
    if pending == 0 && running == 0 && waiting == 0 && finished == 0 {
        return PillView {
            text_parts: vec![("Nenhuma sessão".to_string(), false)],
            tooltip: None,
            tone: Tone::Neutral,
            pulse_ms: None,
        };
    }
    let mut parts: Vec<(String, bool)> = Vec::new();
    if pending > 0 {
        let word = if pending == 1 {
            "pendente"
        } else {
            "pendentes"
        };
        parts.push((format!("{pending} {word}"), true));
    }
    if running > 0 {
        parts.push((format!("{running} rodando"), false));
    }
    if waiting > 0 {
        parts.push((format!("{waiting} esperando"), false));
    }
    if finished > 0 {
        parts.push((format!("{finished} terminou"), false));
    }
    let full = pill_text(&parts);
    // AD-036: drop whole parts, least important first — `terminou`, then
    // `rodando`. `pendente` and `esperando` never drop, because they are the
    // ones asking for action; the view ellipsizes only if those two alone still
    // exceed the budget, and the tooltip carries the full text either way.
    let keep = |drop_finished: bool, drop_running: bool| -> Vec<(String, bool)> {
        parts
            .iter()
            .filter(|(text, _)| {
                !(drop_finished && text.ends_with("terminou")
                    || drop_running && text.ends_with("rodando"))
            })
            .cloned()
            .collect()
    };
    let fits =
        |p: &[(String, bool)]| !p.is_empty() && pill_text(p).chars().count() <= PILL_BUDGET_CHARS;
    let shown_parts = if fits(&parts) {
        parts.clone()
    } else if fits(&keep(true, false)) {
        keep(true, false)
    } else {
        // Either the two action parts fit, or nothing does and the view
        // ellipsizes them; in both cases `terminou` and `rodando` are gone.
        keep(true, true)
    };
    let tooltip = (shown_parts.len() < parts.len()).then_some(full);
    PillView {
        tone: pill_tone(&shown_parts, pending, running, waiting),
        text_parts: shown_parts,
        tooltip,
        pulse_ms: None,
    }
}

/// The parts joined with ` · `, the same separator the view draws.
fn pill_text(parts: &[(String, bool)]) -> String {
    parts
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Tone from the parts actually shown, so dropping `rodando` does not leave a
/// success pill with nothing running visible. `pendente` and `esperando` are
/// never dropped, so they can decide the tone directly.
fn pill_tone(shown: &[(String, bool)], pending: usize, running: usize, waiting: usize) -> Tone {
    let shows_running = shown.iter().any(|(text, _)| text.ends_with("rodando"));
    if pending > 0 {
        Tone::Warning
    } else if running > 0 && shows_running {
        Tone::Success
    } else if waiting > 0 {
        Tone::Accent
    } else {
        Tone::Neutral
    }
}

fn group_views(rows: &[SessionView]) -> Vec<GroupView> {
    const ORDER: [&str; 4] = ["pede_permissao", "esperando", "rodando", "terminou"];
    ORDER
        .into_iter()
        .filter_map(|state| {
            let sessions: Vec<SessionView> = rows
                .iter()
                .filter(|row| row.rank == state_rank(state))
                .cloned()
                .collect();
            if sessions.is_empty() {
                return None;
            }
            Some(GroupView {
                title: group_title(state),
                tone: tone_of(state),
                sessions,
            })
        })
        .collect()
}

fn group_title(state: &str) -> &'static str {
    match state {
        "pede_permissao" => "PEDE PERMISSÃO",
        "esperando" => "ESPERANDO VOCÊ",
        "rodando" => "RODANDO",
        _ => "TERMINOU",
    }
}

fn tone_of(state: &str) -> Tone {
    match state {
        "pede_permissao" => Tone::Warning,
        "esperando" => Tone::Accent,
        "terminou" => Tone::Success,
        _ => Tone::Neutral,
    }
}

/// How much a session card shows (V3-02, AD-050).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardLayout {
    /// One line: state, name and the actions. No excerpt, no subtitle.
    Compact,
    /// The name and up to two lines of output, or the state line.
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionView {
    pub id: String,
    pub name: String,
    pub label: String,
    pub elapsed: String,
    pub snippet: Option<String>,
    pub requests: Vec<RequestView>,
    /// `<Estado> · <tempo>`, shown when the session has no excerpt to read.
    pub subtitle: String,
    /// The session output to show in up to two lines (AJU-02), unquoted and
    /// plain. `None` when there is nothing to read, so the card shows
    /// [`Self::subtitle`] instead.
    pub excerpt: Option<String>,
    pub layout: CardLayout,
    pub actions: Vec<ActionButton>,
    pub(crate) running: bool,
    pub(crate) rank: u8,
    pub(crate) since: SystemTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Suggested,
    Destructive,
    Plain,
}

/// What a click sends. Separate from [`Action`], which is the keyboard command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    Approve,
    Deny,
    Always,
    Open,
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionButton {
    pub label: &'static str,
    pub tooltip: String,
    pub style: ButtonStyle,
    pub action: ButtonAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLine {
    pub tool: Option<String>,
    pub text: String,
    pub warning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestView {
    pub id: String,
    pub title: String,
    pub body: String,
    pub lines: Vec<CodeLine>,
    /// `Pede permissão · <tempo desde a chegada>`.
    pub subtitle: String,
    /// Time since the request arrived, for the card band. Kept apart from
    /// [`Self::subtitle`], which is cleared when it repeats the session's.
    pub request_time: String,
    pub buttons: Vec<ActionButton>,
    /// `Já resolvido` for 2 seconds after a `409`.
    pub notice: Option<&'static str>,
    /// Milliseconds into the arrival pulse, `None` when the card is still.
    pub pulse_ms: Option<u32>,
}

impl Model {
    fn session_view(
        &self,
        session: &SessionInfo,
        now: SystemTime,
        animations: bool,
    ) -> Option<SessionView> {
        let state = if session.pending.is_empty() {
            session.state.as_str()
        } else {
            "pede_permissao"
        };
        if state == "dispensada" {
            return None;
        }
        // A finished session the widget has shown for 2 minutes expanded is
        // gone from the list, the header and the pill (AJU-03). The daemon
        // still knows it (AD-043).
        if state == "terminou" && self.expiry.is_expired(&session.id, &session.state_since) {
            return None;
        }
        let since = parse_time(&session.state_since).unwrap_or(now);
        let label = state_label(state);
        let elapsed = format_elapsed(since, now);
        let layout = if state == "terminou" {
            CardLayout::Compact
        } else {
            CardLayout::Output
        };
        let compact = layout == CardLayout::Compact;
        let subtitle = if compact {
            String::new()
        } else {
            subtitle(state, &label, &elapsed, &session.snippet)
        };
        let mut requests: Vec<RequestView> = session
            .pending
            .iter()
            .map(|pending| {
                let mut view = RequestView::from_pending(pending, None, now);
                view.pulse_ms = self
                    .arrivals
                    .get(&pending.id)
                    .and_then(|arrived| pulse::elapsed(*arrived, now, animations));
                view
            })
            .collect();
        for held in &self.held {
            if held.session_id == session.id && now < held.until {
                requests.push(RequestView::from_pending(
                    &held.pending,
                    Some(RESOLVED),
                    now,
                ));
            }
        }
        for request in &mut requests {
            if request.subtitle == subtitle {
                request.subtitle.clear();
            }
        }
        Some(SessionView {
            id: session.id.clone(),
            name: session.name.clone(),
            label,
            elapsed,
            snippet: session.snippet.clone(),
            subtitle,
            excerpt: if compact {
                None
            } else {
                excerpt(state, &session.snippet)
            },
            layout,
            requests,
            actions: session_actions(state),
            running: state == "rodando",
            rank: state_rank(state),
            since,
        })
    }
}

impl RequestView {
    fn from_pending(
        pending: &PendingInfo,
        notice: Option<&'static str>,
        now: SystemTime,
    ) -> RequestView {
        let since = parse_time(&pending.created_at).unwrap_or(now);
        RequestView {
            id: pending.id.clone(),
            title: pending.title.clone(),
            body: pending.body.clone(),
            lines: code_lines(&pending.tool, &pending.body),
            subtitle: format!("Pede permissão · {}", format_elapsed(since, now)),
            request_time: format_elapsed(since, now),
            buttons: request_buttons(pending, notice),
            notice,
            pulse_ms: None,
        }
    }
}

fn code_lines(tool: &str, body: &str) -> Vec<CodeLine> {
    if body.is_empty() {
        return Vec::new();
    }
    let prefix = format!("{tool}: ");
    body.lines()
        .map(|line| {
            let (marked, text) = line
                .strip_prefix(&prefix)
                .map(|rest| (Some(tool.to_string()), rest.to_string()))
                .unwrap_or_else(|| (None, line.to_string()));
            CodeLine {
                tool: marked,
                text,
                warning: line == "\u{26a0} fora do sandbox",
            }
        })
        .collect()
}

fn request_buttons(pending: &PendingInfo, notice: Option<&'static str>) -> Vec<ActionButton> {
    if notice.is_some() {
        return Vec::new();
    }
    let mut buttons = vec![
        ActionButton {
            label: APPROVE,
            tooltip: APPROVE.to_string(),
            style: ButtonStyle::Suggested,
            action: ButtonAction::Approve,
        },
        ActionButton {
            label: DENY,
            tooltip: DENY.to_string(),
            style: ButtonStyle::Destructive,
            action: ButtonAction::Deny,
        },
    ];
    if pending.can_always {
        let rule = pending
            .body
            .lines()
            .find_map(|line| line.strip_prefix("Sempre permitir: "))
            .unwrap_or("");
        buttons.push(ActionButton {
            label: SHORT_ALWAYS,
            tooltip: format!("{ALWAYS}: {rule}"),
            style: ButtonStyle::Plain,
            action: ButtonAction::Always,
        });
    }
    buttons
}

pub fn state_label(state: &str) -> String {
    match state {
        "pede_permissao" => "Pede permissão",
        "esperando" => "Esperando você",
        "rodando" => "Rodando",
        "terminou" => "Terminou",
        other => other,
    }
    .to_string()
}

fn subtitle(state: &str, label: &str, elapsed: &str, snippet: &Option<String>) -> String {
    if matches!(state, "esperando" | "terminou") {
        if let Some(text) = snippet.as_deref().filter(|text| !text.is_empty()) {
            return format!("\"{text}\"");
        }
    }
    format!("{label} · {elapsed}")
}

/// The output a waiting or finished card shows on up to two lines (AJU-02).
///
/// Plain text, without the surrounding quotes the single-line subtitle used:
/// the card draws it in its own widget, and the quotes would eat width that the
/// owner needs for the answer. `None` when there is nothing to read, so the
/// card falls back to `<Estado> · <tempo>`.
fn excerpt(state: &str, snippet: &Option<String>) -> Option<String> {
    if !matches!(state, "esperando" | "terminou") {
        return None;
    }
    snippet
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .map(str::to_string)
}

fn session_actions(state: &str) -> Vec<ActionButton> {
    let open = ActionButton {
        label: SHORT_OPEN,
        tooltip: OPEN_SESSION.to_string(),
        style: ButtonStyle::Plain,
        action: ButtonAction::Open,
    };
    let dismiss = ActionButton {
        label: DISMISS_ICON,
        tooltip: DISMISS.to_string(),
        style: ButtonStyle::Plain,
        action: ButtonAction::Dismiss,
    };
    match state {
        "esperando" => vec![open],
        "terminou" => vec![open, dismiss],
        _ => Vec::new(),
    }
}

fn state_rank(state: &str) -> u8 {
    match state {
        "pede_permissao" => 0,
        "esperando" => 1,
        "rodando" => 2,
        "terminou" => 3,
        _ => 4,
    }
}

/// The pin does two things: it keeps the window above others and it locks its
/// position ([`draggable`]). A pinned widget does not move.
pub fn draggable(pinned: bool) -> bool {
    !pinned
}

/// Whole minutes: `agora`, `3 min`, `1 h 5 min`.
pub fn format_elapsed(since: SystemTime, now: SystemTime) -> String {
    let minutes = now.duration_since(since).unwrap_or_default().as_secs() / 60;
    let hours = minutes / 60;
    let minutes = minutes % 60;
    if hours == 0 && minutes == 0 {
        "agora".to_string()
    } else if hours == 0 {
        format!("{minutes} min")
    } else if minutes == 0 {
        format!("{hours} h")
    } else {
        format!("{hours} h {minutes} min")
    }
}

fn parse_time(text: &str) -> Option<SystemTime> {
    let parsed =
        time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339).ok()?;
    let seconds = u64::try_from(parsed.unix_timestamp()).ok()?;
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentinel::protocol::SessionsResponse;

    fn at(text: &str) -> SystemTime {
        parse_time(text).unwrap()
    }

    fn session(id: &str, name: &str, state: &str, since: &str) -> SessionInfo {
        SessionInfo {
            id: id.into(),
            name: name.into(),
            cwd: format!("/work/{name}"),
            last_event: "Stop".into(),
            pending: Vec::new(),
            state: state.into(),
            state_since: since.into(),
            snippet: None,
        }
    }

    fn pending(id: &str, can_always: bool) -> PendingInfo {
        PendingInfo {
            id: id.into(),
            tool: "Bash".into(),
            subject: "ls".into(),
            title: "Bash".into(),
            body: "ls".into(),
            can_always,
            created_at: "2026-11-29T12:00:00.000Z".into(),
        }
    }

    fn summary_of(states: &[(&str, bool)]) -> (Model, SummaryView) {
        let mut model = Model::new();
        for (i, (state, with_pending)) in states.iter().enumerate() {
            let mut info = session(&format!("s{i}"), "a", state, "2026-11-29T12:00:00.000Z");
            if *with_pending {
                info.pending = vec![
                    pending(&format!("p{i}a"), true),
                    pending(&format!("p{i}b"), true),
                ];
            }
            model.apply(StreamEvent::Session(info));
        }
        let summary = model.view(at("2026-11-29T12:00:30.000Z")).header.summary;
        (model, summary)
    }

    #[test]
    fn summary_adds_pending_and_waiting_once_per_session() {
        // Two requests in one session count once; a waiting session adds one.
        let (_, summary) = summary_of(&[("rodando", true), ("esperando", false)]);
        assert_eq!(summary.attention, 2);
    }

    #[test]
    fn summary_counts_running_and_ready() {
        let (_, summary) = summary_of(&[
            ("rodando", false),
            ("rodando", false),
            ("terminou", false),
            ("terminou", false),
            ("terminou", false),
            ("esperando", false),
            ("rodando", true),
        ]);
        assert_eq!(
            summary,
            SummaryView {
                attention: 2,
                running: 2,
                ready: 3
            }
        );
    }

    #[test]
    fn summary_updates_on_state_change_expiry_dismiss_and_gone() {
        let mut model = Model::new();
        let t = "2026-11-29T12:00:00.000Z";
        let now = at("2026-11-29T12:00:30.000Z");
        model.apply(StreamEvent::Session(session("s1", "a", "rodando", t)));
        model.apply(StreamEvent::Session(session("s2", "b", "terminou", t)));
        model.apply(StreamEvent::Session(session("s3", "c", "esperando", t)));
        assert_eq!(
            model.view(now).header.summary,
            SummaryView {
                attention: 1,
                running: 1,
                ready: 1
            }
        );
        // State change.
        model.apply(StreamEvent::Session(session("s1", "a", "esperando", t)));
        assert_eq!(
            model.view(now).header.summary,
            SummaryView {
                attention: 2,
                running: 0,
                ready: 1
            }
        );
        // Dismissed.
        model.apply(StreamEvent::Session(session("s3", "c", "dispensada", t)));
        assert_eq!(model.view(now).header.summary.attention, 1);
        // Expiry of the finished one.
        let t0 = Instant::now();
        model.advance(t0, true);
        model.advance(t0 + Duration::from_secs(120), true);
        assert_eq!(
            model
                .view(at("2026-11-29T12:02:30.000Z"))
                .header
                .summary
                .ready,
            0
        );
        // Gone from the stream.
        model.apply(StreamEvent::SessionGone { id: "s1".into() });
        assert_eq!(model.view(now).header.summary, SummaryView::default());
    }

    #[test]
    fn attention_label_is_singular_for_one() {
        let one = SummaryView {
            attention: 1,
            running: 0,
            ready: 0,
        };
        let two = SummaryView {
            attention: 2,
            ..one
        };
        let zero = SummaryView::default();
        assert_eq!(one.attention_label(), "precisa de você");
        assert_eq!(two.attention_label(), "precisam de você");
        assert_eq!(zero.attention_label(), "precisam de você");
    }

    #[test]
    fn ready_label_is_terminaram_and_singular_terminou() {
        let one = SummaryView {
            attention: 0,
            running: 0,
            ready: 1,
        };
        assert_eq!(one.ready_label(), "terminou");
        assert_eq!(SummaryView { ready: 3, ..one }.ready_label(), "terminaram");
        assert_eq!(SummaryView::default().ready_label(), "terminaram");
        assert_eq!(one.running_label(), "rodando");
    }

    #[test]
    fn zero_attention_is_not_highlighted() {
        assert!(!SummaryView::default().attention_highlighted());
        assert!(SummaryView {
            attention: 1,
            running: 0,
            ready: 0
        }
        .attention_highlighted());
    }

    #[test]
    fn summary_replaces_the_session_count_badge() {
        // The header carries the three counters and nothing else about count.
        let (_, summary) = summary_of(&[("rodando", false), ("terminou", false)]);
        let HeaderView { summary: s, .. } =
            Model::new().view(at("2026-11-29T12:00:30.000Z")).header;
        assert_eq!(s, SummaryView::default());
        assert_eq!(
            summary,
            SummaryView {
                attention: 0,
                running: 1,
                ready: 1
            }
        );
    }

    #[test]
    fn an_expired_session_leaves_the_counts() {
        let mut model = Model::new();
        model.apply(StreamEvent::Session(session(
            "s1",
            "alpha",
            "terminou",
            "2026-11-29T12:00:00.000Z",
        )));
        let t0 = Instant::now();
        assert!(!model.advance(t0, true));
        assert_eq!(model.view(at("2026-11-29T12:00:30.000Z")).sessions.len(), 1);

        // Past the two minutes: out of the list, the header and the pill.
        assert!(model.advance(t0 + Duration::from_secs(120), true));
        let view = model.view(at("2026-11-29T12:02:30.000Z"));
        assert!(view.sessions.is_empty(), "the finished session is gone");
        assert_eq!(view.header.summary, SummaryView::default());
        assert_eq!(
            view.pill
                .text_parts
                .iter()
                .map(|(t, _)| t.as_str())
                .collect::<Vec<_>>(),
            vec!["Nenhuma sessão"]
        );
    }

    #[test]
    fn expiring_the_last_session_shows_the_empty_message() {
        let mut model = Model::new();
        model.apply(StreamEvent::Session(session(
            "s1",
            "alpha",
            "terminou",
            "2026-11-29T12:00:00.000Z",
        )));
        let t0 = Instant::now();
        model.advance(t0, true);
        model.advance(t0 + Duration::from_secs(120), true);
        let view = model.view(at("2026-11-29T12:03:00.000Z"));
        assert_eq!(view.empty, Some(EMPTY));
    }

    #[test]
    fn a_snapshot_keeps_the_finished_count() {
        let mut model = Model::new();
        let done = session("s1", "alpha", "terminou", "2026-11-29T12:00:00.000Z");
        model.apply(StreamEvent::Session(done.clone()));
        let t0 = Instant::now();
        model.advance(t0, true);
        model.advance(t0 + Duration::from_secs(60), true);
        // A reconnect sends the same session with the same state_since.
        model.apply(StreamEvent::Snapshot(
            sentinel::protocol::SessionsResponse {
                sessions: vec![done],
            },
        ));
        assert!(!model.advance(t0 + Duration::from_secs(119), true));
        assert!(model.advance(t0 + Duration::from_secs(120), true));
    }

    #[test]
    fn only_finished_sessions_expire() {
        let mut model = Model::new();
        for (id, state) in [("s1", "esperando"), ("s2", "rodando"), ("s3", "terminou")] {
            model.apply(StreamEvent::Session(session(
                id,
                id,
                state,
                "2026-11-29T12:00:00.000Z",
            )));
        }
        let mut asking = session("s4", "ask", "rodando", "2026-11-29T12:00:00.000Z");
        asking.pending = vec![pending("r1", false)];
        model.apply(StreamEvent::Session(asking));

        let t0 = Instant::now();
        model.advance(t0, true);
        model.advance(t0 + Duration::from_secs(600), true);
        let view = model.view(at("2026-11-29T12:10:00.000Z"));
        let names: Vec<&str> = view.sessions.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"s1"), "waiting stays: {names:?}");
        assert!(names.contains(&"s2"), "running stays: {names:?}");
        assert!(names.contains(&"ask"), "a pending request stays: {names:?}");
        assert!(
            !names.contains(&"s3"),
            "only the finished one expires: {names:?}"
        );
    }

    #[test]
    fn excerpt_follows_the_snippet_and_the_state() {
        let mut model = Model::new();
        let mut done = session("s1", "alpha", "terminou", "2026-11-29T12:00:00.000Z");
        done.snippet = Some("Atualizei o guia de instalação.".into());
        model.apply(StreamEvent::Session(done));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        assert_eq!(view.sessions[0].excerpt, None, "finished cards are compact");

        let mut silent = session("s2", "beta", "terminou", "2026-11-29T12:00:00.000Z");
        silent.snippet = Some(String::new());
        model.apply(StreamEvent::Session(silent));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        let beta = view.sessions.iter().find(|s| s.name == "beta").unwrap();
        assert_eq!(beta.subtitle, "", "a finished card has no state line");

        // Waiting shows its excerpt too; a running session has none.
        let mut waiting = session("s3", "gama", "esperando", "2026-11-29T12:00:00.000Z");
        waiting.snippet = Some("precisa de você".into());
        model.apply(StreamEvent::Session(waiting));
        let mut running = session("s4", "delta", "rodando", "2026-11-29T12:00:00.000Z");
        running.snippet = Some("trabalhando".into());
        model.apply(StreamEvent::Session(running));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        let gama = view.sessions.iter().find(|s| s.name == "gama").unwrap();
        let delta = view.sessions.iter().find(|s| s.name == "delta").unwrap();
        assert_eq!(gama.excerpt.as_deref(), Some("precisa de você"));
        assert_eq!(delta.excerpt, None, "running keeps the plain state line");
    }

    fn card_views(now: &str) -> ViewModel {
        let mut model = Model::new();
        let mut done = session("d", "done", "terminou", "2026-11-29T12:00:00.000Z");
        done.snippet = Some("Atualizei o guia.".into());
        let mut waiting = session("w", "wait", "esperando", "2026-11-29T12:00:00.000Z");
        waiting.snippet = Some("precisa de você".into());
        let mut running = session("r", "run", "rodando", "2026-11-29T12:00:00.000Z");
        running.snippet = Some("trabalhando".into());
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![done, waiting, running],
        }));
        model.view(at(now))
    }

    #[test]
    fn silent_done_card_is_compact_without_text() {
        for snippet in [None, Some(String::new()), Some("   ".to_string())] {
            let mut model = Model::new();
            let mut done = session("d", "done", "terminou", "2026-11-29T12:00:00.000Z");
            done.snippet = snippet;
            model.apply(StreamEvent::Session(done));
            let view = model.view(at("2026-11-29T12:00:30.000Z"));
            let done = &view.sessions[0];
            assert_eq!(done.layout, CardLayout::Compact);
            assert_eq!(done.excerpt, None);
            assert_eq!(done.subtitle, "");
            assert_eq!(done.actions.len(), 2);
        }
    }

    #[test]
    fn done_card_keeps_label_and_elapsed_and_never_pulses() {
        let mut model = Model::new();
        let mut done = session("d", "done", "terminou", "2026-11-29T12:00:00.000Z");
        done.snippet = Some("pronto".into());
        model.apply(StreamEvent::Session(done.clone()));
        let first = model.view(at("2026-11-29T12:00:30.000Z"));
        assert_eq!(first.sessions[0].label, "Terminou");
        assert_eq!(first.sessions[0].elapsed, "agora");
        // The same state arriving again must not restart the clock.
        model.apply(StreamEvent::Session(done));
        let later = model.view(at("2026-11-29T12:01:30.000Z"));
        assert_eq!(later.sessions[0].label, "Terminou");
        assert_eq!(later.sessions[0].elapsed, "1 min");
        assert_eq!(later.sessions[0].layout, CardLayout::Compact);
        assert!(later.sessions[0].requests.is_empty(), "no pulse to restart");
    }

    #[test]
    fn done_card_has_no_excerpt() {
        let view = card_views("2026-11-29T12:00:30.000Z");
        let done = view.sessions.iter().find(|s| s.name == "done").unwrap();
        assert_eq!(done.layout, CardLayout::Compact);
        assert_eq!(done.excerpt, None);
        assert_eq!(done.subtitle, "");
    }

    #[test]
    fn done_card_actions_are_open_and_dismiss() {
        let view = card_views("2026-11-29T12:00:30.000Z");
        let done = view.sessions.iter().find(|s| s.name == "done").unwrap();
        let actions: Vec<_> = done.actions.iter().map(|a| a.action).collect();
        assert_eq!(actions, vec![ButtonAction::Open, ButtonAction::Dismiss]);
    }

    #[test]
    fn waiting_card_keeps_the_output_layout() {
        let view = card_views("2026-11-29T12:00:30.000Z");
        let wait = view.sessions.iter().find(|s| s.name == "wait").unwrap();
        assert_eq!(wait.layout, CardLayout::Output);
        assert_eq!(wait.excerpt.as_deref(), Some("precisa de você"));
        assert_eq!(wait.subtitle, "\"precisa de você\"");
    }

    #[test]
    fn running_card_is_unchanged() {
        let view = card_views("2026-11-29T12:00:30.000Z");
        let run = view.sessions.iter().find(|s| s.name == "run").unwrap();
        assert_eq!(run.layout, CardLayout::Output);
        assert_eq!(run.excerpt, None);
        assert_eq!(run.subtitle, "Rodando · agora");
        assert!(run.actions.is_empty());
    }

    #[test]
    fn view_lists_name_state_and_elapsed() {
        let mut model = Model::new();
        let mut info = session("s1", "alpha", "rodando", "2026-11-29T12:00:00.000Z");
        info.snippet = Some("olá".into());
        model.apply(StreamEvent::Session(info));
        let view = model.view(at("2026-11-29T12:03:30.000Z"));
        assert!(view.empty.is_none());
        assert_eq!(view.sessions.len(), 1);
        assert_eq!(view.sessions[0].name, "alpha");
        assert_eq!(view.sessions[0].label, "Rodando");
        assert_eq!(view.sessions[0].elapsed, "3 min");
        assert_eq!(view.sessions[0].snippet.as_deref(), Some("olá"));
        assert_eq!(
            format_elapsed(
                at("2026-11-29T12:00:00.000Z"),
                at("2026-11-29T12:00:30.000Z")
            ),
            "agora"
        );
        assert_eq!(
            format_elapsed(
                at("2026-11-29T12:00:00.000Z"),
                at("2026-11-29T13:05:00.000Z")
            ),
            "1 h 5 min"
        );
    }

    #[test]
    fn view_orders_by_state_then_oldest() {
        let mut model = Model::new();
        let mut asking = session("ask", "ask", "rodando", "2026-11-29T12:00:00.000Z");
        asking.pending.push(pending("r1", false));
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![
                session("late", "late", "terminou", "2026-11-29T11:00:00.000Z"),
                session("run-new", "run-new", "rodando", "2026-11-29T10:00:00.000Z"),
                session(
                    "wait-new",
                    "wait-new",
                    "esperando",
                    "2026-11-29T09:00:00.000Z",
                ),
                asking,
                session("run-old", "run-old", "rodando", "2026-11-29T08:00:00.000Z"),
                session(
                    "wait-old",
                    "wait-old",
                    "esperando",
                    "2026-11-29T07:00:00.000Z",
                ),
                session("hide", "hide", "dispensada", "2026-11-29T06:00:00.000Z"),
            ],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let names: Vec<_> = view.sessions.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["ask", "wait-old", "wait-new", "run-old", "run-new", "late"]
        );
    }

    #[test]
    fn state_labels_in_portuguese() {
        assert_eq!(state_label("pede_permissao"), "Pede permissão");
        assert_eq!(state_label("esperando"), "Esperando você");
        assert_eq!(state_label("rodando"), "Rodando");
        assert_eq!(state_label("terminou"), "Terminou");
    }

    #[test]
    fn always_button_only_when_can_always() {
        let mut with = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        with.pending.push(pending("r-yes", true));
        let mut without = session("s2", "b", "rodando", "2026-11-29T12:00:00.000Z");
        without.pending.push(pending("r-no", false));
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![with, without],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let labels = |buttons: &[ActionButton]| -> Vec<&str> {
            buttons.iter().map(|button| button.label).collect()
        };
        assert_eq!(
            labels(&view.sessions[0].requests[0].buttons),
            vec![APPROVE, DENY, SHORT_ALWAYS]
        );
        assert_eq!(
            labels(&view.sessions[1].requests[0].buttons),
            vec![APPROVE, DENY]
        );
    }

    #[test]
    fn resolved_request_leaves_the_list() {
        let mut info = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        info.pending.push(pending("r1", false));
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        model.apply(StreamEvent::Request(RequestEvent {
            id: "r1".into(),
            session_id: "s1".into(),
            tool: "Bash".into(),
            subject: "ls".into(),
            title: "Bash".into(),
            body: "ls".into(),
            created_at: "2026-11-29T12:00:00.000Z".into(),
            can_always: false,
            status: "resolved".into(),
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert!(view.sessions[0].requests.is_empty());
        assert_eq!(view.sessions[0].label, "Rodando");
    }

    #[test]
    fn action_labels_in_portuguese() {
        let mut asking = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        asking.pending.push(pending("r1", true));
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![
                asking,
                session("s2", "b", "terminou", "2026-11-29T12:00:00.000Z"),
            ],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(
            view.sessions[0].requests[0]
                .buttons
                .iter()
                .map(|button| button.label)
                .collect::<Vec<_>>(),
            vec![APPROVE, DENY, SHORT_ALWAYS]
        );
        let tooltips: Vec<&str> = view.sessions[1]
            .actions
            .iter()
            .map(|action| action.tooltip.as_str())
            .collect();
        assert_eq!(tooltips, vec![OPEN_SESSION, DISMISS]);
    }

    #[test]
    fn empty_list_message() {
        let view = Model::new().view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(view.empty, Some(EMPTY));
        assert!(view.sessions.is_empty());
        let mut model = Model::new();
        model.apply(StreamEvent::Session(session(
            "s1",
            "a",
            "dispensada",
            "2026-11-29T12:00:00.000Z",
        )));
        assert_eq!(
            model.view(at("2026-11-29T12:00:00.000Z")).empty,
            Some(EMPTY)
        );
    }

    #[test]
    fn snapshot_replaces_everything() {
        let mut model = Model::new();
        model.apply(StreamEvent::Session(session(
            "old",
            "old",
            "rodando",
            "2026-11-29T12:00:00.000Z",
        )));
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![session(
                "new",
                "new",
                "terminou",
                "2026-11-29T12:00:00.000Z",
            )],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(view.sessions.len(), 1);
        assert_eq!(view.sessions[0].id, "new");
        assert_eq!(view.sessions[0].label, "Terminou");
    }

    fn with_requests(ids: &[&str]) -> Model {
        let mut info = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        for id in ids {
            info.pending.push(pending(id, false));
        }
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        model
    }

    #[test]
    fn pill_tone_success_when_only_running() {
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z")],
        }));
        let one = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(one.pill.tone, Tone::Success);
        assert_eq!(one.pill.text_parts, vec![("1 rodando".to_string(), false)]);
        model.apply(StreamEvent::Session(session(
            "s2",
            "b",
            "rodando",
            "2026-11-29T12:01:00.000Z",
        )));
        let two = model.view(at("2026-11-29T12:02:00.000Z"));
        assert_eq!(two.pill.tone, Tone::Success);
        assert_eq!(two.pill.text_parts, vec![("2 rodando".to_string(), false)]);
    }

    #[test]
    fn pill_text_omits_zero_and_pluralizes() {
        let one_and_one = pill_case(1, 1);
        assert_eq!(one_and_one.pill.tone, Tone::Warning);
        assert_eq!(
            one_and_one.pill.text_parts,
            vec![
                ("1 pendente".to_string(), true),
                ("1 rodando".to_string(), false),
            ]
        );
        let two_pending = pill_case(2, 0);
        assert_eq!(two_pending.pill.tone, Tone::Warning);
        assert_eq!(
            two_pending.pill.text_parts,
            vec![("2 pendentes".to_string(), true)]
        );
    }

    #[test]
    fn pill_says_no_session_only_when_none_is_visible() {
        // A finished session used to read as "Nenhuma sessão" here, which is the
        // bug the owner reported: the session is open in the list.
        let mut model = Model::new();
        model.apply(StreamEvent::Session(session(
            "s1",
            "a",
            "terminou",
            "2026-11-29T12:00:00.000Z",
        )));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(view.pill.tone, Tone::Neutral);
        assert_eq!(
            view.pill.text_parts,
            vec![("1 terminou".to_string(), false)]
        );

        let empty = Model::new().view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(empty.pill.tone, Tone::Neutral);
        assert_eq!(
            empty.pill.text_parts,
            vec![("Nenhuma sessão".to_string(), false)]
        );
    }

    #[test]
    fn pill_counts_waiting_and_finished_with_the_right_tone() {
        // Only waiting: Accent, the same tone as the "Esperando você" header.
        let mut waiting = Model::new();
        waiting.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![session("s1", "a", "esperando", "2026-11-29T12:00:00.000Z")],
        }));
        let view = waiting.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(view.pill.tone, Tone::Accent);
        assert_eq!(
            view.pill.text_parts,
            vec![("1 esperando".to_string(), false)]
        );

        // Waiting with finished: still Accent, both parts, in list order.
        let mut both = Model::new();
        both.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![
                session("s1", "a", "esperando", "2026-11-29T12:00:00.000Z"),
                session("s2", "b", "terminou", "2026-11-29T12:01:00.000Z"),
                session("s3", "c", "terminou", "2026-11-29T12:02:00.000Z"),
            ],
        }));
        let view = both.view(at("2026-11-29T12:03:00.000Z"));
        assert_eq!(view.pill.tone, Tone::Accent);
        assert_eq!(
            view.pill.text_parts,
            vec![
                ("1 esperando".to_string(), false),
                ("2 terminou".to_string(), false),
            ]
        );
    }

    /// Builds the pill for the four counts directly, so a test can name the
    /// case without constructing sessions for it.
    fn pill_four(pending: usize, running: usize, waiting: usize, finished: usize) -> PillView {
        pill_view(pending, running, waiting, finished)
    }

    #[test]
    fn pill_drops_finished_whole_when_four_parts_do_not_fit() {
        // The case from the decision: 49 characters with one digit each, over
        // the 36-character budget, so the last part goes whole.
        let pill = pill_four(1, 2, 1, 3);
        assert_eq!(
            pill.text_parts,
            vec![
                ("1 pendente".to_string(), true),
                ("2 rodando".to_string(), false),
                ("1 esperando".to_string(), false),
            ]
        );
        assert_eq!(
            pill.tooltip.as_deref(),
            Some("1 pendente · 2 rodando · 1 esperando · 3 terminou"),
            "the dropped count must stay reachable in the tooltip"
        );
        assert_eq!(pill.tone, Tone::Warning);
    }

    #[test]
    fn pill_drops_running_too_when_the_rest_still_does_not_fit() {
        // After dropping `terminou`, `12 pendentes · 10 rodando · 11 esperando`
        // is 40 characters, still over 36, so `rodando` goes too.
        let pill = pill_four(12, 10, 11, 13);
        assert_eq!(
            pill.text_parts,
            vec![
                ("12 pendentes".to_string(), true),
                ("11 esperando".to_string(), false),
            ]
        );
        assert_eq!(
            pill.tooltip.as_deref(),
            Some("12 pendentes · 10 rodando · 11 esperando · 13 terminou")
        );
        assert_eq!(pill.tone, Tone::Warning);
    }

    #[test]
    fn pill_tone_follows_the_parts_that_survive() {
        // Dropping `rodando` only happens when `pendente` is large enough to
        // push the rest over the budget (without pending, `10 rodando ·
        // 11 esperando` is 25 characters and fits), so after that drop the tone
        // is Warning from the pending, never a Success with nothing running.
        let dropped = pill_four(12, 10, 11, 13);
        assert!(
            !dropped
                .text_parts
                .iter()
                .any(|(t, _)| t.ends_with("rodando")),
            "{:?}",
            dropped.text_parts
        );
        assert_eq!(dropped.tone, Tone::Warning);

        // Without pending, running stays on screen and keeps Success.
        let running = pill_four(0, 10, 11, 13);
        assert_eq!(
            running.text_parts,
            vec![
                ("10 rodando".to_string(), false),
                ("11 esperando".to_string(), false),
            ],
            "only `terminou` drops here: 25 characters fit"
        );
        assert_eq!(running.tone, Tone::Success);
    }

    #[test]
    fn pill_keeps_every_part_that_fits() {
        // The two-part case fits with room to spare, so nothing drops and the
        // tooltip is not set (no redundant hover text).
        let pill = pill_four(1, 1, 0, 0);
        assert_eq!(
            pill.text_parts,
            vec![
                ("1 pendente".to_string(), true),
                ("1 rodando".to_string(), false),
            ]
        );
        assert_eq!(pill.tooltip, None);
        assert_eq!(pill.tone, Tone::Warning);

        // Three parts still fit: `1 pendente · 2 rodando · 1 esperando` is 36.
        let three = pill_four(1, 2, 1, 0);
        assert_eq!(three.text_parts.len(), 3);
        assert_eq!(three.tooltip, None);
    }

    #[test]
    fn pill_never_drops_pending_or_waiting() {
        // The four-part text always exceeds the budget, and only the two action
        // parts may remain; if those two alone exceeded it, the view would
        // ellipsize them rather than the model dropping them.
        for (p, r, w, f) in [(1, 2, 1, 3), (12, 10, 11, 13), (0, 10, 11, 13)] {
            let pill = pill_four(p, r, w, f);
            if p > 0 {
                assert!(
                    pill.text_parts.iter().any(|(t, _)| t.contains("pendente")),
                    "pending must survive: {:?}",
                    pill.text_parts
                );
            }
            if w > 0 {
                assert!(
                    pill.text_parts
                        .iter()
                        .any(|(t, _)| t.ends_with("esperando")),
                    "waiting must survive: {:?}",
                    pill.text_parts
                );
            }
        }
    }

    #[test]
    fn pill_ignores_a_dismissed_session() {
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![session(
                "gone",
                "gone",
                "dispensada",
                "2026-11-29T12:00:00.000Z",
            )],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(view.pill.tone, Tone::Neutral);
        assert_eq!(
            view.pill.text_parts,
            vec![("Nenhuma sessão".to_string(), false)]
        );
    }

    fn pill_case(pending_count: usize, running: usize) -> ViewModel {
        let mut sessions = Vec::new();
        if pending_count > 0 {
            let mut asking = session("ask", "ask", "rodando", "2026-11-29T12:00:00.000Z");
            for index in 0..pending_count {
                asking.pending.push(pending(&format!("r{index}"), false));
            }
            sessions.push(asking);
        }
        for index in 0..running {
            sessions.push(session(
                &format!("run{index}"),
                &format!("run{index}"),
                "rodando",
                "2026-11-29T12:01:00.000Z",
            ));
        }
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse { sessions }));
        model.view(at("2026-11-29T12:02:00.000Z"))
    }

    #[test]
    fn pill_counts_pending_and_running() {
        let mut asking = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        asking.pending.push(pending("r1", false));
        asking.pending.push(pending("r2", false));
        let running = session("s2", "b", "rodando", "2026-11-29T12:01:00.000Z");
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![asking, running],
        }));
        let view = model.view(at("2026-11-29T12:02:00.000Z"));
        assert_eq!(
            view.pill,
            PillView {
                text_parts: vec![
                    ("2 pendentes".to_string(), true),
                    ("1 rodando".to_string(), false),
                ],
                tooltip: None,
                pulse_ms: None,
                tone: Tone::Warning,
            }
        );
    }

    #[test]
    fn keys_map_to_actions() {
        let mut model = with_requests(&["r1", "r2"]);
        let now = at("2026-11-29T12:00:00.000Z");
        model.select(Some("r1".into()));
        assert_eq!(model.key(Key::Down, now), Some(Action::Select("r2".into())));
        assert_eq!(model.key(Key::Up, now), Some(Action::Select("r1".into())));
        assert_eq!(
            model.key(Key::Enter, now),
            Some(Action::Approve("r1".into()))
        );
        assert_eq!(model.key(Key::Escape, now), Some(Action::Deny("r1".into())));
    }

    #[test]
    fn no_action_without_visible_selection() {
        let mut model = with_requests(&["r1"]);
        let now = at("2026-11-29T12:00:00.000Z");
        for key in [Key::Enter, Key::Escape, Key::Up, Key::Down] {
            assert_eq!(model.key(key, now), None);
        }
        model.select(Some("missing".into()));
        assert_eq!(model.key(Key::Enter, now), None);
        assert_eq!(model.select_next(now), None);
    }

    #[test]
    fn already_resolved_shows_for_two_seconds() {
        let mut model = with_requests(&["r1"]);
        let now = at("2026-11-29T12:00:00.000Z");
        model.select(Some("r1".into()));
        model.mark_resolved("r1", now);
        model.apply(resolved("r1"));
        let during = model.view(now + Duration::from_secs(1));
        assert_eq!(during.sessions[0].requests[0].notice, Some(RESOLVED));
        assert!(during.sessions[0].requests[0].buttons.is_empty());
        assert_eq!(model.key(Key::Enter, now + Duration::from_secs(1)), None);
        assert_eq!(model.key(Key::Escape, now + Duration::from_secs(1)), None);
        let after = model.view(now + Duration::from_secs(2));
        assert!(after.sessions[0].requests.is_empty());
    }

    #[test]
    fn resolved_event_before_mark_still_shows_for_two_seconds() {
        let mut model = with_requests(&["r1"]);
        let now = at("2026-11-29T12:00:00.000Z");
        model.select(Some("r1".into()));
        model.apply(resolved("r1"));
        assert!(model.view(now).sessions[0].requests.is_empty());
        model.mark_resolved("r1", now);
        let during = model.view(now + Duration::from_secs(1));
        assert_eq!(during.sessions[0].requests[0].notice, Some(RESOLVED));
        assert!(during.sessions[0].requests[0].buttons.is_empty());
        assert_eq!(model.key(Key::Enter, now + Duration::from_secs(1)), None);
        let after = model.view(now + Duration::from_secs(2));
        assert!(after.sessions[0].requests.is_empty());
    }

    #[test]
    fn unseen_lists_each_new_request_once() {
        let mut model = Model::new();
        let mut info = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        info.pending.push(pending("r1", false));
        model.apply(StreamEvent::Session(info.clone()));
        assert_eq!(model.unseen(), vec!["r1".to_string()]);
        assert_eq!(model.unseen(), vec!["r1".to_string()]);
        model.mark_seen("r1");
        assert!(model.unseen().is_empty());
        info.pending.push(pending("r2", false));
        model.apply(StreamEvent::Session(info.clone()));
        assert_eq!(model.unseen(), vec!["r2".to_string()]);
        model.apply(resolved("r2"));
        assert!(model.unseen().is_empty());
        model.apply(resolved("r1"));
        info.pending = vec![pending("r1", false)];
        model.apply(StreamEvent::Session(info.clone()));
        assert_eq!(model.unseen(), vec!["r1".to_string()]);
        model.mark_seen("r1");
        assert!(model.unseen().is_empty());
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![info],
        }));
        assert_eq!(model.unseen(), vec!["r1".to_string()]);
    }

    #[test]
    fn snapshot_resets_seen() {
        let mut asking = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        asking.pending.push(pending("r1", false));
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![asking.clone()],
        }));
        model.mark_seen("r1");
        assert!(model.unseen().is_empty());
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![asking],
        }));
        assert_eq!(model.unseen(), vec!["r1".to_string()]);
        let mut gone = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        gone.pending.clear();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![gone],
        }));
        assert!(model.unseen().is_empty());
    }

    #[test]
    fn subtitle_and_actions_follow_the_state() {
        let mut asking = session("ask", "ask", "rodando", "2026-11-29T12:00:00.000Z");
        asking.pending.push(pending("r1", false));
        let mut waiting = session("wait", "wait", "esperando", "2026-11-29T12:00:00.000Z");
        waiting.snippet = Some("precisa de você".into());
        let mut finished = session("done", "done", "terminou", "2026-11-29T12:00:00.000Z");
        finished.snippet = Some("pronto".into());
        let running = session("run", "run", "rodando", "2026-11-29T12:00:00.000Z");
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![asking, waiting, running, finished],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let row = |name: &str| view.sessions.iter().find(|row| row.name == name).unwrap();
        assert_eq!(row("ask").subtitle, "Pede permissão · agora");
        assert!(row("ask").actions.is_empty());
        assert_eq!(row("run").subtitle, "Rodando · agora");
        assert!(row("run").actions.is_empty());
        assert_eq!(row("wait").subtitle, "\"precisa de você\"");
        assert_eq!(
            row("wait").actions,
            vec![ActionButton {
                label: SHORT_OPEN,
                tooltip: OPEN_SESSION.to_string(),
                style: ButtonStyle::Plain,
                action: ButtonAction::Open,
            }]
        );
        assert!(row("wait")
            .actions
            .iter()
            .all(|action| action.label != DISMISS_ICON));
        assert_eq!(row("done").subtitle, "");
        assert_eq!(
            row("done").actions,
            vec![
                ActionButton {
                    label: SHORT_OPEN,
                    tooltip: OPEN_SESSION.to_string(),
                    style: ButtonStyle::Plain,
                    action: ButtonAction::Open,
                },
                ActionButton {
                    label: DISMISS_ICON,
                    tooltip: DISMISS.to_string(),
                    style: ButtonStyle::Plain,
                    action: ButtonAction::Dismiss,
                },
            ]
        );
    }

    #[test]
    fn subtitle_falls_back_when_the_snippet_is_missing() {
        let waiting = session("wait", "wait", "esperando", "2026-11-29T12:00:00.000Z");
        let mut finished = session("done", "done", "terminou", "2026-11-29T12:00:00.000Z");
        finished.snippet = Some(String::new());
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![waiting, finished],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let row = |name: &str| view.sessions.iter().find(|row| row.name == name).unwrap();
        assert_eq!(row("wait").subtitle, "Esperando você · agora");
        assert_eq!(row("done").subtitle, "");
    }

    #[test]
    fn code_line_keeps_text_when_it_does_not_start_with_the_tool() {
        let mut info = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        let mut bare = pending("bare", false);
        bare.body = "só o comando".into();
        info.pending = vec![bare];
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let line = &view.sessions[0].requests[0].lines[0];
        assert!(line.tool.is_none());
        assert_eq!(line.text, "só o comando");
    }

    #[test]
    fn request_card_lines_buttons_and_order() {
        let mut info = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        let mut single = pending("one", false);
        single.body = "Bash: ls".into();
        single.created_at = "2026-11-29T11:57:00.000Z".into();
        let mut triple = pending("three", true);
        triple.body = "Bash: npm test\n\u{26a0} fora do sandbox\nSempre permitir: npm test".into();
        triple.created_at = "2026-11-29T11:58:00.000Z".into();
        info.pending = vec![single, triple];
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        let now = at("2026-11-29T12:00:00.000Z");
        let view = model.view(now);
        let requests = &view.sessions[0].requests;
        assert_eq!(
            requests
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            vec!["one", "three"]
        );
        assert_eq!(requests[0].lines.len(), 1);
        assert_eq!(requests[0].lines[0].tool.as_deref(), Some("Bash"));
        assert_eq!(requests[0].lines[0].text, "ls");
        assert!(!requests[0].lines[0].warning);
        assert_eq!(requests[0].subtitle, "Pede permissão · 3 min");
        assert_ne!(view.sessions[0].subtitle, requests[0].subtitle);
        assert!(requests[0]
            .buttons
            .iter()
            .all(|button| button.label != SHORT_ALWAYS));
        assert_eq!(requests[1].lines.len(), 3);
        assert_eq!(requests[1].lines[0].tool.as_deref(), Some("Bash"));
        assert_eq!(requests[1].lines[0].text, "npm test");
        assert!(requests[1].lines[1].tool.is_none());
        assert!(requests[1].lines[1].warning);
        assert_eq!(requests[1].lines[1].text, "\u{26a0} fora do sandbox");
        assert!(requests[1].lines[2].tool.is_none());
        assert_eq!(
            requests[1]
                .buttons
                .iter()
                .map(|button| (button.label, button.style, button.action))
                .collect::<Vec<_>>(),
            vec![
                (APPROVE, ButtonStyle::Suggested, ButtonAction::Approve),
                (DENY, ButtonStyle::Destructive, ButtonAction::Deny),
                (SHORT_ALWAYS, ButtonStyle::Plain, ButtonAction::Always),
            ]
        );
        assert_eq!(requests[1].buttons[2].tooltip, "Sempre permitir: npm test");
        model.mark_resolved("three", now);
        let during = model.view(now);
        let resolved = during.sessions[0]
            .requests
            .iter()
            .find(|row| row.id == "three")
            .unwrap();
        assert_eq!(resolved.notice, Some(RESOLVED));
        assert!(resolved.buttons.is_empty());
    }

    #[test]
    fn request_subtitle_is_empty_when_the_session_line_matches() {
        let mut info = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        let mut same = pending("same", false);
        same.created_at = "2026-11-29T12:00:00.000Z".into();
        info.pending = vec![same];
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(view.sessions[0].subtitle, "Pede permissão · agora");
        assert_eq!(view.sessions[0].requests[0].subtitle, "");
    }

    #[test]
    fn groups_follow_state_order_and_skip_empty() {
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![
                session("done", "done", "terminou", "2026-11-29T08:00:00.000Z"),
                session("run", "run", "rodando", "2026-11-29T09:00:00.000Z"),
                session("wait", "wait", "esperando", "2026-11-29T10:00:00.000Z"),
            ],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let titles: Vec<_> = view.groups.iter().map(|group| group.title).collect();
        assert_eq!(titles, vec!["ESPERANDO VOCÊ", "RODANDO", "TERMINOU"]);
        assert!(view.groups.iter().all(|group| !group.sessions.is_empty()));
    }

    #[test]
    fn four_states_use_four_tones_and_icons() {
        let mut asking = session("ask", "ask", "rodando", "2026-11-29T08:00:00.000Z");
        asking.pending.push(pending("r1", false));
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![
                asking,
                session("wait", "wait", "esperando", "2026-11-29T09:00:00.000Z"),
                session("run", "run", "rodando", "2026-11-29T10:00:00.000Z"),
                session("done", "done", "terminou", "2026-11-29T11:00:00.000Z"),
            ],
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let rows: Vec<_> = view
            .groups
            .iter()
            .map(|group| (group.title, group.tone, icon_name(group.tone)))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("PEDE PERMISSÃO", Tone::Warning, "dialog-warning-symbolic"),
                ("ESPERANDO VOCÊ", Tone::Accent, "dialog-question-symbolic"),
                ("RODANDO", Tone::Neutral, "process-working-symbolic"),
                ("TERMINOU", Tone::Success, "object-select-symbolic"),
            ]
        );
        let icons: Vec<_> = rows.iter().map(|(_, _, icon)| *icon).collect();
        assert_eq!(
            icons.iter().collect::<std::collections::HashSet<_>>().len(),
            4
        );
    }

    #[test]
    fn header_counts_sessions_and_reports_the_daemon() {
        let one = Model::new();
        let mut alone = Model::new();
        alone.apply(StreamEvent::Session(session(
            "s1",
            "a",
            "rodando",
            "2026-11-29T12:00:00.000Z",
        )));
        let mut three = Model::new();
        three.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![
                session("s1", "a", "rodando", "2026-11-29T10:00:00.000Z"),
                session("s2", "b", "esperando", "2026-11-29T11:00:00.000Z"),
                session("s3", "c", "terminou", "2026-11-29T12:00:00.000Z"),
            ],
        }));
        let now = at("2026-11-29T12:00:00.000Z");
        assert_eq!(one.view(now).header.summary.running, 0);
        assert_eq!(alone.view(now).header.summary.running, 1);
        let up = three.view_with(now, true, true, true);
        assert!(up.header.connected);
        assert_eq!(up.header.down_text, None);
        assert!(up.header.pinned);
        assert_eq!(
            up.header.summary,
            SummaryView {
                attention: 1,
                running: 1,
                ready: 1
            }
        );
        let down = three.view_with(now, false, false, true);
        assert!(!down.header.connected);
        assert_eq!(down.header.down_text, Some("Daemon parado"));
        assert!(!down.header.pinned);
    }

    #[test]
    fn the_pin_locks_the_drag_area() {
        assert!(draggable(false), "an unpinned header is draggable");
        assert!(!draggable(true), "a pinned header is locked");
        let model = Model::new();
        let now = at("2026-11-29T12:00:00.000Z");
        assert!(model.view_with(now, true, false, true).header.draggable);
        assert!(!model.view_with(now, true, true, true).header.draggable);
    }

    fn arrival(id: &str, session_id: &str) -> StreamEvent {
        StreamEvent::Request(RequestEvent {
            id: id.into(),
            session_id: session_id.into(),
            tool: "Bash".into(),
            subject: "ls".into(),
            title: "Bash".into(),
            body: "ls".into(),
            created_at: "2026-11-29T12:00:00.000Z".into(),
            can_always: false,
            status: "pending".into(),
        })
    }

    fn pulse_of(model: &Model, now: SystemTime, id: &str) -> Option<u32> {
        model
            .view(now)
            .sessions
            .into_iter()
            .flat_map(|row| row.requests)
            .find(|request| request.id == id)
            .unwrap()
            .pulse_ms
    }

    fn model_with_session() -> Model {
        let mut model = Model::new();
        model.apply_at(
            StreamEvent::Session(session(
                "s1",
                "alpha",
                "rodando",
                "2026-11-29T12:00:00.000Z",
            )),
            at("2026-11-29T12:00:00.000Z"),
        );
        model
    }

    #[test]
    fn a_request_that_arrives_by_event_pulses() {
        let mut model = model_with_session();
        let t0 = at("2026-11-29T12:00:10.000Z");
        model.apply_at(arrival("r1", "s1"), t0);
        assert_eq!(pulse_of(&model, t0, "r1"), Some(0));
        assert_eq!(
            pulse_of(&model, t0 + Duration::from_millis(900), "r1"),
            Some(900)
        );
        assert_eq!(
            pulse_of(&model, t0 + Duration::from_millis(2400), "r1"),
            None
        );
        let off = model.view_with(t0, true, true, false);
        assert_eq!(off.sessions[0].requests[0].pulse_ms, None);
        assert_eq!(off.pill.pulse_ms, None);
    }

    #[test]
    fn snapshot_requests_do_not_pulse() {
        let mut info = session("s1", "alpha", "rodando", "2026-11-29T12:00:00.000Z");
        info.pending = vec![pending("r1", false)];
        let mut model = Model::new();
        let now = at("2026-11-29T12:00:10.000Z");
        model.apply_at(
            StreamEvent::Snapshot(SessionsResponse {
                sessions: vec![info],
            }),
            now,
        );
        assert_eq!(pulse_of(&model, now, "r1"), None);
        // The same request replayed after a reconnect is not an arrival either.
        model.apply_at(arrival("r1", "s1"), now);
        assert_eq!(pulse_of(&model, now, "r1"), None);
        assert_eq!(model.view(now).pill.pulse_ms, None);
    }

    #[test]
    fn a_redraw_keeps_the_pulse_elapsed() {
        let mut model = model_with_session();
        let t0 = at("2026-11-29T12:00:10.000Z");
        model.apply_at(arrival("r1", "s1"), t0);
        let later = t0 + Duration::from_millis(500);
        assert_eq!(pulse_of(&model, later, "r1"), Some(500));
        assert_eq!(pulse_of(&model, later, "r1"), Some(500));
        let more = t0 + Duration::from_millis(1000);
        assert_eq!(pulse_of(&model, more, "r1"), Some(1000));
    }

    #[test]
    fn a_replayed_request_keeps_its_first_arrival() {
        let mut model = model_with_session();
        let t0 = at("2026-11-29T12:00:10.000Z");
        model.apply_at(arrival("r1", "s1"), t0);
        model.apply_at(arrival("r1", "s1"), t0 + Duration::from_millis(700));
        assert_eq!(
            pulse_of(&model, t0 + Duration::from_millis(1000), "r1"),
            Some(1000)
        );
    }

    #[test]
    fn two_requests_pulse_once_each() {
        let mut model = model_with_session();
        let t0 = at("2026-11-29T12:00:10.000Z");
        model.apply_at(arrival("r1", "s1"), t0);
        let t1 = t0 + Duration::from_millis(1000);
        model.apply_at(arrival("r2", "s1"), t1);
        let now = t0 + Duration::from_millis(2500);
        assert_eq!(pulse_of(&model, now, "r1"), None);
        assert_eq!(pulse_of(&model, now, "r2"), Some(1500));
        // Resolving the first drops its arrival; a new request with that id is new.
        model.apply_at(resolved("r1"), now);
        model.apply_at(arrival("r1", "s1"), now);
        assert_eq!(pulse_of(&model, now, "r1"), Some(0));
    }

    #[test]
    fn a_collapsed_pill_gets_the_pulse_of_the_newest_request() {
        let mut model = model_with_session();
        let t0 = at("2026-11-29T12:00:10.000Z");
        model.apply_at(arrival("r1", "s1"), t0);
        let t1 = t0 + Duration::from_millis(1000);
        model.apply_at(arrival("r2", "s1"), t1);
        assert_eq!(
            model.view(t1 + Duration::from_millis(300)).pill.pulse_ms,
            Some(300)
        );
        assert_eq!(
            model.view(t0 + Duration::from_millis(3500)).pill.pulse_ms,
            None
        );
    }

    fn resolved(id: &str) -> StreamEvent {
        StreamEvent::Request(RequestEvent {
            id: id.into(),
            session_id: "s1".into(),
            tool: "Bash".into(),
            subject: "ls".into(),
            title: "Bash".into(),
            body: "ls".into(),
            created_at: "2026-11-29T12:00:00.000Z".into(),
            can_always: false,
            status: "resolved".into(),
        })
    }
}
