//! The displays' guardrails that read the daemon's sources, apart from `guardrails.rs`, which sits
//! at its ceiling.

use std::path::Path;

/// The controller's deadline callback marks the timer fired before anything else: calloop has
/// already dropped its source, and a timer not told so would never arm again. No fake output
/// manager can fire it in a unit test, so this reads the source.
#[test]
fn the_displays_tick_marks_the_timer_fired_first() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features/displays/app/mod.rs")).unwrap();
    let at = text.find("pub(crate) fn tick(").expect("the tick is a method of the output manager's leaf");
    let body = &text[at..];
    let body = &body[..body.find("\n    }\n").expect("the callback's end")];
    let fired = body.find("self.wake.fired()").expect("the callback marks the timer fired");
    let work = body.find("self.controller.tick(").expect("the callback ticks the controller");
    assert!(fired < work, "fired() before the controller's tick: {body}");
}
