//! `CompositorState`, what the bar knows about the compositor, whichever it is.

use super::toplevel::Toplevel;
use super::window::Window;
use super::workspace::Workspace;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompositorState {
    pub workspaces: Vec<Workspace>,
    /// Window that has focus, if any.
    pub window: Option<Window>,
    /// Mapped windows; the focused one LAST (the first is the previously
    /// focused one, alt-tab style). Read by the launcher's window list.
    pub toplevels: Vec<Toplevel>,
    /// The compositor says a screen is being cast. Never names the app.
    pub casting: bool,
    /// How long a release of `casting` still counts as casting: Hyprland's `0` comes about
    /// 500 ms after the last frame and a screenshot blips, niri's events are exact (zero).
    pub cast_hold: Duration,
    /// The keyboard layout's name as the compositor gives it ("English (US)"), cleaned and capped;
    /// None unless the keyboard is wanted (`startup::keyboard_wanted`) and the compositor says.
    pub layout: Option<String>,
    /// The compositor's bind mode ("default", "resize"), on the same terms as `layout`.
    pub mode: Option<String>,
}

impl CompositorState {
    /// Workspaces of output `output`, in order. An output the compositor
    /// knows no workspace for (empty name, a screen just plugged in): every
    /// workspace, rather than an empty bar.
    pub fn workspaces_of(&self, output: &str) -> Vec<&Workspace> {
        let a: Vec<&Workspace> = self.workspaces.iter().filter(|w| w.output == output).collect();
        if a.is_empty() { self.workspaces.iter().collect() } else { a }
    }

    /// Output of the focused workspace, if any: where the launcher opens.
    pub fn focused_output(&self) -> Option<&str> {
        self.workspaces.iter().find(|w| w.focused).map(|w| w.output.as_str())
    }
}
