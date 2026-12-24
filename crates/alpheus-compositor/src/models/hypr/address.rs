//! The address of a Hyprland window, written one way.

/// Normalized address: no "0x", lowercase (the stream writes
/// `583d9c60da90`, the JSON `0x583d9c60da90`).
pub fn address(s: &str) -> String {
    s.trim().trim_start_matches("0x").to_ascii_lowercase()
}
