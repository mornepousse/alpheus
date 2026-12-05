//! The polkit card's own words: the title and the key hints, which `alpheus-card` takes as text.

pub const TITLE: &str = "\u{f023} Authentication required";
pub const KEYS: &str = "⏎ Authenticate  Esc Cancel";
pub const KEYS_TAB: &str = "  Tab User";
const KEYS_WITH_TAB: &str = concat!("⏎ Authenticate  Esc Cancel", "  Tab User");

/// The key hints: Tab is offered only with several users.
pub fn keys(users: usize) -> &'static str {
    if users > 1 { KEYS_WITH_TAB } else { KEYS }
}

#[cfg(test)]
mod tests;
