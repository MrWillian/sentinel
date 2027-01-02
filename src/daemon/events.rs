//! `POST /v1/event`: `202` at once, then one status notification per session (design: daemon::server).

use crate::agent::Agent;
use crate::daemon::integrations::is_recognized_event;
use crate::daemon::server::App;
use crate::daemon::state::State;
use crate::daemon::{session_actions, workspace};
use crate::eventlog::LogEntry;
use crate::notifier::NotifierEvent;
use crate::protocol::EventBody;
use crate::{render, transcript};
use axum::extract::State as AxState;
use axum::http::StatusCode;
use axum::Json;
use std::path::Path;
use std::time::{Instant, SystemTime};

pub(crate) async fn handle(AxState(app): AxState<App>, Json(body): Json<EventBody>) -> StatusCode {
    let Some(agent) = body.agent() else {
        app.ctx
            .integrations
            .lock()
            .await
            .note_unrecognized(None, SystemTime::now());
        return StatusCode::BAD_REQUEST;
    };
    if !is_recognized_event(&body.hook_event) {
        app.ctx
            .integrations
            .lock()
            .await
            .note_unrecognized(Some(agent), SystemTime::now());
        return StatusCode::ACCEPTED;
    }
    app.ctx.integrations.lock().await.note_recognized(agent);
    // An observe-only agent never waits or asks; these events cannot create a
    // session in `esperando` or move one there (Cursor AC 3, AGE-04).
    if !agent.can_decide()
        && matches!(
            body.hook_event.as_str(),
            "PermissionRequest" | "Notification"
        )
    {
        if cfg!(debug_assertions) {
            eprintln!(
                "sentinel daemon: evento {} de {} ignorado (só observação)",
                body.hook_event,
                agent.label()
            );
        }
        return StatusCode::ACCEPTED;
    }
    let now = Instant::now();
    let deferred = deferred_transcript(&body);
    let (pid, starttime) = body.process();
    let key = State::session_key(agent, &body.session_id);
    {
        let mut st = app.ctx.state.lock().await;
        st.expire(now);
        // The Cursor and the Grok can end a turn twice, or late. A repeated end
        // is ignored whole: no state change, even if the next turn is already
        // running.
        let turn = body
            .generation_id
            .as_deref()
            .filter(|_| matches!(agent, Agent::Cursor | Agent::Grok) && body.hook_event == "Stop");
        if turn.is_some_and(|turn| st.turn_ended(&key, turn)) {
            return StatusCode::ACCEPTED;
        }
        // A Grok prompt that arrives after the end of its own turn is ignored
        // too: no later report would take the session out of `rodando`.
        let prompt = body
            .generation_id
            .as_deref()
            .filter(|_| agent == Agent::Grok && body.hook_event == "UserPromptSubmit");
        if prompt.is_some_and(|turn| st.turn_ended(&key, turn)) {
            return StatusCode::ACCEPTED;
        }
        st.touch_session_with_agent(
            agent,
            &body.session_id,
            &body.cwd,
            &body.hook_event,
            pid,
            starttime,
            now,
            body.notification_type.as_deref(),
        );
        st.set_origin(&key, body.origin.clone(), pid.is_some());
        if let Some(turn) = turn {
            st.end_turn(&key, turn);
        }
        if let Some(turn) = prompt {
            st.start_turn(&key, turn);
        }
        match body.hook_event.as_str() {
            "UserPromptSubmit" => st.set_snippet(&key, None),
            // `None` clears it: a `NO_REPLY` reply leaves no snippet (AD-047).
            "Stop" | "StopFailure" if !deferred => {
                st.set_snippet(&key, render::snippet(&body, None));
            }
            "Notification" => {
                if let Some(text) = render::snippet(&body, None) {
                    st.set_snippet(&key, Some(text));
                }
            }
            _ => {}
        }
    }
    workspace::ensure(&app.ctx.state, &key, &app.ctx.cancel).await;
    app.ctx.eventlog.append(&LogEntry::from_event(&body));
    tokio::spawn(async move {
        let fallback = deferred
            .then(|| {
                body.transcript_path
                    .as_deref()
                    .and_then(|path| transcript::last_assistant_text(Path::new(path)))
            })
            .flatten();
        notify(app, body, key, fallback, deferred).await;
    });
    StatusCode::ACCEPTED
}

/// `Stop` without its own message reads the JSONL after the `202`, once.
fn deferred_transcript(body: &EventBody) -> bool {
    body.hook_event == "Stop"
        && body
            .last_assistant_message
            .as_deref()
            .is_none_or(|m| m.trim().is_empty())
        && body.transcript_path.is_some()
}

/// Shows the status notification, replacing the session's visible one.
/// `fallback` is the transcript text already read for this event.
async fn notify(
    app: App,
    body: EventBody,
    key: String,
    fallback: Option<String>,
    store_snippet: bool,
) {
    if store_snippet {
        let text = render::snippet(&body, fallback.as_deref());
        app.ctx.state.lock().await.set_snippet(&key, text);
    }
    if render::is_no_reply(&body, fallback.as_deref()) {
        // A silent reply leaves no status notification: close the previous one.
        let previous = app.ctx.state.lock().await.take_status_notif(&key);
        if let Some(id) = previous {
            app.ctx.notifier.close(id).await;
        }
        return;
    }
    let agent = body.agent().unwrap_or(Agent::Claude);
    let (name, label, replaces, gen) = {
        let st = app.ctx.state.lock().await;
        let label = (st.agents_in_use() >= 2).then(|| agent.label());
        (
            st.display_name(&key),
            label,
            st.status_notif(&key),
            st.notif_generation(),
        )
    };
    let Some(mut spec) = render::status_with_label(&body, &name, fallback.as_deref(), label)
        .or_else(|| render::end_without_text(&body, &name, label))
    else {
        return;
    };
    spec.replaces_id = replaces;
    if let Ok(id) = app.ctx.notifier.show(spec).await {
        let mut st = app.ctx.state.lock().await;
        // A later generation already put a new-server notification on screen;
        // do not point the session at this in-flight show's id.
        if st.notif_generation() == gen || st.status_notif(&key).is_none() {
            st.set_status_notif(&key, Some(id));
        }
    }
}

/// Handles clicks and closes of status notifications; `false` when the
/// notification is no session's status notification.
pub(crate) async fn on_event(app: &App, event: &NotifierEvent) -> bool {
    let (id, key) = match event {
        NotifierEvent::Action { id, key } => (*id, Some(key.as_str())),
        NotifierEvent::Closed { id, .. } => (*id, None),
        NotifierEvent::OwnerChanged => return false,
    };
    let mut st = app.ctx.state.lock().await;
    let Some(session) = st.session_by_status_notif(id) else {
        return false;
    };
    match key {
        // Gone from the screen: the next status event shows a new one.
        None => st.set_status_notif(&session, None),
        Some("dismiss") => {
            st.set_status_notif(&session, None);
            drop(st);
            app.ctx.notifier.close(id).await;
        }
        Some("open") => {
            drop(st);
            let _ = session_actions::open_session(app, &session).await;
        }
        Some(_) => {}
    }
    true
}
