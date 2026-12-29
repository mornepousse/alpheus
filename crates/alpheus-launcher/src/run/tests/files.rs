//! What a file row runs: Open in a scope, the copies on stdin, the user's actions as whole arguments,
//! and never a line in `launcher-history`. Invented paths, a fake executor, stubs on a temporary `$PATH`.

use crate::run::argv::user_argv;
use crate::run::done::Done;
use crate::run::launch::Launch;
use crate::run::perform::perform;
use crate::state::activation::Activation;
use crate::state::file_action::FileAction;
use crate::state::launcher::Launcher;
use crate::testing::file;
use alpheus_bar::launch::run::RunContext;
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::usage::history::History;
use std::path::Path;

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
    let ctx = Launch::new(RunContext { exec: fake, spawner, path_dirs: &dirs }, history);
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
    let run = Argv::fixed(&["print-it", "--", "{path}", "{name}", "{dir}", "{uri}", "--copies=2"]);
    let mut f = file("/tmp/x; rm -rf ~", false);
    f.href = "file:///tmp/x%3B%20rm%20-rf%20~".into();
    assert_eq!(
        user_argv(&run, &f).unwrap().as_slice(),
        v(&["print-it", "--", "/tmp/x; rm -rf ~", "x; rm -rf ~", "/tmp", "file:///tmp/x%3B%20rm%20-rf%20~", "--copies=2"])
    );
    let embedded = Argv::fixed(&["print-it", "a{path}"]);
    assert_eq!(user_argv(&embedded, &f), Ok(embedded.clone()), "a placeholder inside a longer argument stays as written");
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
    assert_eq!(items.fallback, Some((Spawner::SystemdScope, Argv::fixed(&["xdg-open", "/home/user/Documents"]))));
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

/// A launcher of the app list with the query history on at `path`, one app (`firefox`).
fn recording(path: &Path, limit: usize) -> Launcher {
    let config = LauncherConfig::from_text(&format!("query_history = {limit}")).unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.set_catalog(alpheus_launcher_kit::scan::catalog::Catalog {
        apps: vec![DesktopEntry {
            id: "fox.desktop".into(),
            path: "/usr/share/applications/fox.desktop".into(),
            name: "Fox".into(),
            generic_name: None,
            comment: None,
            keywords: vec![],
            icon: None,
            exec: "fox".into(),
            terminal: false,
            startup_wm_class: None,
            actions: vec![],
        }],
        commands: vec![],
    });
    l.queries_path = Some(path.to_path_buf());
    l
}

fn type_and_enter(l: &mut Launcher, text: &str, fake: &FakeExecutor) -> Result<Done, String> {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    for c in text.chars() {
        l.key(alpheus_surface::keys::key::Key::Char(c));
    }
    let bin = stubs(&format!("queries-{}", CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)), &["fox"]);
    let dirs = [bin.to_path_buf()];
    let ctx = Launch::new(RunContext { exec: fake, spawner: Spawner::Detached, path_dirs: &dirs }, None);
    match l.key(alpheus_surface::keys::key::Key::Enter) {
        crate::state::outcome::Outcome::Activate(a) => perform(l, a, &ctx),
        o => panic!("not an activation: {o:?}"),
    }
}

fn private_dir(name: &str) -> TempDir {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new(name);
    std::fs::set_permissions(&*d, std::fs::Permissions::from_mode(0o700)).unwrap();
    d
}

#[test]
fn an_acted_query_is_recorded_and_an_esc_closed_one_is_not() {
    let d = private_dir("run-queries-acted");
    let path = d.join("launcher-queries");
    let fake = FakeExecutor::new();
    fake.ok("fox", "");
    let mut l = recording(&path, 50);
    assert_eq!(type_and_enter(&mut l, "fo", &fake), Ok(Done::Close));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "fo\n");
    // A new open: a query ended by Esc never reaches `perform`, so the file is as it was.
    let mut l = recording(&path, 50);
    for c in "secret".chars() {
        l.key(alpheus_surface::keys::key::Key::Char(c));
    }
    assert_eq!(l.key(alpheus_surface::keys::key::Key::Escape), crate::state::outcome::Outcome::Close);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "fo\n");
    // A launch that failed leaves nothing either.
    let mut l = recording(&path, 50);
    let none = FakeExecutor::new();
    for c in "fox".chars() {
        l.key(alpheus_surface::keys::key::Key::Char(c));
    }
    let a = match l.key(alpheus_surface::keys::key::Key::Enter) {
        crate::state::outcome::Outcome::Activate(a) => a,
        o => panic!("{o:?}"),
    };
    let ctx = Launch::new(RunContext { exec: &none, spawner: Spawner::Detached, path_dirs: &[] }, None);
    assert!(perform(&mut l, a, &ctx).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "fo\n");
}

#[test]
fn an_unreadable_history_is_never_overwritten_by_one_row() {
    use std::os::unix::fs::PermissionsExt;
    let d = private_dir("run-queries-unreadable");
    let path = d.join("launcher-queries");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o0)).unwrap();
    let fake = FakeExecutor::new();
    fake.ok("fox", "");
    let mut l = recording(&path, 50);
    assert_eq!(type_and_enter(&mut l, "fo", &fake), Ok(Done::Close));
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n", "Failed: the record is skipped");
    // A link is not ours (`NotOurs`): the target is untouched and the link stays.
    let real = d.join("real");
    std::fs::write(&real, "kept\n").unwrap();
    let link = d.join("linked");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut l = recording(&link, 50);
    assert_eq!(type_and_enter(&mut l, "fo", &fake), Ok(Done::Close));
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "kept\n");
}

#[test]
fn a_query_is_kept_only_with_the_history_on() {
    let d = private_dir("run-queries-off");
    let path = d.join("launcher-queries");
    let fake = FakeExecutor::new();
    fake.ok("fox", "");
    let mut l = recording(&path, 50);
    l.queries_path = None;
    type_and_enter(&mut l, "fo", &fake).unwrap();
    assert!(!path.exists());
    let mut l = recording(&path, 0);
    type_and_enter(&mut l, "fo", &fake).unwrap();
    assert!(!path.exists(), "a limit of 0 writes nothing even with a path");
}

#[test]
fn dmenu_and_password_queries_never_reach_disk() {
    let d = private_dir("run-queries-dmenu");
    let path = d.join("launcher-queries");
    let fake = FakeExecutor::new();
    let ctx = Launch::new(RunContext { exec: &fake, spawner: Spawner::Detached, path_dirs: &[] }, None);
    let config = LauncherConfig::from_text("query_history = 50").unwrap();
    let mut menu = Launcher::for_script(config.clone(), None, vec!["alpha".into()]);
    menu.queries_path = Some(path.clone());
    for c in "alp".chars() {
        menu.key(alpheus_surface::keys::key::Key::Char(c));
    }
    let a = Activation::Choose { text: "alpha".into(), line: Some(0) };
    assert!(perform(&mut menu, a, &ctx).is_ok());
    let flags = alpheus_common::launcher_ipc::dmenu_flags::DmenuFlags { password: true, ..Default::default() };
    let mut pw = Launcher::for_dmenu(config, None, vec![], flags);
    pw.queries_path = Some(path.clone());
    for c in "hunter".chars() {
        pw.key(alpheus_surface::keys::key::Key::Char(c));
    }
    assert!(perform(&mut pw, Activation::Choose { text: "hunter".into(), line: None }, &ctx).is_ok());
    assert!(!path.exists());
}

#[test]
fn launcher_history_still_holds_ids_only() {
    let d = private_dir("run-queries-ids");
    let queries = d.join("launcher-queries");
    let history = d.join("launcher-history");
    let fake = FakeExecutor::new();
    fake.ok("fox", "");
    let mut l = recording(&queries, 50);
    l.history = History::empty(200);
    let bin = stubs("queries-ids", &["fox"]);
    let dirs = [bin.to_path_buf()];
    let ctx = Launch::new(RunContext { exec: &fake, spawner: Spawner::Detached, path_dirs: &dirs }, Some(&history));
    for c in "fo".chars() {
        l.key(alpheus_surface::keys::key::Key::Char(c));
    }
    let a = match l.key(alpheus_surface::keys::key::Key::Enter) {
        crate::state::outcome::Outcome::Activate(a) => a,
        o => panic!("{o:?}"),
    };
    perform(&mut l, a, &ctx).unwrap();
    let text = std::fs::read_to_string(&history).unwrap();
    assert!(text.contains("app:fox.desktop"), "{text}");
    assert!(!text.contains("fo\n") && text.lines().all(|l| !l.ends_with("\tfo")), "the query is not in the history: {text}");
    assert_eq!(std::fs::read_to_string(&queries).unwrap(), "fo\n");
}
