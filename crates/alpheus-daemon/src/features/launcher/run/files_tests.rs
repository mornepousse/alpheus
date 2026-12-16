//! What a file row runs: Open in a scope, the copies on stdin, the user's actions as whole arguments,
//! and never a line in `launcher-history`. Invented paths, a fake executor, stubs on a temporary `$PATH`.

use super::*;
use crate::features::launcher::config::LauncherConfig;
use crate::features::launcher::files::rank::tests::file;
use crate::features::launcher::model::FileAction;
use crate::features::launcher::testing::TempDir;
use alpheus_common::exec::fake::FakeExecutor;

const SCOPE: &str = "systemd-run --user --scope --quiet --collect --";
const REPORT: &str = "/home/user/Documents/report.pdf";

fn with_files(config: &str) -> Launcher {
    let config = LauncherConfig::from_text(&format!("copy = [\"clip-it\"]\n{config}")).unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.set_recent(vec![file(REPORT, false), file("/home/user/Projects", true)]);
    l
}

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// A directory of executable stubs (never run: the executor is fake).
fn stubs(name: &str, programs: &[&str]) -> TempDir {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new(&format!("run-files-{name}"));
    for p in programs {
        std::fs::write(d.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(d.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    d
}

/// A fake that starts every line this file's tests run.
fn started() -> FakeExecutor {
    let fake = FakeExecutor::new();
    for line in [
        format!("{SCOPE} xdg-open {REPORT}"),
        format!("{SCOPE} print-it {REPORT}"),
        format!("{SCOPE} xdg-open /home/user/Documents"),
        format!("xdg-open {REPORT}"),
        format!("print-it {REPORT}"),
        "xdg-open /home/user/Documents".to_string(),
        "clip-it".to_string(),
    ] {
        fake.ok(&line, "");
    }
    fake
}

fn run(l: &mut Launcher, action: FileAction, spawner: Spawner, fake: &FakeExecutor, history: Option<&Path>) -> Result<Done, String> {
    run_on(l, action, (spawner, fake, history), &["xdg-open", "clip-it", "print-it"])
}

/// `run` with `programs` on the `$PATH` of the open.
fn run_on(
    l: &mut Launcher,
    action: FileAction,
    (spawner, fake, history): (Spawner, &FakeExecutor, Option<&Path>),
    programs: &[&str],
) -> Result<Done, String> {
    // One directory per call: the tests run in parallel and a guard removes its own.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let bin = stubs(&CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string(), programs);
    let dirs = [bin.to_path_buf()];
    let ctx = RunContext { exec: fake, spawner, history_path: history, path_dirs: &dirs };
    perform(l, Activation::File { index: 0, action }, &ctx)
}

#[test]
fn open_runs_in_a_scope() {
    let fake = started();
    let mut l = with_files("");
    assert_eq!(run(&mut l, FileAction::Open, Spawner::SystemdScope, &fake, None), Ok(Done::Close));
    assert_eq!(fake.calls(), [format!("{SCOPE} xdg-open {REPORT}")]);
    let fake = started();
    run(&mut l, FileAction::Open, Spawner::Detached, &fake, None).unwrap();
    assert_eq!(fake.calls(), [format!("xdg-open {REPORT}")]);
}

#[test]
fn copy_goes_on_stdin_never_argv() {
    let fake = started();
    let mut l = with_files("");
    run(&mut l, FileAction::CopyPath, Spawner::SystemdScope, &fake, None).unwrap();
    assert_eq!(fake.inputs(), [("clip-it".to_string(), REPORT.as_bytes().to_vec())]);
    assert!(fake.calls().iter().all(|c| !c.contains(REPORT)), "{:?}", fake.calls());
    run(&mut l, FileAction::CopyName, Spawner::SystemdScope, &fake, None).unwrap();
    assert_eq!(fake.inputs()[1].1, b"report.pdf");
}

#[test]
fn a_user_action_gets_one_argument() {
    let run = v(&["print-it", "--", "{path}", "{name}", "{dir}", "{uri}", "--copies=2"]);
    let mut f = file("/tmp/x; rm -rf ~", false);
    f.href = "file:///tmp/x%3B%20rm%20-rf%20~".into();
    assert_eq!(
        user_argv(&run, &f),
        v(&["print-it", "--", "/tmp/x; rm -rf ~", "x; rm -rf ~", "/tmp", "file:///tmp/x%3B%20rm%20-rf%20~", "--copies=2"])
    );
    let embedded = v(&["print-it", "a{path}"]);
    assert_eq!(user_argv(&embedded, &f), embedded, "a placeholder inside a longer argument stays as written");
}

#[test]
fn a_user_action_runs_in_a_scope() {
    let fake = started();
    let mut l = with_files("[[file_actions]]\nname = \"Print\"\nrun = [\"print-it\", \"{path}\"]\n");
    run(&mut l, FileAction::User(0), Spawner::SystemdScope, &fake, None).unwrap();
    assert_eq!(fake.calls(), [format!("{SCOPE} print-it {REPORT}")]);
    assert_eq!(run(&mut l, FileAction::User(3), Spawner::Detached, &fake, None), Err("the list changed: try again".to_string()));
}

#[test]
fn open_folder_without_gdbus_opens_the_parent_at_once() {
    let fake = started();
    let mut l = with_files("");
    assert_eq!(run(&mut l, FileAction::OpenFolder, Spawner::Detached, &fake, None), Ok(Done::Close));
    assert_eq!(fake.calls(), ["xdg-open /home/user/Documents"]);
    // Without an opener either, there is nothing to fall back on.
    let fake = started();
    let mut l = with_files("open = []");
    assert_eq!(run(&mut l, FileAction::OpenFolder, Spawner::Detached, &fake, None), Err("gdbus: program not found".to_string()));
    assert!(fake.calls().is_empty());
}

#[test]
fn open_folder_with_gdbus_hands_the_call_to_the_glue_and_spawns_nothing() {
    let fake = started();
    let mut l = with_files("");
    let done = run_on(&mut l, FileAction::OpenFolder, (Spawner::SystemdScope, &fake, None), &["xdg-open", "gdbus"]);
    let Ok(Done::ShowFolder(items)) = done else { panic!("{done:?}") };
    assert_eq!(items.gdbus.get(9).map(String::as_str), Some("['file:///home/user/Documents/report.pdf']"));
    assert_eq!(
        items.fallback,
        Some(v(&["systemd-run", "--user", "--scope", "--quiet", "--collect", "--", "xdg-open", "/home/user/Documents"]))
    );
    assert!(fake.calls().is_empty(), "the box closes first: nothing is spawned here");
}

#[test]
fn files_never_enter_launcher_history() {
    let dir = TempDir::new("run-files-history");
    let h = dir.join("history");
    let mut l = with_files("[[file_actions]]\nname = \"Print\"\nrun = [\"print-it\", \"{path}\"]\n");
    let fake = started();
    for a in [FileAction::Open, FileAction::CopyPath, FileAction::CopyName, FileAction::OpenFolder, FileAction::User(0)] {
        run(&mut l, a, Spawner::Detached, &fake, Some(&h)).unwrap();
    }
    let text = std::fs::read_to_string(&h).unwrap_or_default();
    assert!(!text.contains('/') && !text.contains("report"), "{text:?}");
    assert!(l.history.entries().is_empty(), "nothing recorded in memory either");
}

#[test]
fn a_row_that_left_the_list_is_refused() {
    let fake = started();
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), 1_800_000_000);
    assert_eq!(run(&mut l, FileAction::Open, Spawner::Detached, &fake, None), Err("the list changed: try again".to_string()));
}
