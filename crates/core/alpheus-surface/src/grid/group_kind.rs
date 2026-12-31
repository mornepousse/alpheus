//! `GroupKind`, what a block of the bar holds.

/// A block of the bar: the modules one style draws as one shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Workspaces,
    Title,
    /// Sound, network, Bluetooth, battery: those present.
    Status,
    /// CPU, RAM, temperature.
    Resources,
    Tray,
    Clock,
    Launcher,
    /// The media module: a block of its own.
    Media,
    /// The privacy indicators: a block of its own.
    Privacy,
    /// The Shield glyph: a block of its own.
    Shield,
    /// The failed-units count: a block of its own.
    Failed,
    /// The power button: a block of its own.
    Power,
    /// The focus timer's chip: a block of its own.
    Timer,
    /// Push-driven custom slots: a block of their own.
    Custom,
}
