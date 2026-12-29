//! `TomlView`, the settings file shown as text.

use std::time::Instant;

/// Show as TOML: what the daemon prints for the page, and where the view is scrolled to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TomlView {
    /// None while the daemon answers.
    pub text: Option<String>,
    pub shown_at: Option<Instant>,
    pub scroll: usize,
}
