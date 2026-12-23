use crate::state::nesting::{MAX_NESTING, too_deep};

/// The pre-check counts `{` and `[` outside strings only: brackets in a title, or after an
/// escaped quote, are text.
#[test]
fn nesting_is_counted_outside_strings() {
    let brackets = "[{".repeat(200);
    assert!(!too_deep(format!(r#"{{"name":"{brackets}"}}"#).as_bytes()));
    assert!(!too_deep(format!(r#"{{"name":"q\"{brackets}\\"}}"#).as_bytes()), "an escaped quote stays inside");
    assert!(too_deep(format!(r#"{{"name":"\\",{brackets}}}"#).as_bytes()), "an escaped backslash ends the string");
    let levels = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(!too_deep(levels(MAX_NESTING).as_bytes()));
    assert!(too_deep(levels(MAX_NESTING + 1).as_bytes()));
    assert!(!too_deep(format!("{}{}", levels(MAX_NESTING), levels(MAX_NESTING)).as_bytes()), "depth, not a count");
}
