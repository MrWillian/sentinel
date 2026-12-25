//! The `sentinel daemon` process (design: daemon).

pub mod agents;
pub mod decision;
pub mod events;
pub mod integrations;
pub mod opencode_client;
pub mod permission;
pub mod seen;
pub mod server;
pub mod session_actions;
pub mod state;
pub mod stream;
pub mod workspace;

use crate::config::{Config, Paths};
use crate::eventlog::EventLog;
use crate::notifier::dbus::DbusNotifier;
use crate::notifier::Notifier;
use crate::token;
use std::sync::Arc;
use tokio::signal::unix::{signal, SignalKind};

/// Runs the daemon in the foreground until SIGINT/SIGTERM; returns the exit code.
pub fn run() -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("sentinel daemon: {e}");
            return 1;
        }
    };
    rt.block_on(run_async(Paths::from_env()))
}

async fn run_async(paths: Paths) -> i32 {
    let cfg = Config::load(&paths);
    let token = match token::ensure(&paths) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("sentinel daemon: token: {e}");
            return 1;
        }
    };
    let listener = match server::bind(&cfg).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("sentinel daemon: {e}");
            return 1;
        }
    };
    let notifier: Arc<dyn Notifier> = match DbusNotifier::connect().await {
        Ok(n) => Arc::new(n),
        Err(e) => {
            eprintln!("sentinel daemon: D-Bus indisponível ({e}); pedidos voltam ao terminal");
            Arc::new(DbusNotifier::unavailable())
        }
    };
    let ctx = server::Ctx::new(cfg, token, notifier, EventLog::new(&paths));
    match server::serve(listener, ctx, stop_signal()).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("sentinel daemon: {e}");
            1
        }
    }
}

/// Completes on SIGINT or SIGTERM.
async fn stop_signal() {
    match signal(SignalKind::terminate()) {
        Ok(mut term) => {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        }
        Err(_) => {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}
