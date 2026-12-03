//! Floating widget. GTK stays in the binary; this library is the testable layer.

pub mod api;
pub mod model;
pub mod persist;
pub mod sse;
pub mod ui;

#[cfg(test)]
mod style_tests;
