use crate::run::argv::{app_argv, shell_argv, tool_argv};
use crate::run::done::Done;
use crate::run::launch::Launch;
use crate::run::perform::perform;
use crate::run::typing::type_recorded;
use crate::state::activation::Activation;
use crate::state::launcher::Launcher;
use crate::tools::catalog::builtin::table::BUILTINS;
use crate::tools::nav::tool_action::ToolAction;
use alpheus_bar::launch::run::{RunContext, focus_argv};
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::launcher::{launcher_config::LauncherConfig, source_config::SourceConfig};
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_launcher_kit::desktop::desktop_action::DesktopAction;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::scan::catalog::Catalog;
use alpheus_launcher_kit::sources::entries::Entries;
use alpheus_launcher_kit::sources::source_entry::SourceEntry;
use alpheus_launcher_kit::usage::history::History;
use std::path::{Path, PathBuf};

const NOW: u64 = 1_800_000_000;
const SCOPE: &str = "systemd-run --user --scope --quiet --collect --";

fn entry(id: &str, name: &str, exec: &str) -> DesktopEntry {
    DesktopEntry {
        id: id.into(),
        path: PathBuf::from(format!("/usr/share/applications/{id}")),
        name: name.into(),
        generic_name: None,
        comment: None,
        keywords: vec![],
        icon: None,
        exec: exec.into(),
        terminal: false,
        startup_wm_class: None,
        actions: vec![],
    }
}

fn catalog() -> Catalog {
    let mut firefox = entry("org.mozilla.firefox.desktop", "Firefox", "firefox %u");
    firefox.actions = vec![
        DesktopAction { key: "new-window".into(), name: "New Window".into(), exec: "firefox --new-window %u".into() },
        DesktopAction { key: "new-private-window".into(), name: "New Private Window".into(), exec: "firefox --private-window %u".into() },
    ];
    let mut btop = entry("btop.desktop", "btop++", "btop");
    btop.terminal = true;
    Catalog { apps: vec![firefox, btop], commands: vec!["htop".into(), "nvim".into()] }
}

fn launcher() -> Launcher {
    let w = |selector: &str| Toplevel {
        selector: selector.into(),
        class: "firefox".into(),
        title: "t".into(),
        workspace: "1".into(),
        focused: false,
        pid: None,
    };
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![w("address:0x583d9c60da90"), w("id:12")], History::empty(200), NOW);
    l.set_catalog(catalog());
    l
}

/// A directory of executable stubs (never run: the executor is fake);
/// removed when the returned guard drops, so a test run leaves nothing
/// in /tmp (unlike a plain `std::env::temp_dir()` join with no cleanup).
fn stubs(name: &str, programs: &[&str]) -> TempDir {
    use std::os::unix::fs::PermissionsExt;
    let d = TempDir::new(&format!("run-{name}"));
    for p in programs {
        std::fs::write(d.join(p), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(d.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    d
}

/// The `$PATH` of these tests: every program they may launch. `name`
/// disambiguates the temporary directory from other tests running in
/// the same process (shared `name`s would race on the same path).
fn bin(name: &str) -> TempDir {
    stubs(name, &["firefox", "foot", "nautilus", "htop", "nvim", "sh"])
}

fn ctx<'a>(exec: &'a FakeExecutor, spawner: Spawner, history: Option<&'a Path>, path_dirs: &'a [PathBuf]) -> Launch<'a> {
    Launch::new(RunContext { exec, spawner, path_dirs }, history)
}

fn app(index: usize, action: Option<usize>) -> Activation {
    Activation::App { index, action }
}

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

#[test]
fn argv_builders() {
    let template = v(&["alpheus-wm", "focus-window", "{window}"]);
    assert_eq!(
        focus_argv(&Argv::new(template.clone()).unwrap(), "address:0x583d9c60da90").unwrap().as_slice(),
        v(&["alpheus-wm", "focus-window", "address:0x583d9c60da90"])
    );
    assert_eq!(focus_argv(&Argv::new(template).unwrap(), "id:12").unwrap().as_slice(), v(&["alpheus-wm", "focus-window", "id:12"]));
    assert_eq!(
        focus_argv(&Argv::fixed(&["my-focus", "--id={window}"]), "x{window}").unwrap().as_slice(),
        v(&["my-focus", "--id=x{window}"]),
        "single pass"
    );
    assert_eq!(
        shell_argv("ls -la | wc -l", None).unwrap().as_slice(),
        v(&["sh", "-c", "--", "ls -la | wc -l"]),
        "one argument, the shell parses it"
    );
    assert_eq!(shell_argv("htop", Some(&Argv::fixed(&["foot", "-e"]))).unwrap().as_slice(), v(&["foot", "-e", "sh", "-c", "--", "htop"]));
    assert_eq!(
        shell_argv("-v foo", None).unwrap().as_slice(),
        v(&["sh", "-c", "--", "-v foo"]),
        "typed text starting with - is not read by sh as an option"
    );
}

#[test]
fn app_argv_main_action_terminal_and_field_codes() {
    let c = catalog();
    let term = Argv::fixed(&["foot", "-e"]);
    assert_eq!(app_argv(&c.apps[0], None, &term), Ok(Argv::fixed(&["firefox"])), "%u removed: no file passed");
    assert_eq!(app_argv(&c.apps[0], Some(1), &term), Ok(Argv::fixed(&["firefox", "--private-window"])));
    assert!(app_argv(&c.apps[0], Some(5), &term).unwrap_err().contains("Firefox"), "an action that is not there");
    assert_eq!(app_argv(&c.apps[1], None, &term), Ok(Argv::fixed(&["foot", "-e", "btop"])), "Terminal=true");
    let mut e = entry("my.desktop", "My App", "my-app --name %c --file %k %i");
    e.icon = Some("my-icon".into());
    assert_eq!(
        app_argv(&e, None, &term),
        Ok(Argv::fixed(&["my-app", "--name", "My App", "--file", "/usr/share/applications/my.desktop", "--icon", "my-icon"]))
    );
    e.icon = None;
    assert_eq!(
        app_argv(&e, None, &term),
        Ok(Argv::fixed(&["my-app", "--name", "My App", "--file", "/usr/share/applications/my.desktop"])),
        "%i without an icon: removed"
    );
    let bad = entry("bad.desktop", "Bad", "bad %z");
    assert!(app_argv(&bad, None, &term).unwrap_err().contains("Bad"));
}

#[test]
fn an_app_starts_in_its_scope_or_detached() {
    let bin = bin("app-starts");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok(&format!("{SCOPE} firefox"), "");
    let mut l = launcher();
    assert_eq!(perform(&mut l, app(0, None), &ctx(&f, Spawner::SystemdScope, None, &dirs)), Ok(Done::Close));
    let f2 = FakeExecutor::new();
    f2.ok("firefox --new-window", "");
    assert_eq!(perform(&mut l, app(0, Some(0)), &ctx(&f2, Spawner::Detached, None, &dirs)), Ok(Done::Close));
    assert_eq!((f.calls(), f2.calls()), (vec![format!("{SCOPE} firefox")], vec!["firefox --new-window".to_string()]));
    let f3 = FakeExecutor::new();
    f3.ok(&format!("{SCOPE} foot -e btop"), "");
    assert_eq!(perform(&mut l, app(1, None), &ctx(&f3, Spawner::SystemdScope, None, &dirs)), Ok(Done::Close), "Terminal=true");
}

#[test]
fn without_systemd_run_the_app_is_retried_detached() {
    let bin = bin("without-systemd-run");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new(); // systemd-run not programmed: NotFound
    f.ok("firefox", "");
    let mut l = launcher();
    assert_eq!(perform(&mut l, app(0, None), &ctx(&f, Spawner::SystemdScope, None, &dirs)), Ok(Done::Close));
    assert_eq!(f.calls(), [format!("{SCOPE} firefox"), "firefox".to_string()]);
}

#[test]
fn a_systemd_run_failure_other_than_not_found_names_systemd_run() {
    let bin = bin("systemd-run-failure");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.respond(&format!("{SCOPE} firefox"), Err(ExecError::Io("permission denied".into())));
    let mut l = launcher();
    assert_eq!(
        perform(&mut l, app(0, None), &ctx(&f, Spawner::SystemdScope, None, &dirs)),
        Err("systemd-run: permission denied".to_string()),
        "systemd-run itself failed, not firefox"
    );
}

#[test]
fn a_spawn_failure_is_an_error_message_and_nothing_is_recorded() {
    let d = TempDir::new("run-failure-state");
    let h = d.join("launcher-history");
    let bin = bin("failure");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new(); // firefox not programmed: NotFound
    let mut l = launcher();
    let r = perform(&mut l, app(0, None), &ctx(&f, Spawner::Detached, Some(&h), &dirs));
    assert_eq!(r, Err("firefox: program not found".to_string()));
    assert_eq!(l.message, None, "the caller shows it, not perform");
    assert!(!h.exists() && l.history.entries().is_empty(), "a failed launch is not a use");
    f.respond("firefox", Err(ExecError::Io("permission denied".into())));
    assert_eq!(perform(&mut l, app(0, None), &ctx(&f, Spawner::Detached, None, &dirs)), Err("firefox: permission denied".to_string()));
}

#[test]
fn a_missing_program_is_reported_before_systemd_run() {
    let d = TempDir::new("run-missing");
    let h = d.join("launcher-history");
    let missing_bin = stubs("missing-bin", &["htop"]);
    let only_htop = [missing_bin.to_path_buf()];
    let f = FakeExecutor::new();
    for c in ["firefox", "foot -e btop", "foot --hold -e htop", "/opt/none/abs", "sh -c -- ls"] {
        f.ok(&format!("{SCOPE} {c}"), ""); // systemd-run itself would start: the failure would come later, unseen
    }
    let c = Launch::new(RunContext { exec: &f, spawner: Spawner::SystemdScope, path_dirs: &only_htop }, Some(&h));
    let mut l = launcher();
    assert_eq!(perform(&mut l, app(0, None), &c), Err("firefox: program not found".to_string()));
    assert_eq!(perform(&mut l, app(1, None), &c), Err("foot: program not found".to_string()), "Terminal=true: the terminal");
    let to_terminal = Activation::Command { index: 0, terminal: true };
    assert_eq!(perform(&mut l, to_terminal, &c), Err("foot: program not found".to_string()));
    let shell = Activation::Shell { text: "ls".into(), terminal: false };
    assert_eq!(perform(&mut l, shell, &c), Err("sh: program not found".to_string()));
    l.set_catalog(Catalog { apps: vec![entry("abs.desktop", "Abs", "/opt/none/abs")], commands: vec![] });
    assert_eq!(perform(&mut l, app(0, None), &c), Err("/opt/none/abs: program not found".to_string()), "an absolute path");
    assert!(f.calls().is_empty(), "nothing started: {:?}", f.calls());
    assert!(!h.exists() && l.history.entries().is_empty(), "nothing recorded");
}

#[test]
fn windows_are_focused_through_the_template_never_in_a_scope() {
    let bin = bin("windows-focus");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok("alpheus-wm focus-window address:0x583d9c60da90", "");
    f.ok("alpheus-wm focus-window id:12", "");
    let d = TempDir::new("run-focus");
    let h = d.join("launcher-history");
    let mut l = launcher();
    for i in [0, 1] {
        assert_eq!(perform(&mut l, Activation::Window(i), &ctx(&f, Spawner::SystemdScope, Some(&h), &dirs)), Ok(Done::Close));
    }
    assert_eq!(f.calls(), ["alpheus-wm focus-window address:0x583d9c60da90", "alpheus-wm focus-window id:12"]);
    assert!(!h.exists(), "windows are never recorded");
    let f = FakeExecutor::new();
    assert_eq!(
        perform(&mut l, Activation::Window(0), &ctx(&f, Spawner::Detached, None, &dirs)),
        Err("alpheus-wm: program not found".to_string())
    );
}

#[test]
fn commands_and_the_shell() {
    let bin = bin("commands");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    for c in ["htop", "foot --hold -e htop", "sh -c -- htop -d 5", "foot --hold -e sh -c -- htop -d 5"] {
        f.ok(&format!("{SCOPE} {c}"), "");
    }
    let d = TempDir::new("run-commands-state");
    let h = d.join("launcher-history");
    let mut l = launcher();
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &dirs);
    // terminal: true held the running command open on screen (Enter); false: detached, no
    // terminal at all (Ctrl+Enter) — 2026-10-05.
    assert_eq!(perform(&mut l, Activation::Command { index: 0, terminal: false }, &c), Ok(Done::Close));
    assert_eq!(perform(&mut l, Activation::Command { index: 0, terminal: true }, &c), Ok(Done::Close));
    assert_eq!(perform(&mut l, Activation::Shell { text: "htop -d 5".into(), terminal: false }, &c), Ok(Done::Close));
    assert_eq!(perform(&mut l, Activation::Shell { text: "htop -d 5".into(), terminal: true }, &c), Ok(Done::Close));
    assert_eq!(
        f.calls(),
        [
            format!("{SCOPE} htop"),
            format!("{SCOPE} foot --hold -e htop"),
            format!("{SCOPE} sh -c -- htop -d 5"),
            format!("{SCOPE} foot --hold -e sh -c -- htop -d 5")
        ],
        "a $PATH command held in the terminal: its name as argv, never sh -c"
    );
    let text = std::fs::read_to_string(&h).unwrap();
    assert!(text.contains("\t2\tcmd:htop\n"), "{text:?}");
    assert!(!text.contains("-d 5"), "typed text never reaches the history: {text:?}");
    assert_eq!(text.lines().count(), 1);
}

#[test]
fn script_mode_replies_without_running_anything() {
    let f = FakeExecutor::new();
    let mut l = Launcher::for_script(LauncherConfig::default(), None, v(&["a"]));
    assert_eq!(
        perform(&mut l, Activation::Choose { text: "a".into(), line: Some(0) }, &ctx(&f, Spawner::SystemdScope, None, &[])),
        Ok(Done::Reply(Reply::Chosen("a".into())))
    );
    assert!(f.calls().is_empty());
}

/// `--index` answers the position (None for typed text), `--password` the text as typed; a
/// script menu never writes the history, whatever its flags.
#[test]
fn script_mode_answers_the_index_or_the_text_and_never_records() {
    let f = FakeExecutor::new();
    let d = TempDir::new("run-script-history");
    let h = d.join("launcher-history");
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &[]);
    let index = DmenuFlags { index: true, password: false, visible: None, columns: false };
    let mut l = Launcher::for_dmenu(LauncherConfig::default(), None, v(&["a", "b"]), index);
    assert_eq!(perform(&mut l, Activation::Choose { text: "b".into(), line: Some(1) }, &c), Ok(Done::Reply(Reply::Index(Some(1)))));
    assert_eq!(perform(&mut l, Activation::Choose { text: "zz".into(), line: None }, &c), Ok(Done::Reply(Reply::Index(None))));
    let password = DmenuFlags { index: false, password: true, visible: None, columns: false };
    let mut l = Launcher::for_dmenu(LauncherConfig::default(), None, vec![], password);
    let typed = Activation::Choose { text: " hunter 2".into(), line: None };
    assert_eq!(perform(&mut l, typed, &c), Ok(Done::Reply(Reply::Chosen(" hunter 2".into()))));
    assert!(!h.exists(), "nothing recorded");
    assert!(f.calls().is_empty());
}

#[test]
fn apps_and_their_actions_are_recorded_under_the_app() {
    let bin = bin("history");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok("firefox", "");
    f.ok("firefox --private-window", "");
    let d = TempDir::new("run-history-state");
    let h = d.join("state/launcher-history");
    let mut l = launcher();
    let c = ctx(&f, Spawner::Detached, Some(&h), &dirs);
    perform(&mut l, app(0, None), &c).unwrap();
    perform(&mut l, app(0, Some(1)), &c).unwrap();
    assert_eq!(std::fs::read_to_string(&h).unwrap(), format!("{NOW}\t2\tapp:org.mozilla.firefox.desktop\n"));
    let mut off = launcher();
    perform(&mut off, app(0, None), &ctx(&f, Spawner::Detached, None, &dirs)).unwrap();
    assert!(off.history.entries().is_empty(), "no history path: nothing recorded");
}

#[test]
fn a_history_save_error_does_not_fail_the_launch() {
    let bin = bin("save-error");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok("firefox", "");
    let d = TempDir::new("run-save-error-state");
    std::fs::write(d.join("file"), "").unwrap();
    let h = d.join("file/launcher-history"); // a file where a directory should be
    let mut l = launcher();
    assert_eq!(perform(&mut l, app(0, None), &ctx(&f, Spawner::Detached, Some(&h), &dirs)), Ok(Done::Close));
}

#[test]
fn a_stale_index_is_refused_without_running_anything() {
    let f = FakeExecutor::new();
    let mut l = launcher();
    let c = ctx(&f, Spawner::Detached, None, &[]);
    for a in [app(9, None), Activation::Command { index: 9, terminal: false }, Activation::Window(9)] {
        assert!(perform(&mut l, a, &c).unwrap_err().contains("list changed"));
    }
    assert!(f.calls().is_empty());
}

fn entries_launcher() -> Launcher {
    let mut l = launcher();
    let source = SourceConfig {
        name: "Outils".into(),
        list: Argv::fixed(&["my-menu", "--list"]),
        run: Argv::fixed(&["my-menu", "--run", "{line}"]),
    };
    l.set_entries(Entries { sources: vec![source], items: vec![SourceEntry::new(0, "Captures · Screenshot zone")] });
    l
}

#[test]
fn a_source_entry_runs_its_run_in_its_scope_and_is_remembered_by_line() {
    let d = TempDir::new("run-source-state");
    let h = d.join("launcher-history");
    let bin = stubs("source", &["my-menu"]);
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok(&format!("{SCOPE} my-menu --run Captures · Screenshot zone"), "");
    let mut l = entries_launcher();
    let r = perform(&mut l, Activation::Entry(0), &ctx(&f, Spawner::SystemdScope, Some(&h), &dirs));
    assert_eq!(r, Ok(Done::Close));
    assert_eq!(f.calls(), [format!("{SCOPE} my-menu --run Captures · Screenshot zone")]);
    let saved = std::fs::read_to_string(&h).unwrap();
    assert!(saved.lines().any(|x| x.ends_with("\tsource:Outils:Captures · Screenshot zone")), "{saved}");
}

#[test]
fn a_source_entry_whose_program_is_missing_says_so_and_records_nothing() {
    let d = TempDir::new("run-source-missing");
    let h = d.join("launcher-history");
    let bin = bin("source-missing");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    let mut l = entries_launcher();
    let r = perform(&mut l, Activation::Entry(0), &ctx(&f, Spawner::Detached, Some(&h), &dirs));
    assert_eq!(r, Err("my-menu: program not found".to_string()));
    assert!(f.calls().is_empty() && !h.exists(), "nothing ran, nothing recorded");
    let r = perform(&mut l, Activation::Entry(5), &ctx(&f, Spawner::Detached, Some(&h), &dirs));
    assert_eq!(r, Err("the list changed: try again".to_string()));
}

#[test]
fn copy_hands_the_text_on_stdin_never_on_argv() {
    let bin = stubs("copy-stdin", &["wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    let mut l = launcher();
    assert_eq!(
        perform(&mut l, Activation::Copy { text: "4".into(), record: None }, &ctx(&fake, Spawner::SystemdScope, None, &dirs)),
        Ok(Done::Close)
    );
    assert_eq!(fake.calls(), ["wl-copy"], "no scope, no argument");
    assert_eq!(fake.inputs(), [("wl-copy".to_string(), b"4".to_vec())]);
}

#[test]
fn copy_runs_the_configured_command_with_its_arguments() {
    let bin = stubs("copy-args", &["xclip"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("xclip -sel c", "");
    let config = LauncherConfig { copy: Some(Argv::fixed(&["xclip", "-sel", "c"])), ..LauncherConfig::default() };
    let mut l = Launcher::for_calc(config);
    assert_eq!(
        perform(&mut l, Activation::Copy { text: "2+2 = 4".into(), record: None }, &ctx(&fake, Spawner::Detached, None, &dirs)),
        Ok(Done::Close)
    );
    assert_eq!(fake.calls(), ["xclip -sel c"]);
    assert_eq!(fake.inputs(), [("xclip -sel c".to_string(), b"2+2 = 4".to_vec())]);
}

#[test]
fn copy_with_a_missing_program_stays_open() {
    let bin = stubs("copy-missing", &[]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    let mut l = launcher();
    assert_eq!(
        perform(&mut l, Activation::Copy { text: "4".into(), record: None }, &ctx(&fake, Spawner::Detached, None, &dirs)),
        Err("wl-copy: program not found".to_string())
    );
    assert!(fake.calls().is_empty());
}

#[test]
fn copy_with_a_failing_program_says_so() {
    let bin = stubs("copy-fails", &["wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new(); // no response: the fake answers NotFound
    let mut l = launcher();
    assert_eq!(
        perform(&mut l, Activation::Copy { text: "4".into(), record: None }, &ctx(&fake, Spawner::Detached, None, &dirs)),
        Err("wl-copy: program not found".to_string())
    );
}

#[test]
fn open_appends_the_url_and_runs_in_a_scope() {
    let bin = stubs("open-url", &["xdg-open"]);
    let dirs = [bin.to_path_buf()];
    let history = TempDir::new("run-open-history");
    let path = history.join("history");
    let url = "https://duckduckgo.com/?q=rust%20ratatui";
    let fake = FakeExecutor::new();
    fake.ok(&format!("{SCOPE} xdg-open {url}"), "");
    let mut l = launcher();
    let done = perform(&mut l, Activation::Open { url: url.into() }, &ctx(&fake, Spawner::SystemdScope, Some(&path), &dirs));
    assert_eq!(done, Ok(Done::Close));
    assert_eq!(fake.calls(), [format!("{SCOPE} xdg-open {url}")]);
    assert!(!path.exists(), "never recorded");
}

#[test]
fn open_missing_says_the_program_only() {
    let bin = stubs("open-missing", &[]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    let mut l = launcher();
    let r = perform(&mut l, Activation::Open { url: "https://x/?q=secret".into() }, &ctx(&fake, Spawner::SystemdScope, None, &dirs));
    assert_eq!(r, Err("xdg-open: program not found".to_string()));
    assert!(fake.calls().is_empty());
}

#[test]
fn a_picked_symbol_is_recorded_by_its_symbol_only() {
    let bin = stubs("copy-symbol", &["wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    let h = TempDir::new("run-symbol-history").join("history");
    let mut l = launcher();
    typed_emoji(&mut l);
    let pick = |l: &mut Launcher, key| match l.key(key) {
        crate::state::outcome::Outcome::Activate(a) => a,
        other => panic!("{other:?}"),
    };
    let enter = pick(&mut l, alpheus_surface::keys::key::Key::Enter);
    assert_eq!(enter, Activation::Copy { text: "\u{1f600}".into(), record: Some("sym:\u{1f600}".into()) });
    assert_eq!(perform(&mut l, enter, &ctx(&fake, Spawner::Detached, Some(&h), &dirs)), Ok(Done::Close));
    assert_eq!(fake.inputs(), [("wl-copy".to_string(), "\u{1f600}".as_bytes().to_vec())]);
    let text = std::fs::read_to_string(&h).unwrap();
    assert_eq!(text, format!("{NOW}\t1\tsym:\u{1f600}\n"), "the symbol alone");
    assert!(!text.contains("grinning") && !text.contains("face"), "never the query or the name");
    // Ctrl+Enter copies the name and records the same id.
    let name = pick(&mut l, alpheus_surface::keys::key::Key::CtrlEnter);
    assert_eq!(perform(&mut l, name, &ctx(&fake, Spawner::Detached, Some(&h), &dirs)), Ok(Done::Close));
    assert_eq!(fake.inputs()[1].1, b"grinning face");
    assert_eq!(std::fs::read_to_string(&h).unwrap(), format!("{NOW}\t2\tsym:\u{1f600}\n"));
}

#[test]
fn the_calculator_answer_is_never_recorded() {
    let bin = stubs("copy-calc-history", &["wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    let h = TempDir::new("run-calc-history").join("history");
    let mut l = launcher();
    let copy = Activation::Copy { text: "4".into(), record: None };
    assert_eq!(perform(&mut l, copy, &ctx(&fake, Spawner::Detached, Some(&h), &dirs)), Ok(Done::Close));
    assert!(!h.exists(), "no history file written");
}

/// A launcher in `:` mode over `config`, the query typed.
fn symbols_launcher(config: LauncherConfig, query: &str) -> Launcher {
    let mut l = Launcher::for_apps(config, Vec::new(), History::empty(200), NOW);
    for c in format!(":{query}").chars() {
        l.key(alpheus_surface::keys::key::Key::Char(c));
    }
    l
}

fn activation(l: &mut Launcher, key: alpheus_surface::keys::key::Key) -> Activation {
    match l.key(key) {
        crate::state::outcome::Outcome::Activate(a) => a,
        other => panic!("{other:?}"),
    }
}

fn typing() -> LauncherConfig {
    LauncherConfig { type_argv: Some(Argv::fixed(&["wtype", "-"])), ..LauncherConfig::default() }
}

#[test]
fn shift_enter_types_with_type_set() {
    let bin = stubs("type-set", &["wtype", "wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("wtype -", "");
    let h = TempDir::new("run-type-history").join("history");
    let mut l = symbols_launcher(typing(), "euro sign");
    let a = activation(&mut l, alpheus_surface::keys::key::Key::ShiftEnter);
    assert_eq!(a, Activation::Type { text: "\u{20ac}".into(), record: "sym:\u{20ac}".into() });
    let done = perform(&mut l, a, &ctx(&fake, Spawner::Detached, Some(&h), &dirs));
    let record = "sym:\u{20ac}".to_string();
    assert_eq!(done, Ok(Done::Type { argv: Argv::fixed(&["wtype", "-"]), text: "\u{20ac}".into(), record: record.clone() }));
    assert!(fake.calls().is_empty(), "perform spawns nothing: the box closes first");
    assert!(!h.exists(), "nothing is recorded before the command started");
    let at = Some((h.as_path(), 200, NOW));
    type_recorded(&fake, (&Argv::fixed(&["wtype", "-"]), "\u{20ac}", &record), at);
    assert_eq!(fake.calls(), ["wtype -"]);
    assert_eq!(fake.inputs(), [("wtype -".to_string(), "\u{20ac}".as_bytes().to_vec())]);
    assert_eq!(std::fs::read_to_string(&h).unwrap(), format!("{NOW}\t1\tsym:\u{20ac}\n"));
}

#[test]
fn a_failed_type_leaves_no_history_entry() {
    let fake = FakeExecutor::new();
    let h = TempDir::new("run-type-failed").join("history");
    let at = Some((h.as_path(), 200, NOW));
    type_recorded(&fake, (&Argv::fixed(&["wtype", "-"]), "\u{20ac}", "sym:\u{20ac}"), at);
    assert_eq!(fake.calls(), ["wtype -"], "it was tried");
    assert!(!h.exists(), "a failed typing is not remembered");
}

#[test]
fn shift_enter_without_type_copies() {
    let mut l = symbols_launcher(LauncherConfig::default(), "euro sign");
    let enter = activation(&mut l, alpheus_surface::keys::key::Key::Enter);
    assert_eq!(activation(&mut l, alpheus_surface::keys::key::Key::ShiftEnter), enter);
    assert!(matches!(enter, Activation::Copy { .. }));
}

#[test]
fn ctrl_c_on_a_symbol_row_copies_as_enter_does() {
    let mut l = symbols_launcher(typing(), "euro sign");
    let enter = activation(&mut l, alpheus_surface::keys::key::Key::Enter);
    assert_eq!(activation(&mut l, alpheus_surface::keys::key::Key::CtrlC), enter);
}

#[test]
fn copy_empty_copies_nothing_from_a_symbol_row() {
    let mut l = symbols_launcher(LauncherConfig { copy: None, ..LauncherConfig::default() }, "euro sign");
    for k in [
        alpheus_surface::keys::key::Key::Enter,
        alpheus_surface::keys::key::Key::CtrlC,
        alpheus_surface::keys::key::Key::CtrlEnter,
        alpheus_surface::keys::key::Key::ShiftEnter,
    ] {
        assert_eq!(l.key(k), crate::state::outcome::Outcome::Nothing, "{k:?}");
    }
}

#[test]
fn type_with_a_missing_program_says_so_and_stays_open() {
    let bin = stubs("type-missing", &["wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    let h = TempDir::new("run-type-missing-history").join("history");
    let mut l = symbols_launcher(typing(), "euro sign");
    let a = activation(&mut l, alpheus_surface::keys::key::Key::ShiftEnter);
    assert_eq!(perform(&mut l, a, &ctx(&fake, Spawner::Detached, Some(&h), &dirs)), Err("wtype: program not found".to_string()));
    assert!(fake.calls().is_empty());
    assert!(!h.exists(), "nothing recorded");
}

#[test]
fn the_history_keeps_the_neutral_form() {
    use alpheus_config::launcher::skin_tone::SkinTone;
    let bin = stubs("tone-history", &["wl-copy"]);
    let dirs = [bin.to_path_buf()];
    let fake = FakeExecutor::new();
    fake.ok("wl-copy", "");
    let h = TempDir::new("run-tone-state").join("history");
    let mut l = symbols_launcher(LauncherConfig { skin_tone: SkinTone::Medium, ..LauncherConfig::default() }, "thumbs up");
    let a = activation(&mut l, alpheus_surface::keys::key::Key::Enter);
    assert_eq!(a, Activation::Copy { text: "\u{1f44d}\u{1f3fd}".into(), record: Some("sym:\u{1f44d}".into()) });
    assert_eq!(perform(&mut l, a, &ctx(&fake, Spawner::Detached, Some(&h), &dirs)), Ok(Done::Close));
    assert_eq!(fake.inputs(), [("wl-copy".to_string(), "\u{1f44d}\u{1f3fd}".as_bytes().to_vec())]);
    assert_eq!(std::fs::read_to_string(&h).unwrap(), format!("{NOW}\t1\tsym:\u{1f44d}\n"), "the neutral symbol");
    // The shown name never takes a tone.
    let name = activation(&mut l, alpheus_surface::keys::key::Key::CtrlEnter);
    assert_eq!(name, Activation::Copy { text: "thumbs up".into(), record: Some("sym:\u{1f44d}".into()) });
}

#[test]
fn a_french_match_takes_the_tone_too() {
    use alpheus_config::launcher::skin_tone::SkinTone;
    let mut l = symbols_launcher(LauncherConfig { skin_tone: SkinTone::Dark, ..LauncherConfig::default() }, "pouce leve");
    let a = activation(&mut l, alpheus_surface::keys::key::Key::Enter);
    assert_eq!(a, Activation::Copy { text: "\u{1f44d}\u{1f3ff}".into(), record: Some("sym:\u{1f44d}".into()) });
}

fn typed_emoji(l: &mut Launcher) {
    for c in ":grinning face".chars() {
        l.key(alpheus_surface::keys::key::Key::Char(c));
    }
}

#[test]
fn the_dollar_text_never_reaches_history_or_log() {
    let bin = bin("dollar");
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    for c in ["sh -c -- ls -la $HOME", "foot --hold -e sh -c -- ls -la $HOME"] {
        f.ok(&format!("{SCOPE} {c}"), "");
    }
    let d = TempDir::new("run-dollar-state");
    let h = d.join("launcher-history");
    let mut l = launcher();
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &dirs);
    let text = "ls -la $HOME".to_string();
    assert_eq!(perform(&mut l, Activation::Shell { text: text.clone(), terminal: false }, &c), Ok(Done::Close));
    assert_eq!(perform(&mut l, Activation::Shell { text, terminal: true }, &c), Ok(Done::Close));
    assert_eq!(f.calls(), [format!("{SCOPE} sh -c -- ls -la $HOME"), format!("{SCOPE} foot --hold -e sh -c -- ls -la $HOME")]);
    assert!(!h.exists(), "the typed text is never recorded");
}

// -- The Tools menu's entries --

fn tools_launcher(text: &str) -> Launcher {
    use crate::tools::catalog::Catalog as ToolsCatalog;
    use crate::tools::catalog::context::Context;
    let config = LauncherConfig::from_text(text).unwrap();
    let catalog = ToolsCatalog::build(&config.tools, &Context { quick: true, ..Context::default() }, &mut |_| {});
    Launcher::for_tools(config, catalog, History::empty(200), NOW)
}

fn tool_entry(l: &Launcher, name: &str) -> usize {
    l.tools().unwrap().catalog.entries.iter().position(|e| e.name == name).unwrap()
}

fn user(entry: usize, choice: Option<&str>) -> Activation {
    Activation::Tool(ToolAction::User { entry, choice: choice.map(String::from), text: None })
}

const TOOLS: &str = r#"
[[tools.category]]
name = "Nix"
[[tools.entry]]
name = "Update"
category = "Nix"
run = ["atool", "update", "--all"]
[[tools.entry]]
name = "Hold"
run = ["atool", "hold"]
hold = true
[[tools.entry]]
name = "Term"
run = ["atool", "term"]
terminal = true
[[tools.entry]]
name = "Gen"
category = "Nix"
run = ["atool", "{choice}", "--"]
choices = ["50%", "a b", "it's", "{choice}", "-rf", "--flag=\"x\""]
[[tools.entry]]
name = "Pick"
run = ["atool", "pick", "{choice}"]
choices_cmd = ["lines"]
"#;

#[test]
fn tool_argv_keeps_the_choice_whole() {
    let config = LauncherConfig::from_text(TOOLS).unwrap();
    let e = |i: usize| &config.tools.entries[i];
    assert_eq!(
        tool_argv(e(0), None, None, &Argv::fixed(&["foot", "-e"]), &Argv::fixed(&["foot", "--hold", "-e"])),
        Ok(Argv::fixed(&["atool", "update", "--all"]))
    );
    assert_eq!(
        tool_argv(e(1), None, None, &Argv::fixed(&["foot", "-e"]), &Argv::fixed(&["foot", "--hold", "-e"])),
        Ok(Argv::fixed(&["foot", "--hold", "-e", "atool", "hold"])),
        "hold: terminal_hold"
    );
    assert_eq!(
        tool_argv(e(2), None, None, &Argv::fixed(&["foot", "-e"]), &Argv::fixed(&["foot", "--hold", "-e"])),
        Ok(Argv::fixed(&["foot", "-e", "atool", "term"])),
        "terminal: the plain one"
    );
    for choice in ["50%", "a b", "it's", "{choice}", "-rf", "--flag=\"x\"", "x;rm -rf ~", "$(id)", "two\tcells"] {
        assert_eq!(
            tool_argv(e(3), Some(choice), None, &Argv::fixed(&["unused"]), &Argv::fixed(&["unused"])).unwrap().as_slice(),
            ["atool".to_string(), choice.to_string(), "--".to_string()],
            "{choice:?} stays one argument, replaced as it is"
        );
    }
    // A terminal in front never splits it either.
    let held = tool_argv(e(4), Some("a b"), None, &Argv::fixed(&["foot", "-e"]), &Argv::fixed(&["foot", "--hold", "-e"])).unwrap();
    assert_eq!(held.as_slice(), v(&["atool", "pick", "a b"]));
}

#[test]
fn perform_runs_through_the_scope_and_records() {
    let d = TempDir::new("run-tools");
    let h = d.join("launcher-history");
    let bin = stubs("tools", &["atool", "foot"]);
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok(&format!("{SCOPE} atool update --all"), "");
    f.ok(&format!("{SCOPE} atool 50% --"), "");
    f.ok(&format!("{SCOPE} foot --hold -e atool hold"), "");
    f.ok(&format!("{SCOPE} atool pick a b"), "");
    let mut l = tools_launcher(TOOLS);
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &dirs);
    let at = |l: &Launcher, n: &str| tool_entry(l, n);
    let (update, generation, hold, pick) = (at(&l, "Update"), at(&l, "Gen"), at(&l, "Hold"), at(&l, "Pick"));
    assert_eq!(perform(&mut l, user(update, None), &c), Ok(Done::Close));
    assert_eq!(perform(&mut l, user(generation, Some("50%")), &c), Ok(Done::Close));
    assert_eq!(perform(&mut l, user(hold, None), &c), Ok(Done::Close));
    // A line read at drill-in is run whole but never kept.
    assert_eq!(perform(&mut l, user(pick, Some("a b")), &c), Ok(Done::Close));
    assert_eq!(
        f.calls(),
        [
            format!("{SCOPE} atool update --all"),
            format!("{SCOPE} atool 50% --"),
            format!("{SCOPE} foot --hold -e atool hold"),
            format!("{SCOPE} atool pick a b"),
        ]
    );
    let ids: Vec<&str> = l.history.entries().iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["tool:user:Nix/Update", "tool:user:Nix/Gen/50%", "tool:user:/Hold"], "no dynamic line, no typed text");
    // A built-in is recorded and handed back for the glue.
    let notes = BUILTINS.iter().position(|b| b.id == "notes").unwrap();
    assert_eq!(
        perform(&mut l, Activation::Tool(ToolAction::Builtin { index: notes, choice: None, text: None }), &c),
        Ok(Done::Builtin(notes))
    );
    assert!(l.history.entries().iter().any(|u| u.id == "tool:builtin:notes"));
    assert!(std::fs::read_to_string(&h).unwrap().contains("tool:builtin:notes"), "saved");
    assert_eq!(f.calls().len(), 4, "a built-in runs nothing here");
    // A built-in's choice is handed back whole, and recorded under the built-in only.
    let shutdown = BUILTINS.iter().position(|b| b.id == "shutdown").unwrap();
    let a = Activation::Tool(ToolAction::Builtin { index: shutdown, choice: Some("1 h 30".into()), text: None });
    assert_eq!(perform(&mut l, a, &c), Ok(Done::BuiltinChoice(shutdown, "1 h 30".into())));
    assert!(l.history.entries().iter().any(|u| u.id == "tool:builtin:shutdown"));
    assert!(l.history.entries().iter().all(|u| !u.id.contains("1 h")), "the duration is never kept");
    assert_eq!(f.calls().len(), 4, "and runs nothing here");
}

#[test]
fn a_missing_program_is_said_and_the_box_stays() {
    let d = TempDir::new("run-tools-missing");
    let h = d.join("launcher-history");
    let bin = stubs("tools-missing", &["foot"]);
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    let mut l = tools_launcher(TOOLS);
    let (update, hold) = (tool_entry(&l, "Update"), tool_entry(&l, "Hold"));
    let r = perform(&mut l, user(update, None), &ctx(&f, Spawner::SystemdScope, Some(&h), &dirs));
    assert_eq!(r, Err("atool: program not found".to_string()));
    assert!(f.calls().is_empty() && l.history.entries().is_empty() && !h.exists(), "nothing ran, nothing recorded");
    // The terminal's program is the one looked up when it wraps.
    let bin = stubs("tools-missing-terminal", &["atool"]);
    let dirs = [bin.to_path_buf()];
    let r = perform(&mut l, user(hold, None), &ctx(&f, Spawner::SystemdScope, None, &dirs));
    assert_eq!(r, Err("foot: program not found".to_string()));
    // An entry that went with a reloaded catalog is "gone", never a panic.
    assert!(perform(&mut l, user(99, None), &ctx(&f, Spawner::Detached, None, &dirs)).is_err());
}

// -- The typed text (`ask`) --

const ASKS: &str = r#"
[[tools.entry]]
name = "Scan"
run = ["atool", "scan", "{text}"]
ask = "Target"
[[tools.entry]]
name = "Pick"
run = ["atool", "{choice}", "--", "{text}"]
choices = ["quick", "full"]
ask = "Target"
hold = true
"#;

#[test]
fn the_typed_text_is_one_whole_argv_element() {
    let config = LauncherConfig::from_text(ASKS).unwrap();
    let e = |i: usize| &config.tools.entries[i];
    for text in ["a b; rm -rf /", "$(id)", "`id`", "-rf", "{text}", "{choice}", "it's \"x\"", "two\tcells", "x && y | z", "50%"] {
        assert_eq!(
            tool_argv(e(0), None, Some(text), &Argv::fixed(&["unused"]), &Argv::fixed(&["unused"])).unwrap().as_slice(),
            ["atool".to_string(), "scan".to_string(), text.to_string()],
            "{text:?} stays one argument, as typed"
        );
    }
    // Beside a choice, behind a terminal: still one element each, and no shell is put in front.
    let held =
        tool_argv(e(1), Some("full"), Some("a b; c"), &Argv::fixed(&["foot", "-e"]), &Argv::fixed(&["foot", "--hold", "-e"])).unwrap();
    assert_eq!(held.as_slice(), v(&["foot", "--hold", "-e", "atool", "full", "--", "a b; c"]));
    // Through the executor: the one call the fake sees is the entry's program, not a shell.
    let bin = stubs("ask-whole", &["atool"]);
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok(&format!("{SCOPE} atool scan a b; rm -rf /"), "");
    let mut l = tools_launcher(ASKS);
    let scan = tool_entry(&l, "Scan");
    let a = Activation::Tool(ToolAction::User { entry: scan, choice: None, text: Some("a b; rm -rf /".into()) });
    assert_eq!(perform(&mut l, a, &ctx(&f, Spawner::SystemdScope, None, &dirs)), Ok(Done::Close));
    assert_eq!(f.calls(), [format!("{SCOPE} atool scan a b; rm -rf /")]);
    assert!(!f.calls().iter().any(|c| c.contains(" sh ")), "no shell in between");
}

#[test]
fn text_is_never_recorded_in_history_nor_shown_by_debug() {
    let d = TempDir::new("run-ask-history");
    let h = d.join("launcher-history");
    let bin = stubs("ask-history", &["atool", "foot"]);
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok(&format!("{SCOPE} atool scan secret-target.example"), "");
    f.ok(&format!("{SCOPE} foot --hold -e atool quick -- secret-target.example"), "");
    let mut l = tools_launcher(ASKS);
    let (scan, pick) = (tool_entry(&l, "Scan"), tool_entry(&l, "Pick"));
    let text = Some("secret-target.example".to_string());
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &dirs);
    let a = Activation::Tool(ToolAction::User { entry: scan, choice: None, text: text.clone() });
    assert_eq!(perform(&mut l, a, &c), Ok(Done::Close));
    let a = Activation::Tool(ToolAction::User { entry: pick, choice: Some("quick".into()), text });
    assert_eq!(perform(&mut l, a, &c), Ok(Done::Close));
    let ids: Vec<&str> = l.history.entries().iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["tool:user:/Scan", "tool:user:/Pick/quick"], "the entry and its choice, never the text");
    let saved = std::fs::read_to_string(&h).unwrap();
    assert!(!saved.contains("secret-target"), "the history file holds no text");
    // Neither Debug output (a panic message, an assertion) shows it.
    let a = ToolAction::User { entry: 0, choice: None, text: Some("secret-target.example".into()) };
    assert!(!format!("{a:?}").contains("secret-target"));
}

/// From the panel's search: a picked chip and the typed answer run as a fixed choice does, the
/// chip recorded under its key, neither the search's text nor the answer anywhere.
#[test]
fn typed_text_still_never_reaches_history_or_debug() {
    use crate::state::outcome::Outcome;
    use alpheus_surface::keys::key::Key;
    let d = TempDir::new("run-chip-history");
    let h = d.join("launcher-history");
    let bin = stubs("chip-history", &["atool", "foot"]);
    let dirs = [bin.to_path_buf()];
    let f = FakeExecutor::new();
    f.ok(&format!("{SCOPE} foot --hold -e atool full -- secret-target.example"), "");
    let mut l = tools_launcher(ASKS);
    l.open_panel(104, 35);
    for c in "/pick".chars() {
        l.key(Key::Char(c));
    }
    assert_eq!(l.key(Key::Right), Outcome::Redraw, "the `quick` chip");
    assert_eq!(l.key(Key::Right), Outcome::Redraw, "the `full` chip");
    assert_eq!(l.key(Key::Enter), Outcome::Redraw, "its prompt");
    for c in "secret-target.example".chars() {
        l.key(Key::Char(c));
    }
    let Outcome::Activate(a) = l.key(Key::Enter) else { panic!("runs") };
    assert!(!format!("{a:?}").contains("secret-target"), "Debug never shows the answer");
    assert_eq!(perform(&mut l, a, &ctx(&f, Spawner::SystemdScope, Some(&h), &dirs)), Ok(Done::Close));
    let ids: Vec<&str> = l.history.entries().iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["tool:user:/Pick/full"], "the chip under its key");
    let saved = std::fs::read_to_string(&h).unwrap();
    assert!(!saved.contains("secret-target"), "no typed text in the file");
}

#[test]
fn a_built_ins_choice_is_recorded_under_its_key_and_its_text_never() {
    let d = TempDir::new("run-builtin-choice");
    let h = d.join("launcher-history");
    let f = FakeExecutor::new();
    let mut l = tools_launcher("");
    let scan = BUILTINS.iter().position(|b| b.id == "diag.scan").unwrap();
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &[]);
    let a = Activation::Tool(ToolAction::Builtin {
        index: scan,
        choice: Some("Full scan (all ports)".into()),
        text: Some("secret-host.example".into()),
    });
    assert_eq!(perform(&mut l, a, &c), Ok(Done::Builtin(scan)));
    let ids: Vec<&str> = l.history.entries().iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["tool:builtin:diag.scan/Full scan (all ports)"]);
    assert!(!std::fs::read_to_string(&h).unwrap().contains("secret-host"));
    assert!(f.calls().is_empty(), "perform runs nothing for a built-in: the glue replays it");
}

/// A wallpaper's file name is never kept: the choice is recorded under the built-in alone and
/// handed back whole for the glue, which draws it after the box closed.
#[test]
fn a_wallpaper_choice_is_recorded_without_its_name() {
    let d = TempDir::new("run-wallpaper");
    let h = d.join("launcher-history");
    let f = FakeExecutor::new();
    let mut l = tools_launcher("");
    let wallpaper = BUILTINS.iter().position(|b| b.id == "wallpaper.pick").unwrap();
    let c = ctx(&f, Spawner::SystemdScope, Some(&h), &[]);
    let a = Activation::Tool(ToolAction::Builtin { index: wallpaper, choice: Some("beach.jpg".into()), text: None });
    assert_eq!(perform(&mut l, a, &c), Ok(Done::BuiltinChoice(wallpaper, "beach.jpg".into())));
    let ids: Vec<&str> = l.history.entries().iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["tool:builtin:wallpaper.pick"]);
    assert!(!std::fs::read_to_string(&h).unwrap().contains("beach"), "no name in the file");
    assert!(f.calls().is_empty() && f.children().is_empty(), "perform starts nothing");
}
