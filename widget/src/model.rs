//! Session list the widget shows (WID-01, WID-06, WID-09, WID-11, WID-15, WID-49, WID-51, WID-52).

use sentinel::agent::Agent;
use sentinel::protocol::{IntegrationInfo, PendingInfo, RequestEvent, SessionInfo, StreamEvent};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use crate::agents::{self, Symbol};
use crate::expiry::Expiry;
use crate::pulse;

pub const APPROVE: &str = "Aprovar";
pub const DENY: &str = "Negar";
pub const ALWAYS: &str = "Sempre permitir";
pub const OPEN_SESSION: &str = "Abrir sessão";
pub const DISMISS: &str = "Dispensar";
pub const SHORT_APPROVE: &str = "Aprovar ⏎";
pub const SHORT_DENY: &str = "Negar Esc";
pub const SHORT_OPEN: &str = "Abrir";
pub const SHORT_ALWAYS: &str = "Sempre";
pub const DISMISS_ICON: &str = "×";
pub const EMPTY: &str = "Nenhuma sessão ativa";
pub const RESOLVED: &str = "Já resolvido";
pub const OBSERVE_LINE: &str = "Só observação neste agente";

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
    /// `GET /v1/integrations`, refreshed with the snapshot and every 30 s.
    integrations: Vec<IntegrationInfo>,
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

    /// `false` when the list is the one already held, so there is nothing to
    /// redraw.
    pub fn set_integrations(&mut self, integrations: Vec<IntegrationInfo>) -> bool {
        if self.integrations == integrations {
            return false;
        }
        self.integrations = integrations;
        true
    }

    pub fn integration_notice(&self) -> Vec<String> {
        integration_notice(&self.integrations)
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
                self.selected = None;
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
            always_rule: req.always_rule,
            title: req.title,
            body: req.body,
            can_decide: req.can_decide && !session.observe_only,
            can_approve: req.can_approve && !session.observe_only,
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
            .filter(|row| !row.observe_only && row.rank == state_rank("esperando"))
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
                    !row.observe_only
                        && (row.rank == state_rank("pede_permissao")
                            || row.rank == state_rank("esperando"))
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
                ..pill_view(pending, running, waiting, finished > 0)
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

    /// Enter aprova, Esc nega, setas trocam o pedido selecionado, only for
    /// actions the card actually offers. Without a visible selected request,
    /// no key does anything (WID-18, WID-46).
    pub fn key(&mut self, key: Key, now: SystemTime) -> Option<Action> {
        self.key_with_expanded(key, now, true)
    }

    /// [`Self::key`] with the widget mode: collapsed, only the pill is visible,
    /// so Enter and Escape decide nothing.
    pub fn key_with_expanded(
        &mut self,
        key: Key,
        now: SystemTime,
        expanded: bool,
    ) -> Option<Action> {
        if !expanded && matches!(key, Key::Enter | Key::Escape) {
            return None;
        }
        self.sweep(now);
        let view = self.view(now);
        let requests: Vec<&RequestView> = view
            .sessions
            .iter()
            .flat_map(|row| row.requests.iter())
            .filter(|request| request.notice.is_none())
            .collect();
        let current = self.selected.clone()?;
        let Some(request) = requests.iter().find(|request| request.id == current) else {
            self.selected = None;
            return None;
        };
        let offers =
            |wanted: ButtonAction| request.buttons.iter().any(|button| button.action == wanted);
        match key {
            Key::Enter if offers(ButtonAction::Approve) => Some(Action::Approve(current)),
            Key::Escape if offers(ButtonAction::Deny) => Some(Action::Deny(current)),
            Key::Enter | Key::Escape => None,
            Key::Up => {
                let ids: Vec<String> = requests.iter().map(|r| r.id.clone()).collect();
                self.shift(&ids, &current, -1)
            }
            Key::Down => {
                let ids: Vec<String> = requests.iter().map(|r| r.id.clone()).collect();
                self.shift(&ids, &current, 1)
            }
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
    /// Only finished sessions are visible: the pill is the icon, without text (AD-051).
    pub icon_only: bool,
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
/// them — pending, running, waiting (AD-036). Finished sessions are not counted
/// (AD-051): `has_finished` only decides whether the pill is an icon alone.
///
/// Only `pendente` inflects for plural; `rodando` and `esperando` are state
/// names and stay the same for any count. `Nenhuma sessão` shows only when no
/// session is visible at all (dismissed ones never reach here).
///
/// When the full text is over [`PILL_BUDGET_CHARS`], the whole `rodando` part is
/// dropped, never a part cut in the middle. `pendente` and `esperando` stay,
/// because they are the ones asking for action. The full text goes to the
/// tooltip; the view only ellipsizes when those two alone still do not fit.
/// Visible to the crate so the width test in `view.rs` measures the pill the
/// model actually builds, with the parts it drops (AD-036).
pub(crate) fn pill_view(
    pending: usize,
    running: usize,
    waiting: usize,
    has_finished: bool,
) -> PillView {
    if pending == 0 && running == 0 && waiting == 0 {
        // Only finished sessions: the icon alone (AD-051). Nothing at all:
        // `Nenhuma sessão` (AD-036).
        let text_parts = if has_finished {
            Vec::new()
        } else {
            vec![("Nenhuma sessão".to_string(), false)]
        };
        return PillView {
            text_parts,
            tooltip: None,
            tone: Tone::Neutral,
            pulse_ms: None,
            icon_only: has_finished,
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
    let full = pill_text(&parts);
    // AD-036/AD-051: the only rung of the ladder drops `rodando` whole.
    // `pendente` and `esperando` never drop; the view ellipsizes only if those
    // alone still exceed the budget, and the tooltip carries the full text.
    let shown_parts = if full.chars().count() <= PILL_BUDGET_CHARS {
        parts.clone()
    } else {
        parts
            .iter()
            .filter(|(text, _)| !text.ends_with("rodando"))
            .cloned()
            .collect()
    };
    let tooltip = (shown_parts.len() < parts.len()).then_some(full);
    PillView {
        // Amber only for a pending request; everything else is neutral (AD-051).
        tone: if pending > 0 {
            Tone::Warning
        } else {
            Tone::Neutral
        },
        text_parts: shown_parts,
        tooltip,
        pulse_ms: None,
        icon_only: false,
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
    /// Agent label shown only when two or more agents are listed.
    pub agent: Option<String>,
    pub observe_only: bool,
    pub observe_reason: Option<String>,
    // SPEC_DEVIATION: design.md types this `Symbol`.
    // Reason: the frozen suite accepts only `symbol: None,` in the test literal
    // of `view.rs` (Tech Lead, 2026-12-25). The model always sets `Some`.
    pub symbol: Option<Symbol>,
    /// `workspace <nome>` or `projeto <nome>`; `None` without either (ORI-07).
    pub place: Option<String>,
}

/// The agent's name, for the symbol's tooltip and the screen reader (ORI-05).
pub fn symbol_name(session: &SessionView) -> Option<&str> {
    match session.symbol? {
        // An unknown agent is always labelled, with what the session sent.
        Symbol::Outro => session.agent.as_deref(),
        known => known.name(),
    }
}

/// The second line of a card in two parts, so the view can cut the place and
/// never the time: the place, and `· <tempo>` (the time alone without a place).
pub fn second_line(session: &SessionView) -> (Option<&str>, String) {
    match session.place.as_deref() {
        Some(place) => (Some(place), format!("· {}", session.elapsed)),
        None => (None, session.elapsed.clone()),
    }
}

/// Where the session runs: its Orca workspace, else the folder of its `cwd`.
fn place(session: &SessionInfo) -> Option<String> {
    if let Some(workspace) = &session.workspace {
        return Some(format!("workspace {workspace}"));
    }
    if session.cwd.is_empty() {
        return None;
    }
    let project = Path::new(&session.cwd)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| session.cwd.clone());
    Some(format!("projeto {project}"))
}

/// How often the time on the cards is redrawn: once a minute while the widget
/// is expanded with a card on it, never otherwise (ORINF-02).
pub fn clock_interval(expanded: bool, cards: usize) -> Option<Duration> {
    (expanded && cards > 0).then_some(Duration::from_secs(60))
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
        let show_observe =
            card_actions(session, !session.pending.is_empty()) == CardActions::ObserveLine;
        let pending: &[PendingInfo] = if show_observe { &[] } else { &session.pending };
        let state = if pending.is_empty() {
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
        let mut requests: Vec<RequestView> = pending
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
        let (symbol, _) = agents::look(&session.agent);
        let labelled = show_agent_label(&self.sessions) || symbol == Symbol::Outro;
        Some(SessionView {
            symbol: Some(symbol),
            place: place(session),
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
            agent: labelled.then(|| agent_display(&session.agent)),
            observe_only: show_observe,
            observe_reason: agent_tooltip(session).map(str::to_string),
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
    if notice.is_some() || !pending.can_decide {
        return Vec::new();
    }
    let mut buttons = Vec::new();
    if pending.can_approve {
        buttons.push(ActionButton {
            label: SHORT_APPROVE,
            tooltip: APPROVE.to_string(),
            style: ButtonStyle::Suggested,
            action: ButtonAction::Approve,
        });
    }
    buttons.push(ActionButton {
        label: SHORT_DENY,
        tooltip: DENY.to_string(),
        style: ButtonStyle::Destructive,
        action: ButtonAction::Deny,
    });
    if pending.can_approve && pending.can_always {
        let tooltip = match &pending.always_rule {
            Some(rule) => format!("{ALWAYS}: {rule}"),
            None => ALWAYS.to_string(),
        };
        buttons.push(ActionButton {
            label: SHORT_ALWAYS,
            tooltip,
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

/// The card shows the observe-only line instead of decision buttons when the
/// agent cannot take a decision from outside its terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardActions {
    Buttons,
    ObserveLine,
}

/// Whether the agent label is shown: only with two or more distinct agents.
pub fn show_agent_label(sessions: &[SessionInfo]) -> bool {
    let mut wires: Vec<&str> = Vec::new();
    for session in sessions {
        let wire = if session.agent.is_empty() {
            "claude"
        } else {
            session.agent.as_str()
        };
        if !wires.contains(&wire) {
            wires.push(wire);
        }
    }
    wires.len() >= 2
}

fn agent_display(wire: &str) -> String {
    agents::look(wire).1
}

/// `Buttons` for an agent that can decide, `ObserveLine` for an observe-only agent.
pub fn card_actions(session: &SessionInfo, _has_pending: bool) -> CardActions {
    if session.observe_only {
        CardActions::ObserveLine
    } else {
        CardActions::Buttons
    }
}

/// The label tooltip of an observe-only session is its `observe_reason`.
pub fn agent_tooltip(session: &SessionInfo) -> Option<&str> {
    if session.observe_only {
        session.observe_reason.as_deref()
    } else {
        None
    }
}

/// One line per affected agent for the expanded header; duplicates collapse.
pub fn integration_notice(integrations: &[IntegrationInfo]) -> Vec<String> {
    let mut seen: Vec<&str> = Vec::new();
    let mut lines = Vec::new();
    for entry in integrations {
        if seen.contains(&entry.agent.as_str()) {
            continue;
        }
        seen.push(entry.agent.as_str());
        let label = Agent::from_wire(&entry.agent)
            .map(|agent| agent.label())
            .unwrap_or(entry.agent.as_str());
        lines.push(format!("Integração {label}: eventos não reconhecidos"));
    }
    lines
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

/// Whether a drag moves the window. The pin does two things: it keeps the window
/// above others and it locks the expanded window where it is (AD-029). The pill
/// moves with the pin on too (AD-075).
pub fn window_draggable(pinned: bool, collapsed: bool) -> bool {
    collapsed || !pinned
}

/// [`window_draggable`] for the header, which only exists expanded.
pub fn draggable(pinned: bool) -> bool {
    window_draggable(pinned, false)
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
            agent: "claude".into(),
            observe_only: false,
            observe_reason: None,
            workspace: None,
        }
    }

    fn pending(id: &str, can_always: bool) -> PendingInfo {
        PendingInfo {
            id: id.into(),
            tool: "Bash".into(),
            subject: "ls".into(),
            title: "Bash".into(),
            body: "ls".into(),
            can_decide: true,
            can_approve: true,
            can_always,
            always_rule: None,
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
            vec![SHORT_APPROVE, SHORT_DENY, SHORT_ALWAYS]
        );
        assert_eq!(
            labels(&view.sessions[1].requests[0].buttons),
            vec![SHORT_APPROVE, SHORT_DENY]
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
            always_rule: None,
            status: "resolved".into(),
            can_decide: true,
            can_approve: true,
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
            vec![SHORT_APPROVE, SHORT_DENY, SHORT_ALWAYS]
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

    fn snapshot_of(states: &[&str]) -> ViewModel {
        let sessions = states
            .iter()
            .enumerate()
            .map(|(i, state)| {
                session(
                    &format!("s{i}"),
                    &format!("n{i}"),
                    state,
                    "2026-11-29T12:00:00.000Z",
                )
            })
            .collect();
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse { sessions }));
        model.view(at("2026-11-29T12:01:00.000Z"))
    }

    #[test]
    fn pill_does_not_count_finished() {
        let view = snapshot_of(&["esperando", "terminou", "terminou"]);
        assert_eq!(
            view.pill.text_parts,
            vec![("1 esperando".to_string(), false)]
        );
        assert!(!view.pill.icon_only);
        assert_eq!(view.pill.tooltip, None);
        // The four-count case that used to drop `terminou`: it is never counted.
        let pill = pill_view(1, 2, 1, true);
        assert_eq!(
            pill.text_parts,
            vec![
                ("1 pendente".to_string(), true),
                ("2 rodando".to_string(), false),
                ("1 esperando".to_string(), false),
            ]
        );
        assert_eq!(pill.tooltip, None, "nothing was dropped");
        assert!(pill
            .text_parts
            .iter()
            .all(|(text, _)| !text.contains("terminou")));
    }

    #[test]
    fn pill_ladder_drops_only_running() {
        let pill = pill_view(12, 10, 11, true);
        assert_eq!(
            pill.text_parts,
            vec![
                ("12 pendentes".to_string(), true),
                ("11 esperando".to_string(), false),
            ]
        );
        assert_eq!(
            pill.tooltip.as_deref(),
            Some("12 pendentes · 10 rodando · 11 esperando")
        );
        // Without pending, the same counts fit and nothing drops.
        let calm = pill_view(0, 10, 11, false);
        assert_eq!(calm.text_parts.len(), 2);
        assert_eq!(calm.tooltip, None);
        // Pending and waiting never drop, whatever the counts.
        for (p, r, w) in [(1, 2, 1), (12, 10, 11), (0, 10, 11), (99, 99, 99)] {
            let pill = pill_view(p, r, w, true);
            if p > 0 {
                assert!(pill.text_parts.iter().any(|(t, _)| t.contains("pendente")));
            }
            if w > 0 {
                assert!(pill
                    .text_parts
                    .iter()
                    .any(|(t, _)| t.ends_with("esperando")));
            }
        }
    }

    #[test]
    fn pill_with_only_finished_is_icon_only() {
        let view = snapshot_of(&["terminou", "terminou"]);
        assert!(view.pill.icon_only);
        assert!(view.pill.text_parts.is_empty());
        assert_eq!(view.pill.tooltip, None);
        assert_eq!(view.pill.tone, Tone::Neutral);
        // With anything else visible, the pill has text.
        assert!(!snapshot_of(&["terminou", "rodando"]).pill.icon_only);
    }

    #[test]
    fn pill_without_a_session_says_nenhuma_sessao() {
        let empty = Model::new().view(at("2026-11-29T12:00:00.000Z"));
        assert!(!empty.pill.icon_only);
        assert_eq!(empty.pill.tone, Tone::Neutral);
        assert_eq!(
            empty.pill.text_parts,
            vec![("Nenhuma sessão".to_string(), false)]
        );
    }

    #[test]
    fn pill_is_amber_only_with_a_pending_request() {
        assert_eq!(pill_case(1, 1).pill.tone, Tone::Warning);
        assert_eq!(pill_case(2, 0).pill.tone, Tone::Warning);
        assert_eq!(pill_view(12, 10, 11, false).tone, Tone::Warning);
        // Waiting, running and finished leave the pill neutral.
        assert_eq!(snapshot_of(&["esperando"]).pill.tone, Tone::Neutral);
        assert_eq!(snapshot_of(&["rodando"]).pill.tone, Tone::Neutral);
        assert_eq!(snapshot_of(&["terminou"]).pill.tone, Tone::Neutral);
        assert_eq!(pill_view(0, 10, 11, true).tone, Tone::Neutral);
        // Labels: plural only for `pendente`.
        assert_eq!(
            pill_case(2, 0).pill.text_parts,
            vec![("2 pendentes".to_string(), true)]
        );
        assert_eq!(
            pill_case(1, 1).pill.text_parts,
            vec![
                ("1 pendente".to_string(), true),
                ("1 rodando".to_string(), false),
            ]
        );
        assert_eq!(
            snapshot_of(&["rodando", "rodando"]).pill.text_parts,
            vec![("2 rodando".to_string(), false)]
        );
    }

    #[test]
    fn pill_text_fits_340_px_budget() {
        // Every count combination, with and without finished sessions around.
        for has_finished in [false, true] {
            for p in [0, 1, 12, 99] {
                for r in [0, 1, 10, 99] {
                    for w in [0, 1, 11, 99] {
                        let pill = pill_view(p, r, w, has_finished);
                        let text = pill_text(&pill.text_parts);
                        let case = format!("{p}/{r}/{w}/{has_finished}: {text}");
                        let nothing = p == 0 && r == 0 && w == 0;
                        if nothing {
                            // Nothing to count: `Nenhuma sessão`, or the icon alone.
                            assert_eq!(pill.icon_only, has_finished, "{case}");
                            assert_eq!(pill.text_parts.is_empty(), has_finished, "{case}");
                        } else {
                            assert!(!pill.icon_only, "{case}");
                        }
                        // No escape hatch: the text always fits the budget, since
                        // dropping `rodando` leaves at most `99 pendentes · 99 esperando`.
                        assert!(text.chars().count() <= PILL_BUDGET_CHARS, "{case}");
                        // The tooltip appears exactly when `rodando` was dropped, and
                        // then carries the full text.
                        let dropped =
                            r > 0 && !pill.text_parts.iter().any(|(t, _)| t.ends_with("rodando"));
                        assert_eq!(pill.tooltip.is_some(), dropped, "{case}");
                        if let Some(full) = &pill.tooltip {
                            assert!(full.contains("rodando"), "{case}");
                            assert!(!full.contains("terminou"), "{case}");
                        }
                        // A part is whole or gone, never cut.
                        for (part, _) in &pill.text_parts {
                            assert!(
                                part.ends_with("pendente")
                                    || part.ends_with("pendentes")
                                    || part.ends_with("rodando")
                                    || part.ends_with("esperando")
                                    || part == "Nenhuma sessão",
                                "{case}: {part}"
                            );
                        }
                    }
                }
            }
        }
        // Icon only: no text at all, so nothing can overflow the pill.
        let icon = pill_view(0, 0, 0, true);
        assert!(icon.icon_only);
        assert_eq!(pill_text(&icon.text_parts).chars().count(), 0);
        assert_eq!(icon.tooltip, None);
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
                icon_only: false,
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
    fn long_command_body_reaches_the_card_whole() {
        let mut info = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        let mut long = pending("long", false);
        let command = "x".repeat(5000);
        long.body = format!("Bash: {command}");
        info.pending = vec![long];
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let line = &view.sessions[0].requests[0].lines[0];
        assert_eq!(line.tool.as_deref(), Some("Bash"));
        assert_eq!(line.text, command);
    }

    #[test]
    fn request_without_approval_keeps_only_deny() {
        let mut info = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        let mut no_approve = pending("no", true);
        no_approve.can_approve = false;
        info.pending = vec![no_approve];
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        let labels = |view: &ViewModel| -> Vec<&'static str> {
            view.sessions[0].requests[0]
                .buttons
                .iter()
                .map(|b| b.label)
                .collect()
        };
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        assert_eq!(labels(&view), vec![SHORT_DENY]);

        let mut event = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        event.pending.push(pending("r", true));
        model.apply(StreamEvent::Session(event));
        model.apply(StreamEvent::Request(RequestEvent {
            id: "r".into(),
            session_id: "s".into(),
            tool: "edit".into(),
            subject: "a".into(),
            title: "t".into(),
            body: "edit: a".into(),
            created_at: "2026-11-29T12:00:00.000Z".into(),
            can_always: true,
            always_rule: None,
            status: "pending".into(),
            can_decide: true,
            can_approve: false,
        }));
        let view = model.view(at("2026-11-29T12:00:00.000Z"));
        let request = view.sessions[0]
            .requests
            .iter()
            .find(|r| r.id == "r")
            .unwrap();
        assert_eq!(
            request.buttons.iter().map(|b| b.label).collect::<Vec<_>>(),
            vec![SHORT_DENY]
        );
    }

    #[test]
    fn the_always_hint_reads_only_the_rule_field() {
        let mut request = pending("r", true);
        request.body = "mcp__x__y: a\nSempre permitir: outra\nSempre permitir: regra".into();
        request.always_rule = Some("regra".into());
        let buttons = request_buttons(&request, None);
        assert_eq!(buttons[2].tooltip, "Sempre permitir: regra");

        request.always_rule = None;
        let buttons = request_buttons(&request, None);
        assert_eq!(buttons[2].tooltip, "Sempre permitir");
    }

    #[test]
    fn request_card_lines_buttons_and_order() {
        let mut info = session("s", "s", "rodando", "2026-11-29T12:00:00.000Z");
        let mut single = pending("one", false);
        single.body = "Bash: ls".into();
        single.created_at = "2026-11-29T11:57:00.000Z".into();
        let mut triple = pending("three", true);
        triple.body = "Bash: npm test\n\u{26a0} fora do sandbox\nSempre permitir: npm test".into();
        triple.always_rule = Some("npm test".into());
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
                (SHORT_APPROVE, ButtonStyle::Suggested, ButtonAction::Approve),
                (SHORT_DENY, ButtonStyle::Destructive, ButtonAction::Deny),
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
    fn the_pill_drags_with_the_pin_on_and_the_expanded_window_does_not() {
        assert!(window_draggable(false, false), "unpinned and expanded");
        assert!(
            !window_draggable(true, false),
            "pinned and expanded is locked"
        );
        assert!(window_draggable(false, true), "unpinned pill");
        assert!(window_draggable(true, true), "pinned pill");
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
            always_rule: None,
            status: "pending".into(),
            can_decide: true,
            can_approve: true,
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
            always_rule: None,
            status: "resolved".into(),
            can_decide: true,
            can_approve: true,
        })
    }

    #[test]
    fn label_shows_with_two_agents() {
        let t = "2026-11-29T12:00:00.000Z";
        let mut claude = session("c", "alpha", "rodando", t);
        claude.agent = "claude".into();
        let mut opencode = session("o", "beta", "rodando", t);
        opencode.agent = "opencode".into();
        let mut cursor = session("u", "gamma", "terminou", t);
        cursor.agent = "cursor".into();
        let sessions = vec![claude, opencode, cursor];
        assert!(show_agent_label(&sessions));

        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: sessions.clone(),
        }));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        let label_of = |id: &str| {
            view.sessions
                .iter()
                .find(|s| s.id == id)
                .and_then(|s| s.agent.clone())
        };
        assert_eq!(label_of("c").as_deref(), Some("Claude"));
        assert_eq!(label_of("o").as_deref(), Some("opencode"));
        assert_eq!(label_of("u").as_deref(), Some("Cursor"));
    }

    #[test]
    fn label_hidden_with_one_agent() {
        let t = "2026-11-29T12:00:00.000Z";
        let a = session("a", "alpha", "rodando", t);
        let b = session("b", "beta", "terminou", t);
        let sessions = vec![a, b];
        assert!(!show_agent_label(&sessions));

        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: sessions.clone(),
        }));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        assert!(view.sessions.iter().all(|s| s.agent.is_none()));
    }

    #[test]
    fn observe_only_card_has_the_line_and_no_buttons() {
        let mut info = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        info.observe_only = true;
        info.observe_reason = Some("o Cursor não avisa o Sentinel quando pede permissão".into());
        let mut req = pending("r1", true);
        req.can_decide = false;
        info.pending.push(req);
        assert_eq!(card_actions(&info, true), CardActions::ObserveLine);
        assert_eq!(card_actions(&info, false), CardActions::ObserveLine);
        assert_eq!(OBSERVE_LINE, "Só observação neste agente");

        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        let row = &view.sessions[0];
        assert!(row.observe_only);
        assert!(row
            .requests
            .iter()
            .all(|request| request.buttons.is_empty()));
        assert!(row
            .actions
            .iter()
            .all(|action| action.label != SHORT_APPROVE && action.label != SHORT_DENY));
        assert_eq!(view.header.summary.attention, 0);
    }

    #[test]
    fn observe_reason_is_the_label_tooltip() {
        let mut info = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        info.observe_only = true;
        info.observe_reason = Some("o Cursor não avisa o Sentinel quando pede permissão".into());
        assert_eq!(
            agent_tooltip(&info),
            Some("o Cursor não avisa o Sentinel quando pede permissão")
        );
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info.clone()));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        assert_eq!(
            view.sessions[0].observe_reason.as_deref(),
            Some("o Cursor não avisa o Sentinel quando pede permissão")
        );

        let ordinary = session("s2", "b", "rodando", "2026-11-29T12:00:00.000Z");
        assert_eq!(agent_tooltip(&ordinary), None);
    }

    #[test]
    fn observe_only_counts_in_running_and_done_never_amber() {
        let t = "2026-11-29T12:00:00.000Z";
        let mut running = session("r", "run", "rodando", t);
        running.observe_only = true;
        running.observe_reason = Some("motivo".into());
        let mut done = session("d", "done", "terminou", t);
        done.observe_only = true;
        done.observe_reason = Some("motivo".into());
        let mut asking = session("a", "ask", "rodando", t);
        asking.observe_only = true;
        asking.observe_reason = Some("motivo".into());
        let mut req = pending("r1", true);
        req.can_decide = false;
        asking.pending.push(req);

        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![running, done, asking],
        }));
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        assert_eq!(
            view.header.summary,
            SummaryView {
                attention: 0,
                running: 2,
                ready: 1,
            }
        );
        assert_eq!(view.pill.tone, Tone::Neutral);
        assert!(view
            .pill
            .text_parts
            .iter()
            .all(|(text, _)| !text.contains("pendente") && !text.contains("esperando")));
    }

    #[test]
    fn refused_reply_has_no_buttons_after_the_stream_events() {
        let t = "2026-11-29T12:00:00.000Z";
        let before = SessionsResponse {
            sessions: vec![session("s1", "a", "rodando", t)],
        };
        let mut after = before.clone();
        let mut req = pending("r1", true);
        req.can_decide = false;
        after.sessions[0].state = "pede_permissao".into();
        after.sessions[0].pending.push(req);

        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(before.clone()));
        let events = sentinel::daemon::stream::diff(&before, &after);
        assert!(events
            .iter()
            .any(|event| matches!(event, StreamEvent::Request(r) if !r.can_decide)));
        for event in events {
            model.apply(event);
        }
        let view = model.view(at("2026-11-29T12:00:30.000Z"));
        assert_eq!(view.sessions[0].requests.len(), 1);
        assert!(view.sessions[0].requests[0].buttons.is_empty());
    }

    #[test]
    fn card_returns_to_buttons_when_the_agent_can_decide() {
        let t = "2026-11-29T12:00:00.000Z";
        let mut info = session("s1", "a", "rodando", t);
        info.observe_only = true;
        info.observe_reason = Some("motivo".into());
        info.pending.push(pending("r1", true));
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info.clone()));
        let before = model.view(at("2026-11-29T12:00:30.000Z"));
        assert!(before.sessions[0].observe_only);
        assert_eq!(card_actions(&info, true), CardActions::ObserveLine);

        info.observe_only = false;
        info.observe_reason = None;
        info.pending[0].can_decide = true;
        model.apply(StreamEvent::Session(info.clone()));
        let after = model.view(at("2026-11-29T12:00:30.000Z"));
        let row = &after.sessions[0];
        assert!(!row.observe_only);
        assert_eq!(row.requests.len(), 1);
        let labels: Vec<&str> = row.requests[0]
            .buttons
            .iter()
            .map(|button| button.label)
            .collect();
        assert_eq!(labels, vec![SHORT_APPROVE, SHORT_DENY, SHORT_ALWAYS]);
        assert_eq!(card_actions(&info, true), CardActions::Buttons);
        assert_eq!(after.header.summary.attention, 1);
    }

    #[test]
    fn integration_notice_has_one_line_per_agent() {
        let list = vec![
            IntegrationInfo {
                agent: "opencode".into(),
                since: "2026-12-22T12:00:00.000Z".into(),
            },
            IntegrationInfo {
                agent: "cursor".into(),
                since: "2026-12-22T12:01:00.000Z".into(),
            },
            IntegrationInfo {
                agent: "opencode".into(),
                since: "2026-12-22T12:02:00.000Z".into(),
            },
        ];
        assert_eq!(
            integration_notice(&list),
            vec![
                "Integração opencode: eventos não reconhecidos".to_string(),
                "Integração Cursor: eventos não reconhecidos".to_string(),
            ]
        );
        let mut model = Model::new();
        model.set_integrations(list[..2].to_vec());
        assert_eq!(model.integration_notice().len(), 2);
    }

    const T0: &str = "2026-11-29T12:00:00.000Z";

    fn agent_session(id: &str, agent: &str, state: &str) -> SessionInfo {
        SessionInfo {
            agent: agent.into(),
            ..session(id, id, state, T0)
        }
    }

    fn model_of(sessions: Vec<SessionInfo>) -> Model {
        let mut model = Model::new();
        for info in sessions {
            model.apply(StreamEvent::Session(info));
        }
        model
    }

    /// The single card of a model holding `info`, `secs` after its `state_since`.
    fn card_after(info: SessionInfo, secs: u64) -> SessionView {
        let view = model_of(vec![info]).view(at(T0) + Duration::from_secs(secs));
        assert_eq!(view.sessions.len(), 1);
        view.sessions[0].clone()
    }

    fn line(card: &SessionView) -> String {
        let (place, time) = second_line(card);
        match place {
            Some(place) => format!("{place} {time}"),
            None => time,
        }
    }

    #[test]
    fn every_card_has_a_symbol_even_with_one_agent() {
        for state in ["esperando", "rodando", "terminou"] {
            let card = card_after(agent_session("a", "claude", state), 0);
            assert_eq!(card.symbol, Some(Symbol::Claude), "{state}");
            assert_eq!(card.agent, None, "{state}: the name stays hidden");
        }
    }

    #[test]
    fn symbol_depends_only_on_the_agent() {
        for (agent, symbol) in [
            ("claude", Symbol::Claude),
            ("cursor", Symbol::Cursor),
            ("opencode", Symbol::Opencode),
        ] {
            let outside = card_after(agent_session("a", agent, "rodando"), 0);
            let inside = card_after(
                SessionInfo {
                    workspace: Some("danio".into()),
                    cwd: "/elsewhere".into(),
                    ..agent_session("b", agent, "terminou")
                },
                0,
            );
            assert_eq!(outside.symbol, Some(symbol), "{agent}");
            assert_eq!(inside.symbol, Some(symbol), "{agent}");
        }
    }

    #[test]
    fn unknown_agent_shows_the_hexagon_and_its_name() {
        let card = card_after(agent_session("a", "outro-agente", "rodando"), 0);
        assert_eq!(card.symbol, Some(Symbol::Outro));
        assert_eq!(card.agent.as_deref(), Some("outro-agente"));
        assert_eq!(symbol_name(&card), Some("outro-agente"));
    }

    #[test]
    fn symbol_name_is_the_agent_name() {
        for (agent, name) in [
            ("claude", "Claude"),
            ("cursor", "Cursor"),
            ("opencode", "opencode"),
            ("", "Claude"),
        ] {
            let card = card_after(agent_session("a", agent, "rodando"), 0);
            assert_eq!(symbol_name(&card), Some(name), "{agent:?}");
        }
    }

    #[test]
    fn empty_agent_card_label_is_claude_in_a_mixed_list() {
        let mut model = Model::new();
        model.apply(StreamEvent::Session(agent_session("empty", "", "rodando")));
        model.apply(StreamEvent::Session(agent_session(
            "cursor", "cursor", "rodando",
        )));
        let view = model.view(at(T0));
        let empty = view
            .sessions
            .iter()
            .find(|session| session.id == "empty")
            .expect("empty agent card");
        assert_eq!(empty.agent.as_deref(), Some("Claude"));
        assert_eq!(symbol_name(empty), Some("Claude"));
    }

    #[test]
    fn second_line_has_place_and_time() {
        let card = card_after(session("a", "api", "rodando", T0), 120);
        assert_eq!(line(&card), "projeto api · 2 min");
    }

    #[test]
    fn place_is_the_orca_workspace() {
        let info = SessionInfo {
            workspace: Some("danio".into()),
            ..session("a", "api", "rodando", T0)
        };
        let card = card_after(info, 300);
        assert_eq!(card.place.as_deref(), Some("workspace danio"));
        assert_eq!(line(&card), "workspace danio · 5 min");
    }

    #[test]
    fn place_falls_back_to_the_cwd_basename() {
        for (cwd, place) in [
            ("/home/u/api-server", "projeto api-server"),
            ("/home/u/api-server/", "projeto api-server"),
            ("/", "projeto /"),
        ] {
            let info = SessionInfo {
                cwd: cwd.into(),
                ..session("a", "x", "rodando", T0)
            };
            assert_eq!(card_after(info, 0).place.as_deref(), Some(place), "{cwd}");
        }
    }

    #[test]
    fn second_line_without_cwd_is_only_the_time() {
        let info = SessionInfo {
            cwd: String::new(),
            ..session("a", "x", "rodando", T0)
        };
        let card = card_after(info, 60);
        assert_eq!(card.place, None);
        assert_eq!(second_line(&card), (None, "1 min".to_string()));
    }

    #[test]
    fn elapsed_uses_the_short_format() {
        for (secs, text) in [
            (59, "agora"),
            (120, "2 min"),
            (3600, "1 h"),
            (3900, "1 h 5 min"),
        ] {
            let card = card_after(session("a", "api", "rodando", T0), secs);
            assert_eq!(line(&card), format!("projeto api · {text}"), "{secs}");
        }
    }

    #[test]
    fn elapsed_restarts_when_the_state_changes() {
        let mut model = model_of(vec![session("a", "api", "rodando", T0)]);
        let now = at(T0) + Duration::from_secs(600);
        assert_eq!(model.view(now).sessions[0].elapsed, "10 min");
        model.apply(StreamEvent::Session(session(
            "a",
            "api",
            "esperando",
            "2026-11-29T12:09:00.000Z",
        )));
        assert_eq!(model.view(now).sessions[0].elapsed, "1 min");
    }

    #[test]
    fn done_time_counts_until_the_card_expires() {
        let mut model = model_of(vec![session("a", "api", "terminou", T0)]);
        let start = Instant::now();
        model.advance(start, true);
        let view = model.view(at(T0) + Duration::from_secs(60));
        assert_eq!(line(&view.sessions[0]), "projeto api · 1 min");
        assert!(model.advance(start + Duration::from_secs(121), true));
        assert!(model
            .view(at(T0) + Duration::from_secs(121))
            .sessions
            .is_empty());
    }

    #[test]
    fn second_line_is_only_place_and_time() {
        let info = SessionInfo {
            workspace: Some("danio".into()),
            snippet: Some("main opus".into()),
            ..session("a", "api", "esperando", T0)
        };
        assert_eq!(
            second_line(&card_after(info, 120)),
            (Some("workspace danio"), "· 2 min".to_string())
        );
    }

    #[test]
    fn done_card_has_symbol_and_second_line() {
        let card = card_after(agent_session("api", "opencode", "terminou"), 60);
        assert_eq!(card.layout, CardLayout::Compact);
        assert_eq!(card.symbol, Some(Symbol::Opencode));
        assert_eq!(line(&card), "projeto api · 1 min");
    }

    #[test]
    fn request_card_has_symbol_and_place() {
        let info = SessionInfo {
            pending: vec![pending("r-1", false)],
            workspace: Some("app-mobile".into()),
            ..agent_session("a", "claude", "pede_permissao")
        };
        let card = card_after(info, 40);
        assert_eq!(card.requests.len(), 1);
        assert_eq!(card.symbol, Some(Symbol::Claude));
        assert_eq!(card.place.as_deref(), Some("workspace app-mobile"));
        // The time stays in the band.
        assert_eq!(card.requests[0].request_time, "agora");
    }

    #[test]
    fn pill_does_not_change_with_the_agent() {
        let states = [
            ("pede_permissao", true),
            ("rodando", false),
            ("esperando", false),
        ];
        let pill = |agents: [&str; 3]| {
            let sessions = states
                .iter()
                .zip(agents)
                .enumerate()
                .map(|(i, ((state, asks), agent))| {
                    let mut info = agent_session(&format!("s{i}"), agent, state);
                    if *asks {
                        info.pending = vec![pending("r-1", false)];
                    }
                    info
                })
                .collect();
            model_of(sessions).view(at(T0)).pill
        };
        let one = pill(["claude"; 3]);
        assert_eq!(one.tone, Tone::Warning);
        assert_eq!(pill(["claude", "cursor", "opencode"]), one);
        assert_eq!(pill(["outro-agente", "cursor", "opencode"]), one);
    }

    #[test]
    fn clock_ticks_once_a_minute_with_a_visible_card() {
        for cards in [1, 10] {
            assert_eq!(clock_interval(true, cards), Some(Duration::from_secs(60)));
        }
    }

    #[test]
    fn clock_stops_when_collapsed() {
        assert_eq!(clock_interval(false, 3), None);
    }

    #[test]
    fn clock_stops_without_cards() {
        assert_eq!(clock_interval(true, 0), None);
    }

    #[test]
    fn unchanged_integrations_ask_no_redraw() {
        let list = |agent: &str| {
            vec![IntegrationInfo {
                agent: agent.into(),
                since: T0.into(),
            }]
        };
        let mut model = Model::new();
        assert!(!model.set_integrations(Vec::new()));
        assert!(model.set_integrations(list("opencode")));
        assert!(!model.set_integrations(list("opencode")));
        assert!(model.set_integrations(list("cursor")));
        assert!(model.set_integrations(Vec::new()));
    }

    #[test]
    fn same_project_sessions_keep_the_suffix_and_show_each_workspace() {
        let one = |id: &str, name: &str, workspace: &str| SessionInfo {
            cwd: "/work/app".into(),
            workspace: Some(workspace.into()),
            ..session(id, name, "rodando", T0)
        };
        let view = model_of(vec![
            one("a", "app (ab12)", "danio"),
            one("b", "app (cd34)", "tern"),
        ])
        .view(at(T0));
        let cards: Vec<(&str, Option<&str>)> = view
            .sessions
            .iter()
            .map(|s| (s.name.as_str(), s.place.as_deref()))
            .collect();
        assert_eq!(
            cards,
            [
                ("app (ab12)", Some("workspace danio")),
                ("app (cd34)", Some("workspace tern")),
            ]
        );
    }

    #[test]
    fn a_new_snapshot_clears_the_selection() {
        let mut info = session("s1", "a", "rodando", T0);
        info.pending = vec![pending("r1", false)];
        let mut model = Model::new();
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![info.clone()],
        }));
        model.select(Some("r1".into()));
        assert_eq!(model.selected_id().as_deref(), Some("r1"));
        model.apply(StreamEvent::Snapshot(SessionsResponse {
            sessions: vec![info],
        }));
        assert_eq!(model.selected_id(), None);
        assert_eq!(model.key(Key::Enter, at(T0)), None);
    }

    #[test]
    fn collapsed_widget_ignores_enter_and_escape() {
        let mut model = with_requests(&["r1"]);
        let now = at(T0);
        model.select(Some("r1".into()));
        assert_eq!(model.key_with_expanded(Key::Enter, now, false), None);
        assert_eq!(model.key_with_expanded(Key::Escape, now, false), None);
        assert_eq!(model.selected_id().as_deref(), Some("r1"));
        assert_eq!(
            model.key_with_expanded(Key::Enter, now, true),
            Some(Action::Approve("r1".into()))
        );
        assert_eq!(
            model.key_with_expanded(Key::Escape, now, true),
            Some(Action::Deny("r1".into()))
        );
    }

    #[test]
    fn keys_only_trigger_actions_the_card_offers() {
        let now = at("2026-11-29T12:00:00.000Z");
        let mut info = session("s1", "a", "rodando", "2026-11-29T12:00:00.000Z");
        let mut no_approve = pending("r1", true);
        no_approve.can_approve = false;
        info.pending.push(no_approve);
        let mut model = Model::new();
        model.apply(StreamEvent::Session(info));
        model.select(Some("r1".into()));
        assert_eq!(model.key(Key::Enter, now), None);
        assert_eq!(model.key(Key::Escape, now), Some(Action::Deny("r1".into())));

        // A refused opencode reply has no buttons at all: both keys are ignored.
        let mut refused = session("s2", "b", "rodando", "2026-11-29T12:00:00.000Z");
        let mut req = pending("r2", false);
        req.can_decide = false;
        req.can_approve = false;
        refused.pending.push(req);
        model.apply(StreamEvent::Session(refused));
        model.select(Some("r2".into()));
        assert_eq!(model.key(Key::Enter, now), None);
        assert_eq!(model.key(Key::Escape, now), None);
    }
}
