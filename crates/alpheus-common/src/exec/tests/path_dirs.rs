//! The `$PATH` reader: absolute entries only, in order, each once.

use crate::exec::path_dirs::*;
use std::ffi::OsString;
use std::path::PathBuf;

fn env(path: &'static str) -> impl Fn(&str) -> Option<OsString> {
    move |k| (k == "PATH").then(|| OsString::from(path))
}

#[test]
fn only_absolute_entries_in_order_each_once() {
    let dirs = path_dirs(env("/usr/bin::bin:.:/bin:/usr/bin:relative/x"));
    assert_eq!(dirs, [PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
}

#[test]
fn no_path_is_no_directory() {
    assert!(path_dirs(|_| None).is_empty());
}
