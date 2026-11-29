//! Snapshot diff for `GET /v1/stream` (WID-08, WID-15, WID-25).

use crate::protocol::{PendingInfo, RequestEvent, SessionInfo, SessionsResponse, StreamEvent};
use std::collections::{HashMap, HashSet};

/// Events that turn `before` into `after`.
///
/// A session is `session` when it appears or a field other than `pending` changes,
/// and `gone` when it disappears. A request is `pending` when its id appears and
/// `resolved` when it disappears. Pending-only changes do not repeat the session.
pub fn diff(before: &SessionsResponse, after: &SessionsResponse) -> Vec<StreamEvent> {
    let before_by_id = by_id(before);
    let after_by_id = by_id(after);
    let mut events = Vec::new();

    for session in &before.sessions {
        if after_by_id.contains_key(session.id.as_str()) {
            continue;
        }
        events.push(StreamEvent::SessionGone {
            id: session.id.clone(),
        });
        for pending in &session.pending {
            events.push(request_event(&session.id, pending, "resolved"));
        }
    }

    for session in &after.sessions {
        let changed = match before_by_id.get(session.id.as_str()) {
            None => true,
            Some(old) => session_changed(old, session),
        };
        if changed {
            events.push(StreamEvent::Session(session.clone()));
        }
        let known = before_by_id
            .get(session.id.as_str())
            .map(|old| pending_ids(old))
            .unwrap_or_default();
        for pending in &session.pending {
            if !known.contains(pending.id.as_str()) {
                events.push(request_event(&session.id, pending, "pending"));
            }
        }
    }

    for session in &before.sessions {
        let Some(now) = after_by_id.get(session.id.as_str()) else {
            continue;
        };
        let still = pending_ids(now);
        for pending in &session.pending {
            if !still.contains(pending.id.as_str()) {
                events.push(request_event(&session.id, pending, "resolved"));
            }
        }
    }

    events
}

fn by_id(snapshot: &SessionsResponse) -> HashMap<&str, &SessionInfo> {
    snapshot
        .sessions
        .iter()
        .map(|session| (session.id.as_str(), session))
        .collect()
}

fn pending_ids(session: &SessionInfo) -> HashSet<&str> {
    session
        .pending
        .iter()
        .map(|pending| pending.id.as_str())
        .collect()
}

fn session_changed(before: &SessionInfo, after: &SessionInfo) -> bool {
    before.name != after.name
        || before.cwd != after.cwd
        || before.last_event != after.last_event
        || before.state != after.state
        || before.state_since != after.state_since
        || before.snippet != after.snippet
}

fn request_event(session_id: &str, pending: &PendingInfo, status: &str) -> StreamEvent {
    StreamEvent::Request(RequestEvent {
        id: pending.id.clone(),
        session_id: session_id.to_string(),
        tool: pending.tool.clone(),
        subject: pending.subject.clone(),
        title: pending.title.clone(),
        body: pending.body.clone(),
        created_at: pending.created_at.clone(),
        can_always: pending.can_always,
        status: status.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, state: &str) -> SessionInfo {
        SessionInfo {
            id: id.to_string(),
            name: format!("name-{id}"),
            cwd: format!("/tmp/{id}"),
            last_event: "Stop".into(),
            pending: Vec::new(),
            state: state.into(),
            state_since: "2026-11-29T00:00:00.000Z".into(),
            snippet: None,
        }
    }

    fn pending(id: &str) -> PendingInfo {
        PendingInfo {
            tool: "Bash".into(),
            subject: format!("cmd-{id}"),
            id: id.into(),
            created_at: "2026-11-29T00:00:01.000Z".into(),
            can_always: true,
            title: format!("title-{id}"),
            body: format!("body-{id}"),
        }
    }

    fn snap(sessions: Vec<SessionInfo>) -> SessionsResponse {
        SessionsResponse { sessions }
    }

    #[test]
    fn new_session_is_a_session_event() {
        let after = session("s1", "rodando");
        let events = diff(&snap(vec![]), &snap(vec![after.clone()]));
        assert_eq!(events, vec![StreamEvent::Session(after)]);
    }

    #[test]
    fn changed_session_is_a_session_event() {
        let before = session("s1", "rodando");
        let mut after = before.clone();
        after.state = "terminou".into();
        let untouched = session("s2", "esperando");
        let events = diff(
            &snap(vec![before, untouched.clone()]),
            &snap(vec![after.clone(), untouched]),
        );
        assert_eq!(events, vec![StreamEvent::Session(after)]);
    }

    #[test]
    fn missing_session_is_gone() {
        let gone = session("s1", "terminou");
        let stays = session("s2", "rodando");
        let events = diff(&snap(vec![gone.clone(), stays.clone()]), &snap(vec![stays]));
        assert_eq!(
            events,
            vec![StreamEvent::SessionGone {
                id: gone.id.clone()
            }]
        );
    }

    #[test]
    fn new_request_is_pending() {
        let mut before = session("s1", "esperando");
        let mut after = before.clone();
        let added = pending("r-1");
        after.pending.push(added.clone());
        before.pending.clear();
        let events = diff(&snap(vec![before]), &snap(vec![after]));
        assert_eq!(events, vec![request_event("s1", &added, "pending")]);
    }

    #[test]
    fn missing_request_is_resolved() {
        let mut before = session("s1", "pede_permissao");
        let removed = pending("r-1");
        before.pending.push(removed.clone());
        let mut after = before.clone();
        after.pending.clear();
        after.state = "pede_permissao".into();
        let events = diff(&snap(vec![before]), &snap(vec![after]));
        assert_eq!(events, vec![request_event("s1", &removed, "resolved")]);
    }

    #[test]
    fn equal_snapshots_emit_nothing() {
        let sessions = snap(vec![session("s1", "rodando")]);
        assert!(diff(&sessions, &sessions).is_empty());
    }

    #[test]
    fn gone_session_resolves_its_requests() {
        let mut gone = session("s1", "pede_permissao");
        let open = pending("r-9");
        gone.pending.push(open.clone());
        let events = diff(&snap(vec![gone.clone()]), &snap(vec![]));
        assert_eq!(
            events,
            vec![
                StreamEvent::SessionGone { id: gone.id },
                request_event("s1", &open, "resolved"),
            ]
        );
    }
}
