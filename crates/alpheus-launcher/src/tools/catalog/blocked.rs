//! Why a built-in row shows dim instead of running, and the words the row says.
//!
//! See docs/features/tools-menu.md, "Rows that cannot run". It holds what the open found. Pure, and never logged: a reason may name
//! a program.

use std::borrow::Cow;
use std::path::Path;

/// Why a row is dim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// The `[captures]` key named is empty.
    Off(&'static str),
    /// The program named (its file name) is not on the `$PATH`.
    Missing(String),
    /// `[wallpaper]` names no folder.
    Folder,
    /// `[clipboard] enabled` is false.
    ClipboardOff,
    /// The compositor offers no clipboard protocol.
    NoProtocol,
}

impl Blocked {
    /// A missing `program`, by its file name.
    pub fn missing(program: &str) -> Blocked {
        let name = Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or(program);
        Blocked::Missing(name.to_string())
    }

    /// What the row says in place of its description.
    pub fn reason(&self) -> Cow<'static, str> {
        match self {
            Blocked::Off(key) => Cow::Owned(format!("off · [captures] {key}")),
            Blocked::Missing(program) => Cow::Owned(format!("needs {program}")),
            Blocked::Folder => Cow::Borrowed("set a folder · Settings"),
            Blocked::ClipboardOff => Cow::Borrowed("off · Settings"),
            Blocked::NoProtocol => Cow::Borrowed("no clipboard protocol"),
        }
    }

    /// The id of the built-in row Enter runs instead (the control center tab that turns it on), or
    /// None: Enter says the reason.
    pub fn tab(&self) -> Option<&'static str> {
        match self {
            Blocked::Folder | Blocked::ClipboardOff => Some("tab.settings"),
            Blocked::Off(_) | Blocked::Missing(_) | Blocked::NoProtocol => None,
        }
    }
}
