//! `ShieldConfig`, the `[shield]` section, and its check.

use crate::commands::captures_config::format_char;
use alpheus_common::exec::argv::{Argv, optional, words};
use serde::Deserialize;
use std::path::Path;

/// The longest `[shield] on_text` or `off_text`, in bytes.
pub const SHIELD_TEXT_MAX: usize = 256;

/// `[shield]`: no Shield anywhere by default.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShieldConfig {
    /// Absolute path; the mode is on while this file exists.
    pub flag: String,
    #[serde(deserialize_with = "optional")]
    pub on: Option<Argv>,
    #[serde(deserialize_with = "optional")]
    pub off: Option<Argv>,
    /// `{id}` as one whole element; `[]`: the blocked devices cannot be allowed from alpheus.
    #[serde(deserialize_with = "optional")]
    pub allow: Option<Argv>,
    /// The command printing the blocked devices, USBGuard's own when the key is absent; `[]`: no
    /// device list.
    #[serde(deserialize_with = "optional")]
    pub blocked: Option<Argv>,
    pub on_text: Option<String>,
    pub off_text: Option<String>,
}

impl Default for ShieldConfig {
    fn default() -> Self {
        ShieldConfig {
            flag: String::new(),
            on: None,
            off: None,
            allow: None,
            blocked: Some(Argv::fixed(&["usbguard", "list-devices", "--blocked"])),
            on_text: None,
            off_text: None,
        }
    }
}

impl ShieldConfig {
    /// `flag`, `on` and `off` all set.
    pub fn configured(&self) -> bool {
        !self.flag.is_empty() && self.on.is_some() && self.off.is_some()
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
    let allow = words(sh.allow.as_ref());
    if !allow.is_empty() {
        let whole = allow.iter().filter(|a| a.as_str() == "{id}").count();
        let any = allow.iter().filter(|a| a.contains("{id}")).count();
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
