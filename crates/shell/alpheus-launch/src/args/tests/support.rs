//! What the tests of the command line share: the arguments as the program gets them.

use std::ffi::OsString;

pub(super) fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(|s| OsString::from(*s)).collect()
}
