//! The launcher's two terminal commands, read alone from launcher.toml: the control center's
//! surface opens a tool in the same terminal the launcher would. The daemon's defaults and
//! validation are these.
//!
//! Never: read another key of launcher.toml, stop on a bad file (default + a fixed warning).

use serde::Deserialize;
use std::path::Path;

/// How the launcher starts a terminal: `terminal` for `Terminal=true` apps (plain), `terminal_hold`
/// for a command or typed text (stays open). Each is a non-empty argv with a non-blank program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminals {
    pub terminal: Vec<String>,
    pub terminal_hold: Vec<String>,
}

impl Default for Terminals {
    fn default() -> Self {
        Terminals { terminal: vec!["foot".into(), "-e".into()], terminal_hold: vec!["foot".into(), "--hold".into(), "-e".into()] }
    }
}

/// The terminals a launcher.toml asks for: only `terminal` and `terminal_hold` are read. A missing
/// file is the default without a warning; an unreadable or invalid one (empty argv, blank program,
/// wrong type, bad TOML) is the default and a fixed warning.
pub fn launcher_terminals(path: &Path) -> (Terminals, Option<String>) {
    #[derive(Deserialize)]
    #[serde(default)]
    struct Keys {
        terminal: Vec<String>,
        terminal_hold: Vec<String>,
    }
    impl Default for Keys {
        fn default() -> Self {
            let d = Terminals::default();
            Keys { terminal: d.terminal, terminal_hold: d.terminal_hold }
        }
    }
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Terminals::default(), None),
        Err(_) => (Terminals::default(), Some("launcher.toml: unreadable, defaults used".into())),
        Ok(s) => match toml::from_str::<Keys>(&s) {
            Ok(k) if [&k.terminal, &k.terminal_hold].iter().all(|c| c.first().is_some_and(|p| !p.trim().is_empty())) => {
                (Terminals { terminal: k.terminal, terminal_hold: k.terminal_hold }, None)
            }
            _ => (Terminals::default(), Some("launcher.toml: invalid terminal, defaults used".into())),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_path::TempPath;

    fn launcher_toml(name: &str, content: &str) -> TempPath {
        let p = TempPath::dir(&format!("terminals-{name}")).below("launcher.toml");
        std::fs::write(&p, content).unwrap();
        p
    }

    #[test]
    fn launcher_terminals_default_to_foot() {
        let d = Terminals::default();
        assert_eq!(d.terminal, ["foot", "-e"]);
        assert_eq!(d.terminal_hold, ["foot", "--hold", "-e"]);
        assert_eq!(launcher_terminals(Path::new("/nonexistent/alpheus/launcher.toml")), (d.clone(), None));
        let (t, w) = launcher_terminals(&launcher_toml("default", "rows = 6\n[prefixes]\ncommands = \"!\"\n"));
        assert_eq!((t, w), (d, None));
    }

    #[test]
    fn launcher_terminals_read_only_their_two_keys() {
        let (t, w) =
            launcher_terminals(&launcher_toml("two", "terminal = [\"kitty\"]\nterminal_hold = [\"kitty\", \"--hold\"]\nfuture_key = 1\n"));
        assert_eq!(t, Terminals { terminal: vec!["kitty".into()], terminal_hold: vec!["kitty".into(), "--hold".into()] });
        assert_eq!(w, None);
    }

    #[test]
    fn an_empty_terminal_is_refused_like_the_daemon_does() {
        for text in ["terminal = []", "terminal = [\" \", \"-e\"]", "terminal_hold = []", "terminal_hold = [\" \"]", "terminal = 3"] {
            let (t, w) = launcher_terminals(&launcher_toml("empty", text));
            assert_eq!(t, Terminals::default(), "{text}");
            assert_eq!(w.as_deref(), Some("launcher.toml: invalid terminal, defaults used"), "{text}");
        }
    }
}
