//! Tests of the helper's probe, on names only: no real path is asked.

use crate::polkit_request::probe::*;
use std::path::{Path, PathBuf};

#[test]
fn probe_prefers_the_socket_and_the_first_setuid_candidate() {
    let found = probe_help(&[HELPER_SOCKET, SETUID_CANDIDATES[1], SETUID_CANDIDATES[2]]);
    assert_eq!(found.socket, Some(PathBuf::from(HELPER_SOCKET)));
    assert_eq!(found.setuid, Some(PathBuf::from(SETUID_CANDIDATES[1])));
}

#[test]
fn probe_with_nothing_is_empty() {
    assert_eq!(probe_help(&[]), HelperPaths::default());
}

fn probe_help(present: &[&str]) -> HelperPaths {
    probe_helper(|p| present.iter().any(|s| Path::new(s) == p))
}
