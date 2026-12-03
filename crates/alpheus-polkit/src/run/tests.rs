//! Tests of the resident's choices that need no bus: where the prompt is.

use super::*;

#[test]
fn the_prompt_argument_wins() {
    let exists = |p: &Path| p == Path::new("/opt/p") || p == Path::new("/usr/bin/alpheus-polkit-prompt");
    let got = prompt_path(Some("/opt/p".into()), Ok("/usr/bin/alpheus-polkit".into()), exists);
    assert_eq!(got, Some(PathBuf::from("/opt/p")));
    // An argument naming nothing is not replaced behind the owner's back.
    assert_eq!(prompt_path(Some("/gone".into()), Ok("/usr/bin/alpheus-polkit".into()), exists), None);
}

#[test]
fn the_sibling_is_found_beside_the_executable() {
    let exists = |p: &Path| p == Path::new("/usr/bin/alpheus-polkit-prompt");
    let got = prompt_path(None, Ok("/usr/bin/alpheus-polkit".into()), exists);
    assert_eq!(got, Some(PathBuf::from("/usr/bin/alpheus-polkit-prompt")));
}

#[test]
fn no_prompt_anywhere_is_none() {
    assert_eq!(prompt_path(None, Ok("/usr/bin/alpheus-polkit".into()), |_| false), None);
    assert_eq!(prompt_path(None, Err(io::Error::other("no exe")), |_| true), None);
}
