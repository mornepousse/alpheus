//! What is said after a typing: nothing when the symbol went in, the copy's words when it did not.

use crate::run::typing::{copy_if_untyped, type_recorded};
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::fake::FakeExecutor;

#[test]
fn a_typed_symbol_is_neither_copied_nor_said() {
    let fake = FakeExecutor::new();
    fake.ok("wtype -", "");
    fake.ok("wl-copy", "");
    let typed = type_recorded(&fake, (&Argv::fixed(&["wtype", "-"]), "\u{20ac}", "sym:\u{20ac}"), None);
    assert_eq!(copy_if_untyped(&fake, typed, Some(&Argv::fixed(&["wl-copy"])), "\u{20ac}"), None);
    assert_eq!(fake.calls(), ["wtype -"], "nothing copied");
}

#[test]
fn a_symbol_that_was_not_typed_is_copied_and_said() {
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    let typed = type_recorded(&fake, (&Argv::fixed(&["wtype", "-"]), "\u{20ac}", "sym:\u{20ac}"), None);
    let said = copy_if_untyped(&fake, typed, Some(&Argv::fixed(&["wl-copy"])), "\u{20ac}");
    assert_eq!(said, Some("symbol not typed: copied instead"));
    assert_eq!(said.map(crate::run::typing::of_text), Some("text not typed: copied instead"), "a clipboard entry's text");
    assert_eq!(crate::run::typing::of_text("symbol not typed"), "text not typed");
    assert_eq!(fake.calls(), ["wtype -", "wl-copy"]);
    assert_eq!(fake.inputs()[1], ("wl-copy".to_string(), "\u{20ac}".as_bytes().to_vec()), "the text, on stdin");
}
