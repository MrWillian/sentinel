//! What goes back to the `sentinel.js` plugin, which answers the opencode server
//! itself (path A, AD-065). The daemon never calls the server nor reads its
//! credential.

use crate::protocol::{Decision, DecisionResponse};
use serde::{Deserialize, Serialize};

/// The values `ctx.permission.reply` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    Once,
    Always,
    Reject,
}

/// Response of a `permission.asked`; `decision: null` means "do not reply".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpencodeReply {
    pub decision: Option<Reply>,
}

impl From<DecisionResponse> for OpencodeReply {
    fn from(response: DecisionResponse) -> OpencodeReply {
        let decision = response.decision.map(|decision| match decision {
            Decision::Deny => Reply::Reject,
            Decision::Allow if response.remember.is_some() => Reply::Always,
            Decision::Allow => Reply::Once,
        });
        OpencodeReply { decision }
    }
}
