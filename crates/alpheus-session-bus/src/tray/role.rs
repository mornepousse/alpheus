//! `Role`, whether the bar is the session's watcher or another one's host.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// RequestName sent, no answer yet.
    Starting,
    /// We own WATCHER_NAME: watcher and host.
    Watcher,
    /// Another watcher (its unique name) owns it: host only, following its list and signals.
    HostOnly { watcher: String },
}
