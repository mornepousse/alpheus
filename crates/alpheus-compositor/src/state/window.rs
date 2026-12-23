//! `Window`, the class and the title of the window that has focus.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// Class (Hyprland) or app_id (niri, Mango, Sway).
    pub class: String,
    pub title: String,
}
