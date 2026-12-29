//! Tests of the token: a bad one names no path, whoever is asked.

use crate::center_control::busy::{Busy, is_busy};
use crate::center_control::send::send_line;
use crate::center_control::server::Server;
use crate::center_control::token::*;
use alpheus_common::temp_path::TempPath;

#[test]
fn a_bad_token_names_no_path() {
    for t in ["../x", "", "1", "1-", "-1", "1-2-3", "a-1", "1-2/3", "123456789012345-123456789"] {
        assert!(!token_ok(t), "{t:?}");
    }
    assert!(token_ok("4242-1"));
    let dir = TempPath::dir("cc-token");
    assert!(Server::bind(&dir, "../x").is_err());
    assert!(Busy::hold(&dir, "../x").is_err());
    assert!(!send_line(&dir, "../x", "show sound\n"));
    assert!(!is_busy(&dir, "../x"));
}
