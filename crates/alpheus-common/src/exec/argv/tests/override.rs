//! Tests of `Override`: a command left to the default, turned off, or replaced.

use super::super::{Argv, Override};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Section {
    mixer: Override,
}

fn read(text: &str) -> Result<Override, String> {
    toml::from_str::<Section>(text).map(|s| s.mixer).map_err(|e| e.message().to_string())
}

#[test]
fn an_absent_key_is_the_default() {
    assert_eq!(read(""), Ok(Override::Default));
}

#[test]
fn an_empty_list_turns_it_off() {
    assert_eq!(read("mixer = []"), Ok(Override::Off));
}

#[test]
fn a_list_replaces_it() {
    assert_eq!(read(r#"mixer = ["a", "b"]"#), Ok(Override::Run(Argv::fixed(&["a", "b"]))));
}

#[test]
fn a_wrong_command_is_refused() {
    assert_eq!(read(r#"mixer = [" "]"#), Err("a command's program is blank".to_string()));
    assert_eq!(read(r#"mixer = "a""#), Err(r#"a command is a list of strings: ["program", "argument", …]"#.to_string()));
}
