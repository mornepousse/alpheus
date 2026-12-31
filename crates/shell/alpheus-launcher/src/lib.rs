//! The launcher's pure half: matching, the model and its modes, the Tools menu, and the view.
//!
//! That is the matching and its ranker, the model and its modes, the queries, the run of a choice,
//! the recent files' rank and preview, the Tools menu's catalog, navigation, readers and key binds,
//! and the view.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod files;
pub mod matching;
pub mod prefix;
pub mod run;
pub mod state;
pub mod tools;
pub mod view;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
