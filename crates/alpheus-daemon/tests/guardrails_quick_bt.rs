//! The quick panel's acting Bluetooth connection (`features/quick/bt_app.rs`): the rules its
//! object keeps, read in the source. Separate from `guardrails.rs`, which sits at its ceiling.
//!
//! See: docs/features/quick-settings.md.

use std::path::Path;

#[path = "support/code.rs"]
mod code;
use code::{function_body, production_code_without_comments};

fn bt_app() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features/quick/bt_app.rs");
    production_code_without_comments(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// The connection goes off the loop in one place; closing it in order sends the rest (the agent's
/// `UnregisterAgent`), letting it go sends nothing, to an owner that may be a new one.
#[test]
fn the_connection_leaves_the_loop_in_one_place_and_a_let_go_sends_nothing() {
    let code = bt_app();
    assert!(function_body(&code, "fn bt_unwatch(").contains(".remove("), "the source goes off the loop");
    let (close, forget) = (function_body(&code, "pub(crate) fn bt_close("), function_body(&code, "pub(crate) fn bt_forget("));
    assert!(close.contains("self.bt_unwatch(") && close.contains(".close()"), "closed in order: {close}");
    assert!(forget.contains("self.bt_unwatch(") && !forget.contains(".close()"), "no UnregisterAgent to a gone owner: {forget}");
}
