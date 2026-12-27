//! `POST /v1/permission`: one notification per request, first resolution wins (design: daemon::server).

use crate::agent::Agent;
use crate::daemon::server::App;
use crate::daemon::state::{Origin, PendingRender, RequestId, Resolution, State};
use crate::daemon::workspace;
use crate::eventlog::LogEntry;
use crate::hook::translate::DENY_MESSAGE;
use crate::notifier::{Notifier, NotifierEvent, NotifyError, CLOSED_BY_CALL};
use crate::protocol::{
    first_allow_rule, Decision, DecisionResponse, NotificationSpec, PermissionBody,
};
use crate::render;
use axum::extract::State as AxState;
use axum::http::StatusCode;
use axum::Json;
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;

/// How long a connected widget has to confirm a request is on screen.
const ACK_WINDOW: Duration = Duration::from_secs(3);

pub(crate) async fn handle(
    AxState(app): AxState<App>,
    Json(body): Json<PermissionBody>,
) -> Result<Json<DecisionResponse>, StatusCode> {
    decide(app, body, None).await
}

/// `handle` for a request the agent names with `external`, so it can be
/// deduplicated and closed by the agent's own reply.
pub(crate) async fn decide(
    app: App,
    body: PermissionBody,
    external: Option<String>,
) -> Result<Json<DecisionResponse>, StatusCode> {
    let Some(agent) = body.agent() else {
        app.ctx
            .integrations
            .lock()
            .await
            .note_unrecognized(None, SystemTime::now());
        return Err(StatusCode::BAD_REQUEST);
    };
    app.ctx.integrations.lock().await.note_recognized(agent);
    // An agent that is only observed gets no decision, and its request says
    // nothing about the session: it is neither created nor moved (AGE-04).
    if !agent.can_decide() {
        return Ok(Json(DecisionResponse::default()));
    }
    let started = Instant::now();
    let (pid, starttime) = body.process();
    let key = State::session_key(agent, &body.session_id);
    let terminal_only = render::terminal_only(&body);
    let pending = {
        let mut st = app.ctx.state.lock().await;
        st.expire(started);
        if external.as_deref().is_some_and(|id| st.knows_external(id)) {
            return Ok(Json(DecisionResponse::default()));
        }
        st.touch_session_with_agent(
            agent,
            &body.session_id,
            &body.cwd,
            &body.hook_event,
            pid,
            starttime,
            started,
            None,
        );
        st.set_origin(&key, body.origin.clone(), pid.is_some());
        let name = st.display_name(&key);
        let label = (st.agents_in_use() >= 2).then(|| agent.label());
        let spec = render::permission_with_label(&body, &name, label);
        let notification_actions: Vec<String> =
            spec.actions.iter().map(|(key, _)| key.clone()).collect();
        let subject = render::body_subject(&body);
        let (id, rx) = st.add_pending_rendered(
            &key,
            &body.tool,
            &subject,
            started,
            PendingRender {
                title: spec.title.clone(),
                // The stream and the widget render no markup, so they get the
                // unescaped body; `spec.body` stays escaped for the notification.
                body: render::permission_plain(&body),
                can_always: render::can_always(&body),
                can_approve: render::can_approve(&body),
                created_at: std::time::SystemTime::now(),
            },
        );
        st.set_notification_actions(id, notification_actions);
        if let Some(external) = external {
            st.set_external(id, external);
        }
        if terminal_only {
            st.set_terminal_only(id);
        }
        (id, rx, spec)
    };
    workspace::ensure(&app.ctx.state, &key, &app.ctx.cancel).await;
    let (id, mut rx, spec) = pending;
    let body = Arc::new(body);
    let notif_gen = app.ctx.state.lock().await.notif_generation();
    let mut guard = PendingGuard {
        app: app.clone(),
        id,
        notif: None,
        notif_gen,
        body: body.clone(),
        started,
        armed: true,
    };
    // The timeout counts from the request's arrival, so a late `Notify`
    // (the widget disconnected) uses up the same deadline.
    let deadline =
        tokio::time::Instant::from_std(started) + Duration::from_secs(app.ctx.config.timeout_secs);
    let connected = clients_connected(&app);
    let seen = app.ctx.state.lock().await.seen_receiver(id);
    let resolution = if !connected {
        show_and_wait(&app, &mut guard, spec, id, &mut rx, deadline).await
    } else {
        match quiet(&app, id, &mut rx, deadline, started, seen).await {
            Quiet::Done(resolution) => resolution,
            Quiet::Show => show_and_wait(&app, &mut guard, spec, id, &mut rx, deadline).await,
        }
    };
    guard.armed = false;
    // Spawned so the cleanup finishes even if the hook goes away meanwhile.
    let _ = tokio::spawn(finish(
        app.clone(),
        id,
        guard.notif,
        guard.notif_gen,
        body.clone(),
        resolution,
        started.elapsed(),
    ))
    .await;
    Ok(Json(response(&body, resolution)))
}

fn clients_connected(app: &App) -> bool {
    *app.ctx.clients.borrow() > 0
}

enum Quiet {
    Done(Resolution),
    Show,
}

/// No notification while a stream client is connected and has confirmed the
/// request. The deadline is the one from arrival. `Show` means the last client
/// left, or three seconds passed with no `seen`, and the request is still open.
async fn quiet(
    app: &App,
    id: RequestId,
    rx: &mut oneshot::Receiver<Resolution>,
    deadline: tokio::time::Instant,
    started: Instant,
    seen: Option<watch::Receiver<bool>>,
) -> Quiet {
    let mut clients = app.ctx.clients.subscribe();
    let mut shutdown = app.shutdown.clone();
    // `wait_for` yields a `Ref` that is not `Send`. Drop it inside the branch
    // so this future stays `Send`.
    let left = async move {
        let _ = clients.wait_for(|n| *n == 0).await;
    };
    let stopping = async move {
        let _ = shutdown.wait_for(|stop| *stop).await;
    };
    let mut seen = seen.unwrap_or_else(|| watch::channel(false).1);
    let ack_at = tokio::time::Instant::from_std(started) + ACK_WINDOW;
    // `select!`'s `if` is evaluated once, before the sleep, so a `seen` that
    // arrives during the window would not disable the branch. Check after.
    let ack = async move {
        tokio::time::sleep_until(ack_at).await;
        if *seen.borrow_and_update() {
            std::future::pending::<()>().await;
        }
    };
    // `biased`, and `stopping` before `left`: the daemon sets the flag before it
    // closes the streams, so when the last client leaves *because* of a shutdown
    // both branches are ready. An unbiased draw could pick `left` and show a
    // banner for a daemon that is already going away (B1 of the review). A real
    // decision still wins, since `rx` is polled first.
    tokio::select! {
        biased;
        r = &mut *rx => Quiet::Done(r.unwrap_or(Resolution::NotifyError)),
        _ = stopping => Quiet::Done(claim(app, id, rx, Resolution::Shutdown).await),
        _ = tokio::time::sleep_until(deadline) => {
            Quiet::Done(claim(app, id, rx, Resolution::Timeout).await)
        }
        _ = left => Quiet::Show,
        _ = ack => Quiet::Show,
    }
}

/// Shows the notification and waits. A decision that won before `show` returns
/// is kept.
///
/// The show task is spawned only after checking the shutdown flag: when the
/// `stopping` branch wins, nothing may ever reach the notification server, so a
/// widget that got `200` from `seen` never sees the banner appear afterwards
/// (B1 of the review).
async fn show_and_wait(
    app: &App,
    guard: &mut PendingGuard,
    spec: NotificationSpec,
    id: RequestId,
    rx: &mut oneshot::Receiver<Resolution>,
    deadline: tokio::time::Instant,
) -> Resolution {
    let mut shutdown = app.shutdown.clone();
    let stopping = async move {
        let _ = shutdown.wait_for(|stop| *stop).await;
    };
    if *app.shutdown.borrow() {
        return claim(app, id, rx, Resolution::Shutdown).await;
    }
    let mut show = ShowTask::spawn(app, spec);
    tokio::select! {
        biased;
        r = &mut *rx => r.unwrap_or(Resolution::NotifyError),
        _ = stopping => claim(app, id, rx, Resolution::Shutdown).await,
        _ = tokio::time::sleep_until(deadline) => claim(app, id, rx, Resolution::Timeout).await,
        r = show.join() => match r {
            Err(_) => claim(app, id, rx, Resolution::NotifyError).await,
            Ok(notif) => {
                guard.notif = Some(notif);
                app.ctx.state.lock().await.set_notif_id(id, notif, Instant::now());
                wait(app, id, rx, deadline).await
            }
        },
    }
}

/// Waits for a click or a close, the deadline, or shutdown.
async fn wait(
    app: &App,
    id: RequestId,
    rx: &mut oneshot::Receiver<Resolution>,
    deadline: tokio::time::Instant,
) -> Resolution {
    let mut shutdown = app.shutdown.clone();
    let fallback = tokio::select! {
        biased;
        r = &mut *rx => return r.unwrap_or(Resolution::NotifyError),
        _ = shutdown.wait_for(|stop| *stop) => Resolution::Shutdown,
        _ = tokio::time::sleep_until(deadline) => Resolution::Timeout,
    };
    claim(app, id, rx, fallback).await
}

/// Records `fallback` unless a decision already won. The winner is what we return.
async fn claim(
    app: &App,
    id: RequestId,
    rx: &mut oneshot::Receiver<Resolution>,
    fallback: Resolution,
) -> Resolution {
    if app.ctx.state.lock().await.resolve(id, fallback) {
        fallback
    } else {
        rx.try_recv().unwrap_or(fallback)
    }
}

/// `Notifier::show` running on its own task, so the handler can stop waiting
/// for it. Dropped before it was joined, it closes the notification once shown.
/// A show already started still lands after a timeout or a stop, and is closed
/// then (C67, C68); what must never start is a show after shutdown (B1).
struct ShowTask {
    notifier: Arc<dyn Notifier>,
    task: Option<JoinHandle<Result<u32, NotifyError>>>,
}

impl ShowTask {
    fn spawn(app: &App, spec: NotificationSpec) -> ShowTask {
        let notifier = app.ctx.notifier.clone();
        let n = notifier.clone();
        ShowTask {
            notifier,
            task: Some(tokio::spawn(async move { n.show(spec).await })),
        }
    }

    /// The notification id; cancel-safe, and only awaited once to completion.
    async fn join(&mut self) -> Result<u32, NotifyError> {
        let task = self.task.as_mut().expect("show joined twice");
        let r = task
            .await
            .unwrap_or_else(|e| Err(NotifyError(e.to_string())));
        self.task = None;
        r
    }
}

impl Drop for ShowTask {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            let notifier = self.notifier.clone();
            tokio::spawn(async move {
                if let Ok(Ok(notif)) = task.await {
                    notifier.close(notif).await;
                }
            });
        }
    }
}

/// Drops the request, closes its notification and logs the outcome.
async fn finish(
    app: App,
    id: RequestId,
    notif: Option<u32>,
    notif_gen: u64,
    body: Arc<PermissionBody>,
    resolution: Resolution,
    latency: Duration,
) {
    let (gen_now, origin) = {
        let mut st = app.ctx.state.lock().await;
        let origin = st.origin(id).unwrap_or(Origin::Notification);
        // The plugin's connection dropped: the request is still open in
        // opencode, so the session waits for the user (opencode AC 18). The
        // Claude hook drops when the user already answered in the terminal.
        if resolution == Resolution::Disconnect && body.agent() == Some(Agent::Opencode) {
            st.resolve(id, resolution);
        }
        st.remove_pending(id);
        (st.notif_generation(), origin)
    };
    // After an owner change, this id belongs to a previous server. Closing it
    // would hit whatever the new server numbered the same way (often 1 again).
    if let Some(n) = notif {
        if gen_now == notif_gen {
            app.ctx.notifier.close(n).await;
        }
    }
    let (decision, source) = log_fields(resolution, origin);
    app.ctx.eventlog.append(&LogEntry::from_permission(
        &body,
        decision,
        Some(source),
        Some(latency.as_millis() as u64),
    ));
}

/// Cleans up when the handler future is dropped before a decision: the hook
/// disconnected (Claude Code ended it, e.g. the user answered in the terminal).
struct PendingGuard {
    app: App,
    id: RequestId,
    notif: Option<u32>,
    notif_gen: u64,
    body: Arc<PermissionBody>,
    started: Instant,
    armed: bool,
}

impl Drop for PendingGuard {
    fn drop(&mut self) {
        if self.armed {
            tokio::spawn(finish(
                self.app.clone(),
                self.id,
                self.notif,
                self.notif_gen,
                self.body.clone(),
                Resolution::Disconnect,
                self.started.elapsed(),
            ));
        }
    }
}

fn response(body: &PermissionBody, resolution: Resolution) -> DecisionResponse {
    match resolution {
        Resolution::Approve => DecisionResponse {
            decision: Some(Decision::Allow),
            ..Default::default()
        },
        Resolution::Deny => DecisionResponse {
            decision: Some(Decision::Deny),
            reason: Some(DENY_MESSAGE.to_string()),
            ..Default::default()
        },
        Resolution::Always => DecisionResponse {
            decision: Some(Decision::Allow),
            remember: remember_rule(&body.permission_suggestions),
            ..Default::default()
        },
        _ => DecisionResponse::default(),
    }
}

/// `Tool(ruleContent)` of the first allow rule Claude Code suggested.
fn remember_rule(suggestions: &[Value]) -> Option<String> {
    first_allow_rule(suggestions).map(|(_, text)| text)
}

fn log_fields(resolution: Resolution, origin: Origin) -> (Option<&'static str>, &'static str) {
    let (decision, source) = match resolution {
        Resolution::Approve | Resolution::Always => (Some("allow"), "notification"),
        Resolution::Deny => (Some("deny"), "notification"),
        Resolution::Timeout => (None, "timeout"),
        // Answered in the agent's terminal: closed without our decision.
        Resolution::Closed | Resolution::Replied | Resolution::Cancelled => (None, "closed"),
        Resolution::Disconnect => (None, "disconnect"),
        // The spec's sources have no `shutdown`; a stop without a decision counts as `error`.
        Resolution::NotifyError | Resolution::Shutdown => (None, "error"),
    };
    let source = match (origin, decision) {
        (Origin::Widget, Some(_)) => "widget",
        _ => source,
    };
    (decision, source)
}

/// Routes a notifier event to the pending request whose notification it is;
/// `false` when the notification belongs to no pending request.
pub(crate) async fn on_event(app: &App, event: &NotifierEvent) -> bool {
    let (notif, resolution) = match event {
        NotifierEvent::Action { id, key } => {
            let r = match key.as_str() {
                "approve" => Resolution::Approve,
                "deny" => Resolution::Deny,
                "always" => Resolution::Always,
                _ => return false,
            };
            (*id, r)
        }
        // Our own `close` also emits `Closed`; only the user's (or expiry) resolves.
        NotifierEvent::Closed { id, reason } if *reason != CLOSED_BY_CALL => {
            (*id, Resolution::Closed)
        }
        NotifierEvent::Closed { .. } | NotifierEvent::OwnerChanged => return false,
    };
    let mut st = app.ctx.state.lock().await;
    match st.request_by_notif(notif) {
        Some(req) => {
            // An action the notification did not offer is ignored and the
            // request stays open, as on the decision route.
            if st.allows_notification_action(req, resolution) {
                st.resolve(req, resolution);
            }
            true
        }
        None => {
            // Possibly ours, shown but not linked yet; status notifications fall through.
            st.note_early(notif, resolution, Instant::now());
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The sender comes along: dropped, it would read as a shutdown.
    fn app() -> (App, watch::Sender<bool>) {
        let root = std::env::temp_dir().join(format!("sentinel-drop-{}", std::process::id()));
        let paths = crate::config::Paths::from_vars(Some(root.to_str().unwrap()), None, None);
        let ctx = crate::daemon::server::Ctx::new(
            crate::config::Config::default(),
            "token".into(),
            Arc::new(crate::notifier::FakeNotifier::new()),
            crate::eventlog::EventLog::new(&paths),
        );
        let (stop, shutdown) = watch::channel(false);
        (App { ctx, shutdown }, stop)
    }

    async fn wait_state(app: &App, wanted: &str, open: usize) {
        let started = Instant::now();
        loop {
            let snapshot = app.ctx.state.lock().await.snapshot();
            let session = &snapshot.sessions[0];
            if session.state == wanted && session.pending.len() == open {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "wanted {wanted} with {open}: {session:?}"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn a_lost_plugin_connection_leaves_the_session_waiting_until_asked_again() {
        let (app, _stop) = app();
        app.ctx.state.lock().await.touch_session_with_agent(
            Agent::Opencode,
            "s",
            "/p/a",
            "UserPromptSubmit",
            None,
            None,
            Instant::now(),
            None,
        );
        let body: PermissionBody = serde_json::from_value(serde_json::json!({
            "session_id": "s", "cwd": "/p/a", "hook_event": "PermissionRequest",
            "tool": "shell", "input": { "resources": ["ls"] }, "agent": "opencode",
        }))
        .unwrap();
        let ask = || tokio::spawn(decide(app.clone(), body.clone(), Some("per_1".into())));

        let request = ask();
        wait_state(&app, "pede_permissao", 1).await;
        // What the server does when the connection closes: drop the handler.
        request.abort();
        wait_state(&app, "esperando", 0).await;

        let again = ask();
        wait_state(&app, "pede_permissao", 1).await;
        again.abort();
        wait_state(&app, "esperando", 0).await;
    }

    #[test]
    fn remember_rule_uses_first_allow_add_rules_suggestion() {
        let s = vec![
            json!({ "type": "setMode", "mode": "acceptEdits" }),
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
                "behavior": "allow",
                "destination": "localSettings"
            }),
        ];
        assert_eq!(remember_rule(&s).as_deref(), Some("Bash(npm run test:*)"));
        let bare = vec![json!({
            "type": "addRules",
            "rules": [{ "toolName": "WebSearch" }],
            "behavior": "allow"
        })];
        assert_eq!(remember_rule(&bare).as_deref(), Some("WebSearch"));
        assert_eq!(remember_rule(&[]), None);
    }
}
