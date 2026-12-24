//! Edge adapters: each agent's payload becomes the bodies the daemon already
//! reads (design: adapters). No network and no `/proc` here.

pub mod claude;
pub mod cursor;
pub mod opencode;
