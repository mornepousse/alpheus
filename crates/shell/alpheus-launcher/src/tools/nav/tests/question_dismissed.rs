//! A key that only cancels a tool's question redraws.

use super::tools_state::tools;
use crate::state::outcome::Outcome;
use alpheus_surface::keys::key::Key;
use std::time::Instant;

const ONE_CONFIRM_TOOL: &str = r#"
[tools]
builtins = false
[[tools.entry]]
name = "Collect"
run = ["x", "gc"]
confirm = true
"#;

#[test]
fn a_key_that_only_cancels_a_tool_s_question_redraws() {
    let mut l = tools(ONE_CONFIRM_TOOL);
    l.set_now(Instant::now());
    assert_eq!(l.key(Key::Enter), Outcome::Asked);
    assert_eq!(l.key(Key::CtrlK), Outcome::Redraw, "the question leaves the screen");
    assert_eq!(l.key(Key::CtrlK), Outcome::Nothing, "and there is nothing left to cancel");
}
