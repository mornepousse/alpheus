//! Tests of the Wi-Fi QR program's lookup, on names only: no real path is asked.

use crate::radios::wifi_qr::*;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const EXE: &str = "/opt/alpheus/alpheus-demon";
const BESIDE: &str = "/opt/alpheus/alpheus-wifi-qr";

fn dirs(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

#[test]
fn the_first_path_folder_that_has_it_wins() {
    let has = |p: &Path| p != Path::new("/a/alpheus-wifi-qr");
    let found = wifi_qr_program(&dirs(&["/a", "/b", "/c"]), Path::new(EXE), has);
    assert_eq!(found, Some(PathBuf::from("/b/alpheus-wifi-qr")), "before /c and before the program's own folder");
    // The path goes into an argv as text: a folder that is not UTF-8 is passed over.
    let odd = PathBuf::from(OsStr::from_bytes(b"/odd-\xff"));
    let found = wifi_qr_program(&[odd, PathBuf::from("/b")], Path::new(EXE), |_| true);
    assert_eq!(found, Some(PathBuf::from("/b/alpheus-wifi-qr")));
}

#[test]
fn it_is_taken_beside_the_program_when_no_path_folder_has_it() {
    let found = wifi_qr_program(&dirs(&["/a", "/b"]), Path::new(EXE), |p| p == Path::new(BESIDE));
    assert_eq!(found, Some(PathBuf::from(BESIDE)));
}

#[test]
fn none_when_it_is_nowhere() {
    assert_eq!(wifi_qr_program(&dirs(&["/a"]), Path::new(EXE), |_| false), None);
    // No executable path known: nothing is beside it, not even in the working directory.
    assert_eq!(wifi_qr_program(&[], Path::new(""), |_| true), None);
}
