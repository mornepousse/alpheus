//! `Input`, how a popup takes input.

/// How a popup takes input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// A tooltip: neither a grab nor the keyboard.
    Tooltip,
    /// Menus, the calendar, the media popup, the panels opened by a click: an xdg grab with the
    /// press's serial, the keyboard, closed by a click elsewhere.
    Grab,
    /// The quick panel opened by `alpheus-launch --quick`: no press to grab with, so no grab; the
    /// bar's layer surface goes `Exclusive` on every compositor, so the keys reach it.
    Keys,
}
