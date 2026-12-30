//! Configuration errors said on screen, once (docs/features/bar.md, "When a file is wrong").
//! An invalid `bar.toml` (or its `[voice]` section left from a removed feature, the file kept) is said in
//! one bubble when the daemon's own server first holds the name, a configured font that is not
//! installed in another at the same moment, and a bar
//! click whose command could not start in one bubble per module and button, and a control center
//! whose terminal is not found in one bubble until one starts.
//!
//! Never:
//! - put a command, a program or an argument in a bubble: the click's reason is the error's kind word
//!   (the one exception: the missing terminal is named, by its file name alone);
//! - repeat a click's bubble while the same click keeps failing: a start forgets it;
//! - keep anything beyond the warning and the clicks already said: no timer, no watch.

pub mod config_errors_app;
mod out;

// What the daemon names from outside the feature's own glue (the root's routes, the start).
pub use config_errors_app::ConfigErrorsApp;
pub use out::Out;

#[cfg(test)]
mod tests;
