//! Floating widget. GTK stays in the binary; this library is the testable layer.

pub mod api;
pub mod capture;
pub mod env;
pub mod model;
pub mod persist;
pub mod sse;
pub mod ui;
pub mod view;

#[cfg(test)]
mod style_tests;
