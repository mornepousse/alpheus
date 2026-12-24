//! `Clip`, whether the clipboard history can be shown.

/// The clipboard history, as the open found it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    /// `[clipboard] enabled` is false.
    #[default]
    Off,
    /// On, but the compositor offers no data-control protocol.
    NoProtocol,
    Ready,
}
