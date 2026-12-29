//! The light/dark mode in effect, as the daemon publishes it for the TUI in a file.
//!
//! 2026-10-07: the TUI never uses D-Bus. The file is `$XDG_RUNTIME_DIR/alpheus/mode`, holding `dark` or `light` and a newline. The
//! daemon writes it (`alpheus_daemon::appearance::portal::write_mode`); the TUI reads it in mode "auto".
//!
//! Never:
//! - make the control center a D-Bus client: the daemon reads the portal and writes this file,
//!   which the control center reads in mode `auto`;
//! - keep a stale mode: the file is written on every change, and its absence means "no daemon".
//!
//! See: docs/features/themes.md (the mode), docs/features/control-center.md.

use super::mode::Mode;
use super::settings::read_capped;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The directory under $XDG_RUNTIME_DIR, and the file in it.
pub const MODE_DIR: &str = "alpheus";
pub const MODE_FILE: &str = "mode";

/// $XDG_RUNTIME_DIR, absolute only. Unset, empty or relative: None, so nothing is written or read
/// (never `paths::runtime_dir`'s `/run/user/<uid>` guess).
pub fn runtime_from(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    crate::paths::xdg_abs(var, "XDG_RUNTIME_DIR")
}

/// `runtime/alpheus/mode`.
pub fn mode_path(runtime: &Path) -> PathBuf {
    runtime.join(MODE_DIR).join(MODE_FILE)
}

/// The file's whole text for `mode`.
pub fn mode_text(mode: Mode) -> &'static str {
    match mode {
        Mode::Dark => "dark\n",
        Mode::Light => "light\n",
    }
}

/// `light` (surrounding whitespace ignored) is Light; anything else is Dark.
pub fn parse_mode(text: &str) -> Mode {
    if text.trim() == "light" { Mode::Light } else { Mode::Dark }
}

/// The published mode under `runtime` (None: XDG_RUNTIME_DIR unset). No file, unreadable: Dark.
pub fn read_mode(runtime: Option<&Path>) -> Mode {
    runtime.and_then(|r| read_capped(&mode_path(r)).ok()).map_or(Mode::Dark, |t| parse_mode(&t))
}
