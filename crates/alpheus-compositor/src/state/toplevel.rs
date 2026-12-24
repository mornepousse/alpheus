//! `Toplevel`, one mapped window as the launcher lists it.

/// One mapped window, as the launcher lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toplevel {
    /// What the `focus` template's {window} becomes: "address:0x583d9c60da90"
    /// (Hyprland), "id:12" (niri, Mango, Sway) — the selectors `alpheus-wm focus-window` takes.
    pub selector: String,
    /// Hyprland class / niri, Mango and Sway app_id (Sway: the X11 class under Xwayland).
    pub class: String,
    pub title: String,
    /// Workspace name as the bar shows it.
    pub workspace: String,
    pub focused: bool,
    /// The window's process id when the compositor gives one (Sway, Hyprland, niri, Mango do): what
    /// tells the managed terminal's window from another window of the same app id.
    pub pid: Option<u32>,
}
