//! Why a built-in row shows dim instead of running (docs/features/tools-menu.md, "Rows that cannot
//! run"): what the open found, and the words the row says. Pure, and never logged: a reason may name
//! a program.

use std::borrow::Cow;
use std::path::Path;

/// A `[captures]` key's program, as the open found it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Program<'a> {
    /// The key is empty: the tool is off.
    #[default]
    Unset,
    Ready,
    /// Its first word, not found on the `$PATH`.
    Missing(&'a str),
}

/// The clipboard history, as the open found it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    /// `[clipboard] enabled` is false.
    #[default]
    Off,
    /// On, but the compositor offers no data-control protocol.
    NoProtocol,
    Ready,
}

/// Why a row is dim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// The `[captures]` key named is empty.
    Off(&'static str),
    /// The program named (its file name) is not on the `$PATH`.
    Missing(String),
    /// `[voice] tts` or `stt` is unset.
    Voice,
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
            Blocked::Voice => Cow::Borrowed("set up in Voice"),
            Blocked::Folder => Cow::Borrowed("set a folder · Settings"),
            Blocked::ClipboardOff => Cow::Borrowed("off · Settings"),
            Blocked::NoProtocol => Cow::Borrowed("no clipboard protocol"),
        }
    }

    /// The id of the built-in row Enter runs instead (the control center tab that turns it on), or
    /// None: Enter says the reason.
    pub fn tab(&self) -> Option<&'static str> {
        match self {
            Blocked::Voice => Some("tab.voice"),
            Blocked::Folder | Blocked::ClipboardOff => Some("tab.settings"),
            Blocked::Off(_) | Blocked::Missing(_) | Blocked::NoProtocol => None,
        }
    }
}
