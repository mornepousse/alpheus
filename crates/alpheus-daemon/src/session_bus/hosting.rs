//! Where a session-bus client lives, decided purely: who opens the connection and who joins it.
//! Lives under `session_bus` so the features that are clients depend downward, never on `startup`.
//!
//! See: docs/ARCHITECTURE.md ("One session bus owner").

/// Where a session-bus client (the tray, the portal's follower, the media module, the
/// notifications server, the failed-units count) lives, decided purely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Host {
    /// Not wanted (for the portal: not `auto`, or already tried).
    Nothing,
    /// The connection is open: joined.
    OnBus,
    /// Wanted and no connection was tried: this client opens it.
    OwnBus,
    /// The connection was tried and failed, or closed: no second attempt.
    NoBus,
}

pub(crate) fn host(wanted: bool, running: bool, tried: bool) -> Host {
    if !wanted {
        Host::Nothing
    } else if running {
        Host::OnBus
    } else if tried {
        Host::NoBus
    } else {
        Host::OwnBus
    }
}

/// Who opens the connection: its failure lines are that client's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BusUser {
    Tray,
    Appearance,
    Media,
    Notifications,
    Failed,
}
