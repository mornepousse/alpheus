//! The launcher's two terminal commands, read alone from launcher.toml, without linking the daemon: the
//! managed window and the tools open in the same terminal the launcher would. The daemon's
//! defaults and validation are these.
//!
//! Never: read another key of launcher.toml, stop on a bad file (default + a fixed warning).

use crate::theme::Rgb;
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

/// The app id of the managed control-center window: a fixed word (`docs/decisions.md`).
pub const APP_ID: &str = "alpheus";

/// The colours a terminal that takes them is started with, so the window wears the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermColors {
    pub background: Rgb,
    pub foreground: Rgb,
    pub selection: Rgb,
}

/// A known emulator: its program's file name, how it is given an app id, whether it takes colours.
struct Emulator {
    name: &'static str,
    app_id: &'static [&'static str],
    colors: bool,
}

/// `footclient` is not here on purpose: it shares one server process, so a window of its own
/// would not carry the id (the docs ask for `foot`).
const EMULATORS: [Emulator; 3] = [
    Emulator { name: "foot", app_id: &["--app-id=alpheus"], colors: true },
    Emulator { name: "kitty", app_id: &["--class", "alpheus"], colors: false },
    Emulator { name: "alacritty", app_id: &["--class", "alpheus"], colors: false },
];

/// The argv that opens the managed window: `terminal[0]`, then the known emulator's app-id and
/// colour options, then `terminal[1..]` (the user's own flags and the run-this flag), then
/// `command`. An unknown terminal is left as is: it may lose the app id or the theme, never the
/// function. foot gets `colors-dark.*`: its `[colors]` section is deprecated (a warning line at
/// the top of each window) and later removed, so a foot older than `[colors-dark]` is not served.
pub fn window_argv(terminal: &[String], colors: Option<&TermColors>, command: &[String]) -> Vec<String> {
    let Some((program, rest)) = terminal.split_first() else { return command.to_vec() };
    let file = Path::new(program).file_name().and_then(|f| f.to_str()).unwrap_or(program);
    let mut argv = vec![program.clone()];
    if let Some(known) = EMULATORS.iter().find(|e| e.name == file) {
        argv.extend(known.app_id.iter().map(|a| a.to_string()));
        if let (true, Some(c)) = (known.colors, colors) {
            let hex = |Rgb(r, g, b): Rgb| format!("{r:02x}{g:02x}{b:02x}");
            for (key, v) in [("background", c.background), ("foreground", c.foreground), ("selection-background", c.selection)] {
                argv.push("-o".into());
                argv.push(format!("colors-dark.{key}={}", hex(v)));
            }
        }
    }
    argv.extend(rest.iter().cloned());
    argv.extend(command.iter().cloned());
    argv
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

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    fn colors() -> TermColors {
        TermColors { background: Rgb(0x1e, 0x1e, 0x2e), foreground: Rgb(0xcd, 0xd6, 0xf4), selection: Rgb(0x45, 0x47, 0x5a) }
    }

    #[test]
    fn foot_gets_app_id_and_colors() {
        assert_eq!(
            window_argv(&v(&["foot", "-e"]), Some(&colors()), &v(&["alpheus", "--managed", "7-1"])),
            v(&[
                "foot",
                "--app-id=alpheus",
                "-o",
                "colors-dark.background=1e1e2e",
                "-o",
                "colors-dark.foreground=cdd6f4",
                "-o",
                "colors-dark.selection-background=45475a",
                "-e",
                "alpheus",
                "--managed",
                "7-1"
            ])
        );
        assert_eq!(window_argv(&v(&["foot", "-e"]), None, &v(&["x"])), v(&["foot", "--app-id=alpheus", "-e", "x"]), "no colours asked");
    }

    #[test]
    fn kitty_and_alacritty_get_their_class() {
        for t in ["kitty", "alacritty"] {
            assert_eq!(window_argv(&v(&[t, "-e"]), Some(&colors()), &v(&["x"])), v(&[t, "--class", "alpheus", "-e", "x"]), "{t}");
        }
    }

    #[test]
    fn the_program_is_known_by_its_file_name() {
        assert_eq!(window_argv(&v(&["/usr/bin/foot", "-e"]), None, &v(&["x"])), v(&["/usr/bin/foot", "--app-id=alpheus", "-e", "x"]));
    }

    #[test]
    fn an_unknown_terminal_is_left_as_is() {
        let c = colors();
        assert_eq!(
            window_argv(&v(&["wezterm", "start", "--"]), Some(&c), &v(&["alpheus", "--managed", "7-1"])),
            v(&["wezterm", "start", "--", "alpheus", "--managed", "7-1"])
        );
        assert_eq!(
            window_argv(&v(&["footclient", "-e"]), Some(&c), &v(&["x"])),
            v(&["footclient", "-e", "x"]),
            "footclient shares a process"
        );
    }
}
