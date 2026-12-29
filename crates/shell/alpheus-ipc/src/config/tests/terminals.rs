//! Tests of the launcher's two terminal commands.

use crate::config::terminals::*;
use alpheus_common::temp_path::TempPath;
use std::path::Path;

fn launcher_toml(name: &str, content: &str) -> TempPath {
    let p = TempPath::dir(&format!("terminals-{name}")).below("launcher.toml");
    std::fs::write(&p, content).unwrap();
    p
}

#[test]
fn launcher_terminals_default_to_foot() {
    let d = Terminals::default();
    assert_eq!(d.terminal.as_slice(), ["foot", "-e"]);
    assert_eq!(d.terminal_hold.as_slice(), ["foot", "--hold", "-e"]);
    assert_eq!(launcher_terminals(Path::new("/nonexistent/alpheus/launcher.toml")), (d.clone(), None));
    let (t, w) = launcher_terminals(&launcher_toml("default", "rows = 6\n[prefixes]\ncommands = \"!\"\n"));
    assert_eq!((t, w), (d, None));
}

#[test]
fn launcher_terminals_read_only_their_two_keys() {
    let (t, w) =
        launcher_terminals(&launcher_toml("two", "terminal = [\"kitty\"]\nterminal_hold = [\"kitty\", \"--hold\"]\nfuture_key = 1\n"));
    assert_eq!(
        t,
        Terminals {
            terminal: alpheus_common::exec::argv::Argv::fixed(&["kitty"]),
            terminal_hold: alpheus_common::exec::argv::Argv::fixed(&["kitty", "--hold"])
        }
    );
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
