//! The launcher's pure half: the matching and its ranker, the model and its modes, the queries, the run of a choice, the recent files' rank and preview, the Tools menu's catalog, navigation, readers and key binds, and the view.
pub mod actions;
pub mod files;
pub mod matching;
pub mod model;
pub mod prefix;
pub mod queries;
pub mod run;
pub mod tools;
pub mod view;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
