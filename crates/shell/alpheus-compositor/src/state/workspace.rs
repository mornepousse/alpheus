//! `Workspace`, one workspace as the bar shows it.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Shown in the bar.
    pub name: String,
    /// Passed to `alpheus-wm workspace` to go there.
    pub reference: String,
    /// Name of the output (eDP-1, HDMI-A-1…).
    pub output: String,
    pub windows: u16,
    pub urgent: bool,
    /// Workspace shown on its output.
    pub visible: bool,
    /// Visible on the output that has focus.
    pub focused: bool,
}
