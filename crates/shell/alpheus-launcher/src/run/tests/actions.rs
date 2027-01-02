//! What the lines of Ctrl+K's list run: an app in the terminal, and a clipboard entry's own. A fake
//! executor, stubs on a temporary `$PATH`, invented paths.

use crate::run::clip::{ClipPlace, one_line, perform_clip};
use crate::run::done::Done;
use crate::run::launch::Launch;
use crate::run::perform::perform;
use crate::state::activation::Activation;
use crate::state::clip_act::ClipAct;
use crate::state::launcher::Launcher;
use alpheus_bar::launch::run::RunContext;
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::files::mounts;
use alpheus_launcher_kit::scan::catalog::Catalog;
use alpheus_launcher_kit::usage::history::History;
use std::path::Path;

const SCOPE: &str = "systemd-run --user --scope --quiet --collect --";
const CONFIG: &str = "copy = [\"clip-it\"]\nopen = [\"opener\"]\ntype = [\"typer\", \"-\"]\nterminal_hold = [\"held\", \"-e\"]\n";

fn launcher() -> Launcher {
    let config = LauncherConfig::from_text(CONFIG).unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    let app = DesktopEntry {
        id: "org.example.Viewer.desktop".into(),
        path: "/usr/share/applications/org.example.Viewer.desktop".into(),
        name: "Viewer".into(),
        generic_name: None,
        comment: None,
        keywords: vec![],
        icon: None,
        exec: "viewer --new %u".into(),
        terminal: false,
        startup_wm_class: None,
        actions: vec![],
    };
    l.set_catalog(Catalog { apps: vec![app], commands: vec![] });
    l
}

/// A directory of executable stubs (never run: the executor is fake).
fn stubs(name: &str) -> TempDir {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new(&format!("run-actions-{name}"));
    for p in ["viewer", "held", "clip-it", "opener", "typer"] {
        std::fs::write(d.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(d.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    d
}

/// A fake that starts `lines`, and the copy program.
fn started(lines: &[&str]) -> FakeExecutor {
    let exec = FakeExecutor::new();
    for line in lines.iter().chain(&["clip-it"]) {
        exec.ok(line, "");
    }
    exec
}

fn clip(dir: &TempDir, exec: &FakeExecutor, act: ClipAct, text: &str, home: Option<&Path>) -> Result<Done, String> {
    let path_dirs = vec![dir.to_path_buf()];
    let ctx = Launch::new(RunContext { exec, spawner: Spawner::SystemdScope, path_dirs: &path_dirs }, None);
    let table = mounts::parse("1 0 8:1 / / rw - ext4 /dev/x rw\n2 1 0:1 / /net rw - nfs4 server:/x rw\n");
    perform_clip(&launcher(), &ctx, act, text, &ClipPlace { home, mounts: Some(&table) })
}

#[test]
fn open_in_terminal_holds_the_app_open_and_is_recorded_as_its_use() {
    let dir = stubs("terminal");
    let exec = started(&[&format!("{SCOPE} held -e viewer --new")]);
    let path_dirs = vec![dir.to_path_buf()];
    let history = dir.join("launcher-history");
    let mut l = launcher();
    let ctx = Launch::new(RunContext { exec: &exec, spawner: Spawner::SystemdScope, path_dirs: &path_dirs }, Some(&history));
    assert_eq!(perform(&mut l, Activation::AppTerminal { index: 0 }, &ctx), Ok(Done::Close));
    assert_eq!(exec.calls(), [format!("{SCOPE} held -e viewer --new")]);
    let kept = std::fs::read_to_string(&history).unwrap();
    assert!(kept.contains("org.example.Viewer.desktop"), "{kept}");
}

#[test]
fn a_flattened_entry_goes_to_the_copy_program_on_its_input() {
    assert_eq!(one_line("  one \r\n\n two  words \n"), "one two  words");
    let dir = stubs("line");
    let exec = started(&[]);
    assert_eq!(clip(&dir, &exec, ClipAct::CopyLine, "one\ntwo\n", None), Ok(Done::Close));
    assert_eq!(exec.calls(), ["clip-it"]);
    assert_eq!(exec.inputs(), [("clip-it".to_string(), b"one two".to_vec())]);
}

#[test]
fn an_address_is_opened_as_written_and_anything_else_is_refused() {
    let dir = stubs("url");
    let exec = started(&[&format!("{SCOPE} opener https://example.org/?q=a&b;rm")]);
    assert_eq!(clip(&dir, &exec, ClipAct::OpenUrl, " https://example.org/?q=a&b;rm\n", None), Ok(Done::Close));
    assert_eq!(exec.calls(), [format!("{SCOPE} opener https://example.org/?q=a&b;rm")]);
    let exec = FakeExecutor::new();
    for text in ["-v", "https://example.org x", "https://a\nhttps://b"] {
        assert_eq!(clip(&dir, &exec, ClipAct::OpenUrl, text, None), Err("not a web address".to_string()), "{text:?}");
    }
    assert!(exec.calls().is_empty());
}

#[test]
fn open_folder_opens_a_folder_or_the_one_holding_a_file() {
    let dir = stubs("folder");
    let home = dir.join("home");
    std::fs::create_dir_all(home.join("projects")).unwrap();
    std::fs::write(home.join("projects/a.txt"), "x").unwrap();
    let projects = home.join("projects").display().to_string();
    for text in ["~/projects", "~/projects/a.txt", &format!("{projects}\n")] {
        let exec = started(&[&format!("{SCOPE} opener {projects}")]);
        assert_eq!(clip(&dir, &exec, ClipAct::OpenFolder, text, Some(&home)), Ok(Done::Close), "{text}");
        assert_eq!(exec.calls(), [format!("{SCOPE} opener {projects}")], "{text}");
    }
    let exec = FakeExecutor::new();
    assert_eq!(clip(&dir, &exec, ClipAct::OpenFolder, "~/gone", Some(&home)), Err("no such file or folder".into()));
    assert_eq!(clip(&dir, &exec, ClipAct::OpenFolder, "~/projects", None), Err("no such file or folder".into()));
    // A remote mount is never asked: a stat there can hang the bar.
    assert_eq!(clip(&dir, &exec, ClipAct::OpenFolder, "/net/share", None), Err("not opened: on a network mount".into()));
    assert!(exec.calls().is_empty());
}

#[test]
fn open_folder_refuses_a_path_that_leads_into_a_remote_mount() {
    let dir = stubs("remote");
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::os::unix::fs::symlink("/net/share", home.join("nas")).unwrap();
    let exec = FakeExecutor::new();
    let refused = Err("not opened: on a network mount".to_string());
    for text in ["~/nas/report.pdf", "/home/../net/share"] {
        assert_eq!(clip(&dir, &exec, ClipAct::OpenFolder, text, Some(&home)), refused, "{text}");
    }
    assert!(exec.calls().is_empty());
}

#[test]
fn open_folder_without_a_mount_table_opens_nothing() {
    let dir = stubs("no-table");
    let exec = FakeExecutor::new();
    let path_dirs = vec![dir.to_path_buf()];
    let ctx = Launch::new(RunContext { exec: &exec, spawner: Spawner::SystemdScope, path_dirs: &path_dirs }, None);
    let place = ClipPlace { home: None, mounts: None };
    let text = dir.display().to_string();
    let done = perform_clip(&launcher(), &ctx, ClipAct::OpenFolder, &text, &place);
    assert_eq!(done, Err("not opened: the mounts are unknown".to_string()));
    assert!(exec.calls().is_empty());
}

#[test]
fn open_folder_asks_the_file_manager_to_show_a_file_as_a_file_row_does() {
    use std::os::unix::fs::PermissionsExt;
    let dir = stubs("show");
    std::fs::write(dir.join("gdbus"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(dir.join("gdbus"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(dir.join("a.txt"), "x").unwrap();
    let exec = FakeExecutor::new();
    let file = dir.join("a.txt").display().to_string();
    let Ok(Done::ShowFolder(items)) = clip(&dir, &exec, ClipAct::OpenFolder, &file, None) else { panic!("not shown") };
    assert!(items.gdbus.iter().any(|a| a.contains("a.txt")), "the file is selected: {:?}", items.gdbus);
    assert!(items.fallback.is_some());
    assert!(exec.calls().is_empty(), "the daemon starts it once the box is gone");
}

#[test]
fn typing_waits_for_the_box_to_close_and_records_nothing() {
    let dir = stubs("type");
    let exec = FakeExecutor::new();
    let done = clip(&dir, &exec, ClipAct::Type, "a b", None).unwrap();
    assert!(matches!(done, Done::Type { ref text, ref record, .. } if text == "a b" && record.is_empty()), "{done:?}");
    // The whole text is looked at again: a line break typed into a terminal runs the line.
    for text in ["a\nb", "ls\n", "ls\r"] {
        assert_eq!(clip(&dir, &exec, ClipAct::Type, text, None), Err("not typed: more than one line".to_string()), "{text:?}");
    }
    assert!(exec.calls().is_empty(), "nothing is typed into the box");
}
