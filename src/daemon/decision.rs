//! `POST /v1/requests/{id}/decision` (WID-13, WID-16, WID-27, WID-28).

use crate::daemon::server::App;
use crate::daemon::state::{Origin, Resolution};
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State as AxState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub(crate) struct DecisionBody {
    action: String,
}

pub(crate) async fn handle(
    AxState(app): AxState<App>,
    Path(id): Path<String>,
    body: Result<Json<DecisionBody>, JsonRejection>,
) -> Response {
    let Ok(Json(body)) = body else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let resolution = match body.action.as_str() {
        "approve" => Resolution::Approve,
        "deny" => Resolution::Deny,
        "always" => Resolution::Always,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let mut st = app.ctx.state.lock().await;
    let Some(req) = st.find_public(&id) else {
        return StatusCode::CONFLICT.into_response();
    };
    let needs_approval = matches!(resolution, Resolution::Approve | Resolution::Always);
    if st.is_terminal_only(req)
        || (needs_approval && !st.allows_approve(req))
        || (resolution == Resolution::Always && !st.allows_always(req))
    {
        return StatusCode::CONFLICT.into_response();
    }
    if !st.resolve_from(req, resolution, Origin::Widget) {
        return StatusCode::CONFLICT.into_response();
    }
    Json(json!({ "ok": true })).into_response()
}
