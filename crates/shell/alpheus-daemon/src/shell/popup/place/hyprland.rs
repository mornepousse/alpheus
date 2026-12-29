//! What the bar does differently on Hyprland while one of its popups grabs the keyboard.

/// Whether the compositor is Hyprland, from the interfaces it advertises: it alone has
/// `hyprland_*` protocols.
pub fn is_hyprland<'a>(mut interfaces: impl Iterator<Item = &'a str>) -> bool {
    interfaces.any(|i| i.starts_with("hyprland_"))
}

/// Whether the bar's layer surface must go `Exclusive` while one of its popups grabs.
///
/// sway gives a grabbing popup of a layer surface no keyboard unless that layer
/// surface is `Exclusive`. Hyprland is the other way round: it hands the grab the keyboard by
/// itself, and before 0.56.2 (hyprwm/Hyprland#15729) an `Exclusive` layer surface swallows the
/// hit test of its own popups, so every click inside the menu is taken for a click outside and
/// ends the grab (`xdg_popup.done`) (seen on Hyprland 0.55.4, 2026-10-06).
pub fn bar_exclusive_during_grab(on_hyprland: bool) -> bool {
    !on_hyprland
}
