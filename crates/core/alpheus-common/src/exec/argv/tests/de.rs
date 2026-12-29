//! Tests of the reading of a command from TOML: what is taken, what is refused and in which words.

use super::super::{Argv, optional};
use serde::Deserialize;

const EMPTY: &str = "a command is empty (expected: a list such as [program, argument])";
const NOT_A_LIST: &str = "a command is a list of strings, such as [program, argument]";

#[derive(Debug, Deserialize)]
struct Required {
    run: Argv,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct Optional {
    #[serde(deserialize_with = "optional")]
    run: Option<Argv>,
}

impl Default for Optional {
    fn default() -> Self {
        Self { run: Some(Argv::fixed(&["true"])) }
    }
}

fn refusal(text: &str) -> String {
    toml::from_str::<Required>(text).unwrap_err().message().to_string()
}

#[test]
fn a_list_of_strings_is_a_command() {
    let read: Required = toml::from_str(r#"run = ["foot", "-e", "a b"]"#).unwrap();
    assert_eq!(read.run, Argv::fixed(&["foot", "-e", "a b"]));
}

#[test]
fn an_empty_list_is_refused_where_a_command_is_required() {
    assert_eq!(refusal("run = []"), EMPTY);
}

#[test]
fn what_is_not_a_list_is_refused_without_its_value() {
    for value in [r#""s3cret --now""#, "4242", "-4242", "18446744073709551615", "true", "2.5", "{ a = \"s3cret\" }"] {
        assert_eq!(refusal(&format!("run = {value}")), NOT_A_LIST, "{value}");
    }
}

#[test]
fn an_element_that_is_not_a_string_is_refused_without_its_value() {
    for value in ["4242", "true", "[\"s3cret\"]"] {
        assert_eq!(refusal(&format!("run = [\"a\", {value}]")), "every argument must be a string", "{value}");
    }
}

#[test]
fn a_blank_program_and_a_nul_are_refused_at_the_read() {
    assert_eq!(refusal(r#"run = [" "]"#), "a command's program is blank");
    assert_eq!(refusal(r#"run = ["a", "s3cret\u0000"]"#), "an argument of a command holds a NUL");
}

#[test]
fn an_optional_command_is_off_when_empty_and_the_default_when_absent() {
    let read = |text: &str| toml::from_str::<Optional>(text).map(|o| o.run).map_err(|e| e.message().to_string());
    assert_eq!(read("run = []"), Ok(None));
    assert_eq!(read(""), Ok(Some(Argv::fixed(&["true"]))));
    assert_eq!(read(r#"run = ["a"]"#), Ok(Some(Argv::fixed(&["a"]))));
    assert_eq!(read(r#"run = [""]"#), Err("a command's program is blank".to_string()));
    assert_eq!(read(r#"run = "a""#), Err(NOT_A_LIST.to_string()));
}
