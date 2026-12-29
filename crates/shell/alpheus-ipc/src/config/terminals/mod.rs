//! The launcher's two terminal commands, read alone from launcher.toml without linking the daemon.
//!
//! The managed window and the tools open in the same terminal the launcher would. The daemon's
//! defaults and validation are these.
//!
//! Never: read another key of launcher.toml, stop on a bad file (default + a fixed warning).

pub mod window;

use alpheus_common::exec::argv::Argv;
use serde::Deserialize;
use std::path::Path;

/// How the launcher starts a terminal: `terminal` for `Terminal=true` apps (plain), `terminal_hold`
/// for a command or typed text (stays open).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminals {
    pub terminal: Argv,
    pub terminal_hold: Argv,
}

impl Default for Terminals {
    fn default() -> Self {
        Terminals { terminal: Argv::fixed(&["foot", "-e"]), terminal_hold: Argv::fixed(&["foot", "--hold", "-e"]) }
    }
}

/// The terminals a launcher.toml asks for: only `terminal` and `terminal_hold` are read. A missing
/// file is the default without a warning; an unreadable or invalid one (no `Argv`, wrong type, bad
/// TOML) is the default and a fixed warning.
pub fn launcher_terminals(path: &Path) -> (Terminals, Option<String>) {
    #[derive(Deserialize)]
    #[serde(default)]
    struct Keys {
        terminal: Argv,
        terminal_hold: Argv,
    }
    impl Default for Keys {
        fn default() -> Self {
            let d = Terminals::default();
            Keys { terminal: d.terminal, terminal_hold: d.terminal_hold }
        }
    }
    match alpheus_common::files::read::read_bounded(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Terminals::default(), None),
        Err(_) => (Terminals::default(), Some("launcher.toml: unreadable, defaults used".into())),
        Ok(s) => match toml::from_str::<Keys>(&s) {
            Ok(k) => (Terminals { terminal: k.terminal, terminal_hold: k.terminal_hold }, None),
            Err(_) => (Terminals::default(), Some("launcher.toml: invalid terminal, defaults used".into())),
        },
    }
}
