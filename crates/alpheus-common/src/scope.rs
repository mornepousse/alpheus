//! Where a program the user asked for is started: in its own `systemd-run --user --scope`, or bare
//! when systemd's user manager is not reachable. Shared by the daemon (the launcher, the hooks, the
//! session rows) and the control center's Power tab, whose locker must outlive a daemon restart.
//!
//! See: docs/decisions.md ("Everything a built-in spawns runs in its own scope").

use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spawner {
    SystemdScope,
    Detached,
}

/// Decided once per open: SystemdScope iff "<runtime_dir>/systemd/private" exists.
pub fn spawner(runtime_dir: &Path) -> Spawner {
    if runtime_dir.join("systemd/private").exists() { Spawner::SystemdScope } else { Spawner::Detached }
}

pub const SYSTEMD_RUN: [&str; 6] = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--"];

/// SystemdScope → SYSTEMD_RUN + argv; Detached → argv.
pub fn wrap(spawner: Spawner, argv: Vec<String>) -> Vec<String> {
    match spawner {
        Spawner::SystemdScope => SYSTEMD_RUN.iter().map(|s| s.to_string()).chain(argv).collect(),
        Spawner::Detached => argv,
    }
}

/// A regular file the caller can actually execute, checked with `access(2)` rather than the
/// mode bits: a mode bit set for some other category (or a root-owned file whose only exec bit
/// belongs to its owner) does not mean this process can run it.
pub fn is_executable_file(p: &Path) -> bool {
    if !fs::metadata(p).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return false };
    // SAFETY: `c` is a valid NUL-terminated string for the lifetime of this call; access(2)
    // only reads it and does not retain the pointer.
    unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
}

/// Absolute path: an executable regular file; bare name: executable in one of `path_dirs`.
pub fn has_program(path_dirs: &[PathBuf], program: &str) -> bool {
    if program.starts_with('/') {
        return is_executable_file(Path::new(program));
    }
    !program.is_empty() && !program.contains('/') && path_dirs.iter().any(|d| is_executable_file(&d.join(program)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_path::TempPath;
    use std::os::unix::fs::PermissionsExt;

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
        let argv = vec!["alpheus-lock".to_string()];
        assert_eq!(wrap(Spawner::Detached, argv.clone()), argv);
        let scoped = wrap(Spawner::SystemdScope, argv);
        assert_eq!(scoped[..6], SYSTEMD_RUN);
        assert_eq!(scoped[6], "alpheus-lock");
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
}
