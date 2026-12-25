//! The launcher's catalog, rebuilt at each open on a short-lived thread.
//!
//! It lists `.desktop` files and the
//! executables on $PATH, bounded everywhere and never cached, then the sources' lines (`sources.rs`)
//! delivered second. Nothing outlives the delivery.

pub mod apps;
pub mod catalog;
pub mod commands;
pub mod scan_env;
pub mod source_plan;
pub mod spawn;
#[cfg(test)]
mod tests;

// The daemon's other features name these two through the role: a path into the role's files would be one more deep path each.
pub use catalog::Catalog;
pub use scan_env::ScanEnv;
