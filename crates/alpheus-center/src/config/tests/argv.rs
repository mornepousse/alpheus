//! What `config.toml` refuses of a command.

use crate::config::Config;
use alpheus_common::temp_path::TempPath;

const BLANK: &str = "a command's program is blank";
const NUL: &str = "an argument of a command holds a NUL";
const EMPTY: &str = "a command is empty (expected: a list such as [program, argument])";

fn file(name: &str, toml: &str, content: &str) -> TempPath {
    let p = TempPath::dir(&format!("argv-{name}")).below(toml);
    std::fs::write(&p, content).unwrap();
    p
}

#[test]
fn a_bad_tool_command_refuses_config_toml() {
    for key in ["mixer", "network", "bluetooth", "connections"] {
        for (value, why) in [("[]", EMPTY), ("[\" \"]", BLANK), ("[\"a\\u0000\"]", NUL)] {
            let (c, w) = Config::load(&file("tool", "config.toml", &format!("[commands]\n{key} = {value}\n")));
            assert_eq!(c, Config::default(), "{key} {value}");
            assert_eq!(w, Some(format!("invalid config.toml: {why}, line 2")), "{key} {value}");
        }
    }
    let (_, w) = Config::load(&file("copy", "config.toml", "[diagnostics]\ncopy = [\" \"]\n"));
    assert_eq!(w, Some(format!("invalid config.toml: {BLANK}, line 2")));
}

#[test]
fn a_check_that_is_no_command_drops_alone() {
    let one = |name: &str, run: &str| format!("[[diagnostics.checks]]\nname = \"{name}\"\nrun = {run}\n\n");
    let text = [one("blank", "[\" \"]"), one("nul", "[\"x\", \"\\u0000\"]"), one("fine", "[\"x\"]")].concat();
    let (c, w) = Config::load(&file("checks", "config.toml", &format!("[commands]\nmixer = [\"m\"]\n{text}")));
    assert_eq!(c.diagnostics.checks.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["fine"]);
    assert_eq!(w.as_deref(), Some("[diagnostics] a check with a bad name or run, or a fix over 200 characters was ignored"));
}
