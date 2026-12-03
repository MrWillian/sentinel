//! `POST /v1/requests/{id}/seen` (WSEC-08, WSEC-09). Confirms the widget showed the request.

use crate::daemon::server::App;
use axum::extract::{Path, State as AxState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

pub(crate) async fn handle(AxState(app): AxState<App>, Path(id): Path<String>) -> Response {
    let mut st = app.ctx.state.lock().await;
    let Some(req) = st.find_public(&id) else {
        return StatusCode::CONFLICT.into_response();
    };
    if st.origin(req).is_some() {
        return StatusCode::CONFLICT.into_response();
    }
    if !st.mark_seen(&id) {
        return StatusCode::CONFLICT.into_response();
    }
    Json(json!({ "ok": true })).into_response()
}
