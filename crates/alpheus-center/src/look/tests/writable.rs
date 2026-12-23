//! Tests of `writable` (`writable.rs`): where a choice goes, read without opening theme.toml.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::super::writable::*;
use super::theme_file::scratch;

use std::os::unix::fs::PermissionsExt;

fn mode(path: &Path, bits: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
}

#[test]
fn a_plain_theme_toml_or_none_in_a_writable_folder_is_written() {
    let dir = scratch("where-plain");
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(writable(&dir), Where::ThemeToml, "no file yet: the folder decides");
    std::fs::write(dir.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    assert_eq!(writable(&dir), Where::ThemeToml);
    assert_eq!(writable(&dir.join("not").join("yet")), Where::ThemeToml, "a folder to create: the nearest one above");
}

#[test]
fn a_0444_target_behind_a_link_is_saved() {
    let dir = scratch("where-link");
    let real = scratch("where-link-real");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    mode(&real.join("theme.toml"), 0o444);
    std::os::unix::fs::symlink(real.join("theme.toml"), dir.join("theme.toml")).unwrap();
    assert_eq!(writable(&dir), Where::Saved);
    mode(&real.join("theme.toml"), 0o644);
    assert_eq!(writable(&dir), Where::ThemeToml, "the decision follows the target, each time");
}

#[test]
fn a_read_only_directory_without_the_file_is_saved() {
    let dir = scratch("where-ro");
    std::fs::create_dir_all(&dir).unwrap();
    mode(&dir, 0o555);
    let found = (writable(&dir), writable(&dir.join("below")));
    mode(&dir, 0o755);
    assert_eq!(found, (Where::Saved, Where::Saved));
}

#[test]
fn writable_opens_nothing() {
    let dir = scratch("where-quiet");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("theme.toml"), "mode = \"dark\"\n").unwrap();
    let before = std::fs::metadata(dir.join("theme.toml")).unwrap().modified().unwrap();
    // SAFETY: plain inotify calls on a descriptor this test owns and closes.
    let fd = unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        assert!(fd >= 0);
        let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).unwrap();
        let all = libc::IN_ACCESS | libc::IN_OPEN | libc::IN_MODIFY | libc::IN_ATTRIB | libc::IN_CLOSE_WRITE | libc::IN_CLOSE_NOWRITE;
        assert!(libc::inotify_add_watch(fd, c.as_ptr(), all) >= 0);
        fd
    };
    assert_eq!(writable(&dir), Where::ThemeToml);
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is a valid buffer of the length given; `fd` is the one opened above.
    let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
    // SAFETY: closes the descriptor opened above, once.
    unsafe { libc::close(fd) };
    assert!(n < 0, "an event reached the folder's watch: {n} bytes");
    assert_eq!(std::fs::metadata(dir.join("theme.toml")).unwrap().modified().unwrap(), before);
}
