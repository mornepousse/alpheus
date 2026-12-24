//! Displays: shared types (mode, scale, an output's setting) and
//! application plans. No call happens here: the daemon reads the outputs
//! and applies the changes; geometry and profiles compute them.
//!
//! Never:
//! - call anything: the daemon reads the screens and applies a configuration, and these only
//!   compute (`the_daemon_only_reads_from_the_compositor` holds the one place that writes);
//! - identify a screen by its connector: it is matched by its identity, which survives a replug
//!   (docs/decisions.md, "A DisplayLink screen is told from the DRM directory, once per screen
//!   name").
//!
//! See: docs/features/displays.md, docs/features/control-center.md (the Displays tab).

pub mod active;
pub mod geometry;
pub mod mode;
pub mod output;
pub mod plan;
pub mod profiles;
pub mod scale;
pub mod step;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod wire;

#[cfg(test)]
mod tests;
