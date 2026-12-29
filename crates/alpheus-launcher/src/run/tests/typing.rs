//! A symbol that could not be typed goes to the copy program.

use crate::run::typing::{copy_instead, type_recorded};
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::fake::FakeExecutor;

fn argv(a: &[&str]) -> Argv {
    Argv::new(a.iter().map(|s| s.to_string()).collect()).unwrap()
}

#[test]
fn an_untyped_symbol_is_copied_instead_and_said() {
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    let at = None;
    assert!(!type_recorded(&fake, (&argv(&["wtype", "-"]), "\u{20ac}", "sym:\u{20ac}"), at), "no wtype");
    assert_eq!(copy_instead(&fake, Some(&argv(&["wl-copy"])), "\u{20ac}"), "symbol not typed: copied instead");
    assert_eq!(fake.calls(), ["wtype -", "wl-copy"]);
    assert_eq!(fake.inputs()[1], ("wl-copy".to_string(), "\u{20ac}".as_bytes().to_vec()), "on stdin, never argv");
    fake.ok("wtype -", "");
    assert!(type_recorded(&fake, (&argv(&["wtype", "-"]), "\u{20ac}", "sym:\u{20ac}"), None));
}

#[test]
fn a_copy_that_fails_too_never_says_copied() {
    let fake = FakeExecutor::new();
    assert_eq!(copy_instead(&fake, Some(&argv(&["wl-copy"])), "x"), "symbol not typed");
    assert_eq!(copy_instead(&fake, None, "x"), "symbol not typed");
}
