//! Edge adapters: each agent's payload becomes the bodies the daemon already
//! reads (design: adapters). No network and no `/proc` here.

pub mod claude;
pub mod cursor;
pub mod grok;
pub mod opencode;

use crate::protocol::EventBody;
use serde_json::Value;

/// What one hook payload means to the daemon.
#[derive(Debug, Clone)]
pub enum Translated {
    Event(Box<EventBody>),
    /// Known, and it changes nothing.
    Ignore,
    /// A shape this version of Sentinel does not read.
    Unrecognized,
}

/// A string field that is there and not empty.
fn filled(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}
