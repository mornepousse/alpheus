//! `ShieldConfig`, the `[shield]` section, and its check.

use crate::commands::captures_config::format_char;
use serde::Deserialize;
use std::path::Path;

/// The longest `[shield] on_text` or `off_text`, in bytes.
pub const SHIELD_TEXT_MAX: usize = 256;

/// `[shield]`: empty by default, no Shield anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShieldConfig {
    /// Absolute path; the mode is on while this file exists.
    pub flag: String,
    pub on: Vec<String>,
    pub off: Vec<String>,
    /// `{id}` as one whole element; empty: the blocked devices cannot be allowed from alpheus.
    pub allow: Vec<String>,
    /// None: USBGuard's own command; `[]`: no device list.
    pub blocked: Option<Vec<String>>,
    pub on_text: Option<String>,
    pub off_text: Option<String>,
}

impl ShieldConfig {
    /// `flag`, `on` and `off` all set.
    pub fn configured(&self) -> bool {
        !self.flag.is_empty() && !self.on.is_empty() && !self.off.is_empty()
    }

    /// The command printing the blocked devices; empty: none.
    pub fn blocked_argv(&self) -> &[String] {
        const DEFAULT: &[&str] = &["usbguard", "list-devices", "--blocked"];
        match &self.blocked {
            Some(v) => v,
            None => {
                static OWNED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
                OWNED.get_or_init(|| DEFAULT.iter().map(|s| s.to_string()).collect())
            }
        }
    }

    pub fn on_body(&self) -> &str {
        self.on_text.as_deref().unwrap_or("Protections for public networks are on.")
    }

    pub fn off_body(&self) -> &str {
        self.off_text.as_deref().unwrap_or("Back to the usual settings.")
    }
}

/// `[shield]` checked: the hard errors of the file.
pub(crate) fn check_shield(sh: &ShieldConfig) -> Result<(), String> {
    if !sh.flag.is_empty() {
        let p = Path::new(&sh.flag);
        if !p.is_absolute() || p.file_name().is_none() || sh.flag.ends_with('/') || sh.flag.contains('\0') {
            return Err("shield.flag: must be an absolute path to a file".into());
        }
    }
    for (key, command) in [
        ("shield.on", sh.on.as_slice()),
        ("shield.off", sh.off.as_slice()),
        ("shield.allow", sh.allow.as_slice()),
        ("shield.blocked", sh.blocked.as_deref().unwrap_or(&[])),
    ] {
        if command.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}: the program is blank"));
        }
        if command.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}: an argument holds a NUL"));
        }
    }
    if !sh.allow.is_empty() {
        let whole = sh.allow.iter().filter(|a| a.as_str() == "{id}").count();
        let any = sh.allow.iter().filter(|a| a.contains("{id}")).count();
        if whole != 1 || any != 1 {
            return Err("shield.allow: {id} must be a whole element, once".into());
        }
    }
    for (key, t) in [("shield.on_text", &sh.on_text), ("shield.off_text", &sh.off_text)] {
        if t.as_ref().is_some_and(|t| t.len() > SHIELD_TEXT_MAX || t.chars().any(|c| c.is_control() || format_char(c))) {
            return Err(format!("{key}: at most {SHIELD_TEXT_MAX} bytes, no control or format character"));
        }
    }
    Ok(())
}
