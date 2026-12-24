//! `POST /v1/agents/{agent}/event`: the agent's own payload, translated here
//! (design: daemon). Only opencode sends it; the others post the daemon bodies.

use crate::agent::Agent;
use crate::agents::opencode::{self, Translated};
use crate::daemon::opencode_client::OpencodeReply;
use crate::daemon::server::App;
use crate::daemon::{events, permission};
use axum::extract::{Path, State as AxState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;
use std::time::SystemTime;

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
            if let Some(id) = event["id"].as_str() {
                if !app.ctx.state.lock().await.first_sight(id) {
                    return StatusCode::ACCEPTED.into_response();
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

async fn note_unrecognized(app: &App, agent: Option<Agent>) {
    app.ctx
        .integrations
        .lock()
        .await
        .note_unrecognized(agent, SystemTime::now());
}
