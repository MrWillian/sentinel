//! Floating widget. GTK stays in the binary; this library is the testable layer.

pub mod agents;
pub mod api;
pub mod capture;
pub mod env;
pub mod expiry;
pub mod geometry;
#[cfg(test)]
mod gtk_test;
pub mod guard;
pub mod log;
pub mod model;
pub mod palette;
pub mod persist;
pub mod pulse;
pub mod sse;
pub mod tail;
pub mod tail_text;
pub mod ui;
pub mod view;
pub mod x11;

#[cfg(test)]
mod style_tests;
