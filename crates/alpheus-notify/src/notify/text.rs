//! What the notify feature does with a notification's text beyond the decoder's clamp
//! (`alpheus-sources`, `clamp.rs`): the glyph of a category and the name of an app.

use alpheus_bar::layout::{grid::text_width, icons};

/// Category glyphs, checked in JetBrainsMono Nerd Font Mono 3.4.0's post table.
pub const EMAIL: char = '\u{f01ee}'; // md-email
pub const CHAT: char = '\u{f0369}'; // md-message_text
pub const NETWORK: char = '\u{f0317}'; // md-lan
pub const DEVICE: char = '\u{f0fb0}'; // md-devices
pub const DOWNLOAD: char = '\u{f01da}'; // md-download

/// (category prefix, glyph), first match wins.
const CATEGORIES: [(&str, char); 5] =
    [("email.", EMAIL), ("im.", CHAT), ("network.", NETWORK), ("device.", DEVICE), ("transfer.complete", DOWNLOAD)];

/// The first alphanumeric character of `s` that takes exactly one cell (never a lone combining
/// mark, never a wide one such as '微': the glyph has one cell), upper-cased.
fn first_letter(s: &str) -> Option<char> {
    for c in s.chars() {
        // `encode_utf8` needs a buffer to write the character into; `text_width` measures it in cells.
        if c.is_alphanumeric() && text_width(c.encode_utf8(&mut [0; 4])) == 1 {
            return c.to_uppercase().next();
        }
    }
    None
}

/// A notification's glyph: the bar's table by identity, then the category's glyph, then
/// the identity's first letter (a reverse-DNS identity's last label first), then GENERIC.
pub fn glyph_for(identity: &str, category: Option<&str>) -> char {
    if let Some(glyph) = icons::find(identity) {
        return glyph;
    }
    if let Some(category) = category {
        for (prefix, glyph) in CATEGORIES {
            if category.starts_with(prefix) {
                return glyph;
            }
        }
    }
    if let Some(letter) = first_letter(app_label(identity)) {
        return letter;
    }
    if let Some(letter) = first_letter(identity) {
        return letter;
    }
    icons::GENERIC
}

/// The name shown for `identity` when the app sent none (the portal's): a reverse-DNS desktop
/// entry's last label ("Fractal" for org.gnome.Fractal), else the identity as it is.
pub fn app_label(identity: &str) -> &str {
    match identity.rsplit('.').next() {
        Some(label) if !label.is_empty() && !identity.contains(char::is_whitespace) => label,
        _ => identity,
    }
}
