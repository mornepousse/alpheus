//! Tests of `with_arg`: the argument goes last, whole, and is checked as the rest is.

use crate::exec::argv::{Argv, ArgvError};

#[test]
fn an_argument_is_added_last_and_whole() {
    let open = Argv::fixed(&["my-open", "--new"]);
    let with = open.with_arg("/srv/a b;c -x").unwrap();
    assert_eq!(with.as_slice(), ["my-open", "--new", "/srv/a b;c -x"]);
    assert_eq!(open.as_slice(), ["my-open", "--new"], "the command itself stays");
}

#[test]
fn an_argument_with_a_nul_is_refused() {
    assert_eq!(Argv::fixed(&["my-open"]).with_arg("a\0b"), Err(ArgvError::Nul));
}
