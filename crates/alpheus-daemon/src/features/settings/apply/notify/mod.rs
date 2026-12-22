//! The notify page's changes, carried to what is running: the center takes the timeouts, the count,
//! the history and the rules (`Center::reconfigure`); the width, the do-not-disturb option and the
//! OSD's keys are read from the configuration in effect at each stack, capture and pill, so the
//! configuration the change already replaced is all they need.
//!
//! Never: log a value (a rule names an app).

use crate::features::notify::Centered;
use crate::features::settings::Applied;
use crate::wayland::App;
use alpheus_common::settings::keys::Key;
use std::time::Instant;

/// How a change reaches what runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The notification center holds a copy to refresh.
    Center,
    /// Read from the configuration at each use.
    Config,
}

fn way_in(key: &Key) -> Way {
    match key.path {
        "notifications.timeout"
        | "notifications.timeout_min"
        | "notifications.timeout_max"
        | "notifications.max_visible"
        | "notifications.history"
        | "notifications.rules" => Way::Center,
        _ => Way::Config,
    }
}

pub(super) fn apply(app: &mut App, key: &'static Key) -> Applied {
    if way_in(key) == Way::Center {
        let cfg = app.bar.config.notifications.clone();
        app.notify_act(|n| n.center_mut().reconfigure(&cfg, Instant::now()));
    }
    Applied::Now
}

#[cfg(test)]
mod tests;
