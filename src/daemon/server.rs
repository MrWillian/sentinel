//! HTTP server of the daemon: router, token check, health and sessions (design: daemon::server).

use crate::config::Config;
use crate::daemon::integrations::Integrations;
use crate::daemon::state::State;
use crate::daemon::{
    agents, decision, events, integrations, permission, seen, session_actions, stream,
};
use crate::eventlog::EventLog;
use crate::focus::Cancel;
use crate::notifier::{Notifier, NotifierEvent};
use crate::token;
use axum::extract::{Request, State as AxState};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use std::future::Future;
use std::io;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, watch, Mutex};

/// Everything the handlers share.
#[derive(Clone)]
pub struct Ctx {
    pub state: Arc<Mutex<State>>,
    /// Agents whose events were not recognized; `GET /v1/integrations` and `status`.
    pub integrations: Arc<Mutex<Integrations>>,
    pub notifier: Arc<dyn Notifier>,
    pub eventlog: Arc<EventLog>,
    pub config: Config,
    pub token: String,
    /// Connected `GET /v1/stream` clients. Permission requests stay quiet while it is non-zero.
    pub clients: watch::Sender<usize>,
    /// Set on shutdown so a hung Orca workspace lookup stops and kills its group.
    pub cancel: Cancel,
}

impl Ctx {
    pub fn new(
        config: Config,
        token: String,
        notifier: Arc<dyn Notifier>,
        eventlog: EventLog,
    ) -> Ctx {
        let ttl = Duration::from_secs(config.session_ttl_mins * 60);
        Ctx {
            state: Arc::new(Mutex::new(State::new(ttl))),
            integrations: Arc::new(Mutex::new(Integrations::default())),
            notifier,
            eventlog: Arc::new(eventlog),
            config,
            token,
            clients: watch::channel(0).0,
            cancel: Cancel::new(),
        }
    }
}

/// `Ctx` plus the shutdown signal that pending requests wait on.
#[derive(Clone)]
pub(crate) struct App {
    pub ctx: Ctx,
    pub shutdown: watch::Receiver<bool>,
}

/// Listens on `127.0.0.1:<port>` only; a busy port yields an error naming it.
pub async fn bind(cfg: &Config) -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, cfg.port))
        .await
        .map_err(|e| {
            let msg = if e.kind() == io::ErrorKind::AddrInUse {
                format!("porta {} em uso", cfg.port)
            } else {
                format!("não foi possível escutar em 127.0.0.1:{}: {e}", cfg.port)
            };
            io::Error::new(e.kind(), msg)
        })
}

/// Serves until `shutdown` completes, then answers pending requests and stops.
pub async fn serve(
    listener: TcpListener,
    ctx: Ctx,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    let (stop_tx, stop_rx) = watch::channel(false);
    let app = App {
        ctx,
        shutdown: stop_rx,
    };
    let cancel = app.ctx.cancel.clone();
    let dispatcher = tokio::spawn(dispatch(app.clone(), app.ctx.notifier.subscribe()));
    let expirer = tokio::spawn(expire_sessions(app.ctx.state.clone()));
    let router = Router::new()
        .route("/v1/health", get(health))
        .route("/v1/sessions", get(sessions))
        .route("/v1/integrations", get(integrations::handle))
        .route("/v1/stream", get(stream::handle))
        .route("/v1/permission", post(permission::handle))
        .route("/v1/event", post(events::handle))
        .route("/v1/agents/{agent}/event", post(agents::handle))
        .route("/v1/requests/{id}/decision", post(decision::handle))
        .route("/v1/requests/{id}/seen", post(seen::handle))
        .route("/v1/sessions/{id}/open", post(session_actions::open))
        .route("/v1/sessions/{id}/dismiss", post(session_actions::dismiss))
        .layer(middleware::from_fn_with_state(app.clone(), auth))
        .with_state(app);
    let result = axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            shutdown.await;
            cancel.cancel();
            let _ = stop_tx.send(true);
        })
        .await;
    dispatcher.abort();
    expirer.abort();
    result
}

/// Sessions with no request and no event for the TTL leave the stream even
/// when nobody calls HTTP.
async fn expire_sessions(state: Arc<Mutex<State>>) {
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tick.tick().await;
    loop {
        tick.tick().await;
        state.lock().await.expire(Instant::now());
    }
}

/// Routes clicks and closes from the notifier to whoever owns the notification.
async fn dispatch(app: App, mut events: broadcast::Receiver<NotifierEvent>) {
    loop {
        match events.recv().await {
            Ok(NotifierEvent::OwnerChanged) => {
                let _ = app.ctx.state.lock().await.forget_notifications();
            }
            Ok(event) => {
                if !permission::on_event(&app, &event).await {
                    events::on_event(&app, &event).await;
                }
            }
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => break,
        }
    }
}

/// Rejects any request without the Bearer token before it reaches a handler.
async fn auth(AxState(app): AxState<App>, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| token::matches(v, &app.ctx.token));
    if !ok {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}

async fn health() -> &'static str {
    "ok"
}

async fn sessions(AxState(app): AxState<App>) -> Response {
    let mut st = app.ctx.state.lock().await;
    st.expire(Instant::now());
    Json(st.snapshot()).into_response()
}
