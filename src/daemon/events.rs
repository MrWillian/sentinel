//! `POST /v1/event`: `202` at once, then one status notification per session (design: daemon::server).

use crate::daemon::server::App;
use crate::eventlog::LogEntry;
use crate::focus::{self, FocusEnv, Target};
use crate::notifier::NotifierEvent;
use crate::protocol::EventBody;
use crate::{render, transcript};
use axum::extract::State as AxState;
use axum::http::StatusCode;
use axum::Json;
use std::path::Path;
use std::time::Instant;

pub(crate) async fn handle(AxState(app): AxState<App>, Json(body): Json<EventBody>) -> StatusCode {
    let now = Instant::now();
    {
        let mut st = app.ctx.state.lock().await;
        st.expire(now);
        st.touch_session_with(
            &body.session_id,
            &body.cwd,
            &body.hook_event,
            body.claude_pid,
            now,
            body.notification_type.as_deref(),
        );
    }
    app.ctx.eventlog.append(&LogEntry::from_event(&body));
    tokio::spawn(notify(app, body));
    StatusCode::ACCEPTED
}

/// Shows the status notification, replacing the session's visible one.
async fn notify(app: App, body: EventBody) {
    let has_message = body
        .last_assistant_message
        .as_deref()
        .is_some_and(|m| !m.trim().is_empty());
    let fallback = match (&*body.hook_event, has_message, &body.transcript_path) {
        ("Stop", false, Some(path)) => transcript::last_assistant_text(Path::new(path)),
        _ => None,
    };
    let (name, replaces, gen) = {
        let st = app.ctx.state.lock().await;
        (
            st.display_name(&body.session_id),
            st.status_notif(&body.session_id),
            st.notif_generation(),
        )
    };
    let Some(mut spec) = render::status(&body, &name, fallback.as_deref()) else {
        return;
    };
    spec.replaces_id = replaces;
    if let Ok(id) = app.ctx.notifier.show(spec).await {
        let mut st = app.ctx.state.lock().await;
        // A later generation already put a new-server notification on screen;
        // do not point the session at this in-flight show's id.
        if st.notif_generation() == gen || st.status_notif(&body.session_id).is_none() {
            st.set_status_notif(&body.session_id, Some(id));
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
            if let Some(s) = st.session(&session) {
                let target = Target {
                    name: st.display_name(&session),
                    cwd: s.cwd.clone(),
                    claude_pid: s.claude_pid,
                };
                let notifier = app.ctx.notifier.clone();
                tokio::spawn(async move {
                    focus::open_session(&target, &FocusEnv::from_process(), notifier.as_ref())
                        .await;
                });
            }
        }
        Some(_) => {}
    }
    true
}
