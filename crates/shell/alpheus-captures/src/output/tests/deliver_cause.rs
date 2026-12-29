//! Why a copy or a save failed, in the notice's words.

use super::super::deliver::{Work, deliver, run};
use super::super::delivery::Delivery;
use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::scope::Scope;
use crate::steps::cause::Cause;
use crate::steps::notice::notice;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::output::Output;
use std::io::{Error, ErrorKind};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;

const PNG: &[u8] = b"png";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("alpheus-cause-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The notice's body after delivering to `goal`, as the daemon builds it.
fn body(exec: &FakeExecutor, goal: Goal, temp: &Path, shots: &Path) -> String {
    let job = Job { scope: Scope::Screen, goal };
    let copy = Argv::fixed(&["wl-copy"]);
    let d = Delivery { job, copy: Some(&copy), save_dir: Some(shots), file_name: "a.png".into(), temp_dir: temp, tool_input: None };
    let finish = run(exec, Work::Text("#000000".into()), &d);
    let finish = if goal == Goal::Save { deliver(exec, PNG, &d) } else { finish };
    notice(&finish, job).unwrap().body
}

#[test]
fn a_failed_copy_says_why() {
    let dir = folder("copy");
    let answers = [
        (Err(ExecError::NotFound), "copy program not found"),
        (Err(ExecError::Timeout), "copy timed out"),
        (Ok(Output { code: Some(1), stdout: String::new(), stderr: String::new() }), "copy program failed"),
        (Ok(Output { code: None, stdout: String::new(), stderr: String::new() }), "copy program failed"),
        (Err(ExecError::Io("x".into())), "Copy failed"),
    ];
    for (answer, words) in answers {
        let exec = FakeExecutor::new();
        exec.respond("wl-copy", answer);
        assert_eq!(body(&exec, Goal::Copy, &dir.join("run"), &dir), words);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_into_a_folder_that_refuses_writing_says_so() {
    let dir = folder("save");
    let shots = dir.join("shots");
    std::fs::create_dir_all(&shots).unwrap();
    std::fs::set_permissions(&shots, std::fs::Permissions::from_mode(0o500)).unwrap();
    let exec = FakeExecutor::new();
    assert_eq!(body(&exec, Goal::Save, &dir.join("run"), &shots), "folder not writable");
    std::fs::set_permissions(&shots, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_disk_s_words() {
    let of = |kind| Cause::of_io(&Error::from(kind)).map(Cause::words);
    assert_eq!(of(ErrorKind::StorageFull), Some("disk full"));
    assert_eq!(of(ErrorKind::QuotaExceeded), Some("disk full"));
    assert_eq!(of(ErrorKind::ReadOnlyFilesystem), Some("folder not writable"));
    assert_eq!(of(ErrorKind::PermissionDenied), Some("folder not writable"));
    assert_eq!(of(ErrorKind::Other), None);
}

/// The copy's temporary file is in the runtime folder, not the user's: its errors are not said.
#[test]
fn a_copy_s_temporary_file_is_not_the_user_s_folder() {
    let dir = folder("temp");
    let locked = dir.join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(body(&FakeExecutor::new(), Goal::Copy, &locked.join("run"), &dir), "Copy failed");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
