//! `POST /v1/agents/{agent}/event`: the agent's own payload, translated here
//! (design: daemon). Only opencode sends it; the others post the daemon bodies.

use crate::agent::Agent;
use crate::agents::opencode::{self, Translated};
use crate::daemon::opencode_client::OpencodeReply;
use crate::daemon::server::App;
use crate::daemon::state::{PendingRender, Resolution, State};
use crate::daemon::{events, permission};
use crate::eventlog::LogEntry;
use crate::protocol::PermissionBody;
use crate::render;
use axum::extract::{Path, State as AxState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;
use std::time::{Duration, Instant, SystemTime};

pub(crate) async fn handle(
    AxState(app): AxState<App>,
    Path(name): Path<String>,
    Json(envelope): Json<Value>,
) -> Response {
    let Some(agent) = Agent::from_wire(&name) else {
        note_unrecognized(&app, None).await;
        return StatusCode::BAD_REQUEST.into_response();
    };
    if agent != Agent::Opencode {
        return StatusCode::NOT_FOUND.into_response();
    }
    let event = &envelope["event"];
    match opencode::translate(&envelope) {
        Translated::Event(body) => {
            // Every plugin instance sends every event (spike, section 2).
            {
                let mut st = app.ctx.state.lock().await;
                if let Some(id) = event["id"].as_str() {
                    if !st.first_sight(id) {
                        return StatusCode::ACCEPTED.into_response();
                    }
                }
                // A turn that ended, interrupted or not, leaves nothing to ask,
                // and opencode says nothing else about the request.
                if body.hook_event == "Stop" {
                    st.cancel_requests(&State::session_key(agent, &body.session_id));
                }
            }
            events::handle(AxState(app), Json(*body))
                .await
                .into_response()
        }
        Translated::Permission(body) => {
            let id = event["data"]["id"].as_str().map(str::to_string);
            permission::decide(app, *body, id)
                .await
                .map(|Json(answer)| Json(OpencodeReply::from(answer)))
                .into_response()
        }
        Translated::Replied(id) => {
            app.ctx.integrations.lock().await.note_recognized(agent);
            app.ctx.state.lock().await.reply_external(&id);
            StatusCode::ACCEPTED.into_response()
        }
        Translated::ReplyFailed {
            request,
            id,
            error,
            pending,
        } => {
            reply_failed(&app, *request, id, &error, pending).await;
            StatusCode::ACCEPTED.into_response()
        }
        Translated::Ignore => {
            app.ctx.integrations.lock().await.note_recognized(agent);
            StatusCode::ACCEPTED.into_response()
        }
        Translated::Unrecognized(_) => {
            note_unrecognized(&app, Some(agent)).await;
            StatusCode::ACCEPTED.into_response()
        }
    }
}

/// Logs the failure and, while opencode still asks, puts the request back on the
/// card without buttons: it can only be answered in the terminal.
async fn reply_failed(
    app: &App,
    mut request: PermissionBody,
    external: String,
    error: &str,
    pending: bool,
) {
    let error = render::shown(error, render::LIMIT);
    eprintln!("sentinel daemon: o opencode não recebeu a decisão de {external}: {error}");
    app.ctx.eventlog.append(&LogEntry::from_permission(
        &request,
        None,
        Some("reply_failed"),
        None,
    ));
    if !pending {
        return;
    }
    // No "Sempre permitir" line: there is no button to go with it.
    request.permission_suggestions.clear();
    let key = State::session_key(Agent::Opencode, &request.session_id);
    let (id, answered) = {
        let mut st = app.ctx.state.lock().await;
        if st.has_open_request(&external) {
            return;
        }
        let title = st.display_name(&key);
        let (id, answered) = st.add_pending_rendered(
            &key,
            &render::visible(&request.tool).concat(),
            &render::stream_subject(&request),
            Instant::now(),
            PendingRender {
                title,
                body: format!(
                    "{}\nResponda no terminal do opencode.",
                    render::permission_plain(&request)
                ),
                can_always: false,
                always_rule: None,
                can_approve: false,
                created_at: SystemTime::now(),
            },
        );
        st.set_external(id, external);
        st.set_terminal_only(id);
        (id, answered)
    };
    let app = app.clone();
    let limit = Duration::from_secs(app.ctx.config.timeout_secs);
    tokio::spawn(async move {
        let timed_out = tokio::time::timeout(limit, answered).await.is_err();
        let mut st = app.ctx.state.lock().await;
        if timed_out {
            st.resolve(id, Resolution::Timeout);
        }
        st.remove_pending(id);
    });
}

async fn note_unrecognized(app: &App, agent: Option<Agent>) {
    app.ctx
        .integrations
        .lock()
        .await
        .note_unrecognized(agent, SystemTime::now());
}
