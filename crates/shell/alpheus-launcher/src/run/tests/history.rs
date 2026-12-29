//! A usage history that could not be read whole stays as it is.

use crate::run::launch::Launch;
use crate::run::perform::perform;
use crate::run::typing::type_recorded;
use crate::state::activation::Activation;
use crate::state::launcher::Launcher;
use alpheus_bar::launch::run::RunContext;
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::usage::history::History;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const NOW: u64 = 1_700_000_000;

/// Records one use by both ways a use is saved: a copied symbol and a typed one.
fn use_twice(path: &Path) {
    let bin = TempDir::new("history-bin");
    std::fs::write(bin.join("wl-copy"), "").unwrap();
    std::fs::set_permissions(bin.join("wl-copy"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    fake.ok("wtype -", "");
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    let ctx = Launch::new(RunContext { exec: &fake, spawner: Spawner::Detached, path_dirs: &dirs }, Some(path));
    assert!(perform(&mut l, Activation::Copy { text: "x".into(), record: Some("sym:x".into()) }, &ctx).is_ok());
    type_recorded(&fake, (&alpheus_common::exec::argv::Argv::fixed(&["wtype", "-"]), "y", "sym:y"), Some((path, 200, NOW)));
}

#[test]
fn an_unreadable_or_oversized_history_is_not_replaced() {
    let d = TempDir::new("history-kept");
    let big = format!("1\t1\tapp:kept\n{}\n", "#".repeat(1 << 20));
    let h = d.join("big");
    std::fs::write(&h, &big).unwrap();
    use_twice(&h);
    assert_eq!(std::fs::read_to_string(&h).unwrap().len(), big.len(), "cut on read: not written back shorter");

    let h = d.join("locked");
    std::fs::write(&h, "1\t1\tapp:kept\n").unwrap();
    std::fs::set_permissions(&h, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&h).is_ok() {
        return; // root reads it anyway
    }
    use_twice(&h);
    std::fs::set_permissions(&h, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read_to_string(&h).unwrap(), "1\t1\tapp:kept\n");
}
