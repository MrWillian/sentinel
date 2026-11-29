//! Session list the widget shows (WID-01, WID-06, WID-09, WID-11, WID-15, WID-49, WID-51, WID-52).

use sentinel::protocol::{PendingInfo, RequestEvent, SessionInfo, StreamEvent};
use std::time::{Duration, SystemTime};

pub const APPROVE: &str = "Aprovar";
pub const DENY: &str = "Negar";
pub const ALWAYS: &str = "Sempre permitir";
pub const OPEN_SESSION: &str = "Abrir sessão";
pub const DISMISS: &str = "Dispensar";
pub const EMPTY: &str = "Nenhuma sessão ativa";

#[derive(Debug, Default)]
pub struct Model {
    sessions: Vec<SessionInfo>,
}

impl Model {
    pub fn new() -> Model {
        Model::default()
    }

    /// `snapshot` replaces the list. `session` inserts or replaces one session.
    /// `gone` removes it. A `request` with `status` other than `pending` leaves the list.
    pub fn apply(&mut self, event: StreamEvent) {
        match event {
            StreamEvent::Snapshot(body) => self.sessions = body.sessions,
            StreamEvent::Session(info) => {
                if let Some(slot) = self.sessions.iter_mut().find(|s| s.id == info.id) {
                    *slot = info;
                } else {
                    self.sessions.push(info);
                }
            }
            StreamEvent::SessionGone { id } => self.sessions.retain(|s| s.id != id),
            StreamEvent::Request(req) => self.apply_request(req),
        }
    }

    fn apply_request(&mut self, req: RequestEvent) {
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == req.session_id) else {
            return;
        };
        if req.status != "pending" {
            session.pending.retain(|p| p.id != req.id);
            return;
        }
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
            session.pending.push(pending);
        }
    }

    pub fn view(&self, now: SystemTime) -> ViewModel {
        let mut rows: Vec<SessionView> = self
            .sessions
            .iter()
            .filter_map(|session| SessionView::from_session(session, now))
            .collect();
        rows.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.since.cmp(&b.since)));
        let empty = rows.is_empty().then_some(EMPTY);
        ViewModel { sessions: rows, empty }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ViewModel {
    pub sessions: Vec<SessionView>,
    /// `Nenhuma sessão ativa` when nothing is left to show.
    pub empty: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SessionView {
    pub id: String,
    pub name: String,
    pub label: String,
    pub elapsed: String,
    pub snippet: Option<String>,
    pub requests: Vec<RequestView>,
    /// `Abrir sessão`, and `Dispensar` on a finished or waiting session.
    pub actions: Vec<&'static str>,
    rank: u8,
    since: SystemTime,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RequestView {
    pub id: String,
    pub title: String,
    pub body: String,
    pub buttons: Vec<&'static str>,
}

impl SessionView {
    fn from_session(session: &SessionInfo, now: SystemTime) -> Option<SessionView> {
        let state = if session.pending.is_empty() {
            session.state.as_str()
        } else {
            "pede_permissao"
        };
        if state == "dispensada" {
            return None;
        }
        let since = parse_time(&session.state_since).unwrap_or(now);
        Some(SessionView {
            id: session.id.clone(),
            name: session.name.clone(),
            label: state_label(state),
            elapsed: format_elapsed(since, now),
            snippet: session.snippet.clone(),
            requests: session.pending.iter().map(RequestView::from_pending).collect(),
            actions: session_actions(state),
            rank: state_rank(state),
            since,
        })
    }
}

impl RequestView {
    fn from_pending(pending: &PendingInfo) -> RequestView {
        let mut buttons = vec![APPROVE, DENY];
        if pending.can_always {
            buttons.push(ALWAYS);
        }
        RequestView {
            id: pending.id.clone(),
            title: pending.title.clone(),
            body: pending.body.clone(),
            buttons,
        }
    }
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

fn session_actions(state: &str) -> Vec<&'static str> {
    let mut actions = vec![OPEN_SESSION];
    if state == "esperando" || state == "terminou" {
        actions.push(DISMISS);
    }
    actions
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
    let parsed = time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339)
        .ok()?;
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
                session("wait-new", "wait-new", "esperando", "2026-11-29T09:00:00.000Z"),
                asking,
                session("run-old", "run-old", "rodando", "2026-11-29T08:00:00.000Z"),
                session("wait-old", "wait-old", "esperando", "2026-11-29T07:00:00.000Z"),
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
        assert_eq!(view.sessions[0].requests[0].buttons, vec![APPROVE, DENY, ALWAYS]);
        assert_eq!(view.sessions[1].requests[0].buttons, vec![APPROVE, DENY]);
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
        let mut labels: Vec<&str> = view.sessions[0].requests[0].buttons.clone();
        labels.extend(view.sessions[1].actions.iter().copied());
        assert_eq!(
            labels,
            vec![APPROVE, DENY, ALWAYS, OPEN_SESSION, DISMISS]
        );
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
}
