//! The command lines the tests build.

use crate::start::cli::{Cli, parse_cli};

pub(super) fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

pub(super) fn cli(a: &[&str]) -> Cli {
    parse_cli(&args(a)).unwrap()
}
