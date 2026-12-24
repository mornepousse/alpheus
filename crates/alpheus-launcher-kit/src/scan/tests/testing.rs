//! What the scan's tests share: a tree of desktop files and its environment.

use crate::scan::scan_env::ScanEnv;
use alpheus_base::files::testing::TempDir;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

pub(super) const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/desktop-tree");

/// An empty temporary dir, removed when the returned guard drops.
pub(super) fn temp(name: &str) -> TempDir {
    TempDir::new(&format!("scan-{name}"))
}

pub(super) fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            copy_tree(&src, &dst);
        } else {
            fs::copy(&src, &dst).unwrap();
        }
    }
}

/// `<root>/bin` holding an executable per name: the entries' programs, since an entry whose
/// program is not on the path is absent.
pub(super) fn programs(root: &Path, names: &[&str]) -> PathBuf {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for n in names {
        executable(&bin.join(n));
    }
    bin
}

/// The fixture trees in a temporary dir, plus a symlinked file (made here:
/// a symlink committed to git is fragile across checkouts and archives), with the
/// programs their entries (and the tests' own) name on the path.
pub(super) fn tree(name: &str) -> (TempDir, ScanEnv) {
    let r = temp(name);
    copy_tree(Path::new(FIXTURES), &r);
    symlink(r.join("elsewhere/linked.desktop"), r.join("user/applications/org.example.Linked.desktop")).unwrap();
    let names = [
        "example-browser",
        "example-mail",
        "example-player",
        "example-settings",
        "example-terminal",
        "linked-app",
        "zeta-notes",
        "huge",
        "locked",
        "x",
    ];
    let env = ScanEnv {
        app_dirs: vec![r.join("user/applications"), r.join("system/applications")],
        path_dirs: vec![programs(&r, &names)],
        locale: None,
        desktops: vec![],
        recent: None,
    };
    (r, env)
}

pub(super) fn executable(path: &Path) {
    fs::write(path, "#!/bin/sh\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

pub(super) fn empty() -> ScanEnv {
    ScanEnv { app_dirs: vec![], path_dirs: vec![], locale: None, desktops: vec![], recent: None }
}
