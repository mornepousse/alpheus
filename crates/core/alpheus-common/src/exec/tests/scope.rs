//! Where a program is started: the scope's wrapper, the bare fallback, the executable test.

use crate::exec::argv::Argv;
use crate::exec::error::ExecError;
use crate::exec::fake::FakeExecutor;
use crate::exec::scope::*;
use crate::temp_path::TempPath;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn running_as_root() -> bool {
    // SAFETY: geteuid(2) cannot fail.
    unsafe { libc::geteuid() == 0 }
}

fn executable(path: &Path) {
    fs::write(path, "#!/bin/sh\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn the_scope_follows_the_private_socket() {
    let dir = TempPath::new("scope");
    fs::create_dir_all(dir.join("systemd")).unwrap();
    assert_eq!(spawner(&dir), Spawner::Detached);
    fs::write(dir.join("systemd/private"), "").unwrap();
    assert_eq!(spawner(&dir), Spawner::SystemdScope);
    let argv = Argv::fixed(&["alpheus-lock"]);
    assert_eq!(wrap(Spawner::Detached, argv.clone()), argv);
    let scoped = wrap(Spawner::SystemdScope, argv);
    assert_eq!(scoped.as_slice()[..6], SYSTEMD_RUN);
    assert_eq!(scoped.as_slice()[6], "alpheus-lock");
}

/// The program is looked up before `systemd-run` starts it detached, which would hide a missing
/// one: not found, and nothing is spawned.
#[test]
fn a_missing_program_is_not_found_even_in_a_scope() {
    let rt = TempPath::dir("scope-missing-rt");
    fs::create_dir_all(rt.join("systemd")).unwrap();
    fs::write(rt.join("systemd/private"), "").unwrap();
    let bin = TempPath::dir("scope-missing-bin");
    let exec = FakeExecutor::new();
    let argv = Argv::fixed(&["alpheus-lock"]);
    assert_eq!(spawn_scoped(&exec, &rt, std::slice::from_ref(&*bin), &argv), Err(ExecError::NotFound));
    assert!(exec.calls().is_empty(), "{:?}", exec.calls());
}

#[test]
fn a_program_starts_in_its_scope_or_bare_when_systemd_run_is_missing() {
    let rt = TempPath::dir("scope-run-rt");
    let bin = TempPath::dir("scope-run-bin");
    executable(&bin.join("alpheus-lock"));
    let dirs = [bin.to_path_buf()];
    let argv = Argv::fixed(&["alpheus-lock", "--now"]);
    let scope = format!("{} ", SYSTEMD_RUN.join(" "));
    let bare = FakeExecutor::new();
    bare.ok("alpheus-lock --now", "");
    assert_eq!(spawn_scoped(&bare, &rt, &dirs, &argv), Ok(()));
    assert_eq!(bare.calls(), ["alpheus-lock --now"]);
    fs::create_dir_all(rt.join("systemd")).unwrap();
    fs::write(rt.join("systemd/private"), "").unwrap();
    let scoped = FakeExecutor::new();
    scoped.ok(&format!("{scope}alpheus-lock --now"), "");
    assert_eq!(spawn_scoped(&scoped, &rt, &dirs, &argv), Ok(()));
    assert_eq!(scoped.calls(), [format!("{scope}alpheus-lock --now")]);
    let no_systemd_run = FakeExecutor::new();
    no_systemd_run.ok("alpheus-lock --now", "");
    assert_eq!(spawn_scoped(&no_systemd_run, &rt, &dirs, &argv), Ok(()));
    assert_eq!(no_systemd_run.calls(), [format!("{scope}alpheus-lock --now"), "alpheus-lock --now".to_string()]);
    let broken = FakeExecutor::new();
    broken.respond(&format!("{scope}alpheus-lock --now"), Err(ExecError::Io("boom".into())));
    assert_eq!(spawn_scoped(&broken, &rt, &dirs, &argv), Err(ExecError::Io("boom".into())));
    assert_eq!(broken.calls().len(), 1, "only a missing systemd-run falls back");
}

/// A root-owned 0700 file the caller cannot run is not constructible in these tests (we do
/// not run as a second, unprivileged user against a root-owned file); this covers the
/// ordinary case of a file the caller owns, gated by whether it has an owner-exec bit at all.
#[test]
fn is_executable_file_respects_the_owner_exec_bit() {
    let r = TempPath::dir("scope-access-owner");
    let file = r.join("script");
    fs::write(&file, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(!is_executable_file(&file), "0600: no exec bit at all");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(is_executable_file(&file), "0700: the owner can execute");
}

/// Unlike `0o600` vs `0o700` above, this tells `access(2)` apart from a bare mode-bits
/// check: as the file's owner, POSIX `access()` consults only the owner's permission bits,
/// so a file executable for "other" but not for its owner must still read as not executable
/// — the same category of mistake as the root-owned case the fix targets, reproduced
/// without needing a second uid.
#[test]
fn is_executable_file_checks_the_callers_own_category_not_any_bit() {
    let r = TempPath::dir("scope-access-category");
    let file = r.join("other-only");
    fs::write(&file, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o001)).unwrap();
    if !running_as_root() {
        assert!(!is_executable_file(&file), "executable for \"other\" only, but we are its owner");
    }
}

#[test]
fn has_program_both_forms() {
    let root = TempPath::dir("scope-has");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    executable(&bin.join("present"));
    fs::write(bin.join("plain"), "").unwrap();
    let dirs = [bin.clone()];
    assert!(has_program(&dirs, "present"));
    assert!(!has_program(&dirs, "plain"), "not executable");
    assert!(!has_program(&dirs, "absent"));
    assert!(has_program(&dirs, bin.join("present").to_str().unwrap()));
    assert!(!has_program(&dirs, bin.join("plain").to_str().unwrap()));
    assert!(!has_program(&dirs, bin.to_str().unwrap()), "a directory");
    assert!(!has_program(&[bin.parent().unwrap().to_path_buf()], "bin/present"), "a relative path is not searched");
    assert!(!has_program(&dirs, ""));
}
