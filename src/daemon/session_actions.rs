//! `POST /v1/sessions/{id}/open` and `/dismiss` (WID-40, WID-41).

use crate::daemon::server::App;
use crate::focus::{self, FocusEnv, Target};
use axum::extract::{Path, State as AxState};
use axum::http::StatusCode;

pub(crate) async fn open(AxState(app): AxState<App>, Path(id): Path<String>) -> StatusCode {
    open_session(&app, &id).await
}

pub(crate) async fn dismiss(AxState(app): AxState<App>, Path(id): Path<String>) -> StatusCode {
    dismiss_session(&app, &id).await
}

/// Same `Abrir sessão` as the status notification (AD-003). `404` when the session is gone.
pub(crate) async fn open_session(app: &App, session_id: &str) -> StatusCode {
    let target = {
        let st = app.ctx.state.lock().await;
        let Some(session) = st.session(session_id) else {
            return StatusCode::NOT_FOUND;
        };
        Target {
            id: session.id.clone(),
            name: st.display_name(session_id),
            cwd: session.cwd.clone(),
            claude: session.claude,
            agent: session.agent,
            origin: session.origin.clone(),
        }
    };
    let notifier = app.ctx.notifier.clone();
    tokio::spawn(async move {
        focus::open_session(&target, &FocusEnv::from_process(), notifier.as_ref()).await;
    });
    StatusCode::ACCEPTED
}

/// Sets `dispensada` and closes the status notification, except while the session
/// is `rodando`: that one stays, and the route still answers `200`. `404` when the session is gone.
pub(crate) async fn dismiss_session(app: &App, session_id: &str) -> StatusCode {
    let notif = {
        let mut st = app.ctx.state.lock().await;
        let Some(notif) = st.dismiss(session_id) else {
            return StatusCode::NOT_FOUND;
        };
        notif
    };
    if let Some(id) = notif {
        app.ctx.notifier.close(id).await;
    }
    StatusCode::OK
}
