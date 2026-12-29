//! The Orca workspace name of a session: asked once per session and worktree,
//! outside the hook's request (AD-068).

use crate::daemon::state::State;
use crate::focus::{worktree_display_name_cancellable, Cancel, FocusEnv};
use crate::render;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Longest name kept, in visible characters.
const NAME_MAX: usize = 120;

/// Starts the lookup when the session has a worktree not asked about yet. It
/// returns without waiting for the Orca CLI.
pub async fn ensure(state: &Arc<Mutex<State>>, key: &str, cancel: &Cancel) {
    let Some(id) = state.lock().await.claim_workspace_lookup(key) else {
        return;
    };
    let state = state.clone();
    let key = key.to_string();
    let cancel = cancel.clone();
    tokio::spawn(async move {
        let asked = id.clone();
        let name = tokio::task::spawn_blocking(move || {
            let cli = FocusEnv::from_process().orca_cli?;
            worktree_display_name_cancellable(&cli, &asked, &cancel)
        })
        .await
        .ok()
        .flatten()
        .and_then(|name| clean(&name));
        state.lock().await.set_workspace(&key, &id, name);
    });
}

/// Escaped like the session name and cut at [`NAME_MAX`] without splitting an
/// escape; a blank name is no name.
fn clean(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    let mut length = 0;
    let kept = render::visible(name)
        .into_iter()
        .take_while(|unit| {
            length += unit.chars().count();
            length <= NAME_MAX
        })
        .collect();
    Some(kept)
}
