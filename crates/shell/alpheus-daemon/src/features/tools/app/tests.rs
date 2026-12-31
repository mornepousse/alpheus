//! Tests of the Tools menu's wiring (`app.rs`): the catalog's context, the argv of a tab and of a
//! built-in, the spawn scope, and the reader's schedule. Every program is a fake; no `App`.

use super::binds_disk::binds_refusal;
use super::*;
use alpheus_bar::launch::run::{RunContext, launch};
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::{Spawner, wrap};
use alpheus_common::process::compositor::Compositor;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_config::panels::toggle::Toggle;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_ipc::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_launcher::tools::binds::dialect::Dialect;
use alpheus_launcher::tools::binds::files::Files;
use alpheus_launcher::tools::catalog::Catalog;
use alpheus_launcher::tools::catalog::builtin::Builtin;
use alpheus_launcher::tools::catalog::builtin::table::BUILTINS;
use alpheus_launcher::tools::catalog::clip::Clip;
use alpheus_launcher::tools::catalog::context::Context;
use alpheus_launcher::tools::catalog::entry_kind::EntryKind;
use alpheus_launcher::tools::diag::subnet::Subnet;
use alpheus_launcher::tools::nav::counts::Counts;
use alpheus_launcher::tools::nav::state_job::StateJob;
use alpheus_launcher::tools::read::job_event::{JobEvent, run_job};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// The built-in with this id.
fn builtin_by_id(id: &str) -> &'static Builtin {
    BUILTINS.iter().find(|b| b.id == id).unwrap()
}

/// The strings of `s`, owned.
fn strings(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

/// A directory of empty executables, as a `$PATH`.
struct Bin(PathBuf);

impl Bin {
    fn new(name: &str, programs: &[&str]) -> Bin {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("alpheus-tools-app-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for p in programs {
            std::fs::write(dir.join(p), "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(dir.join(p), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Bin(dir)
    }
}

impl Drop for Bin {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn join_answers(shield: bool, clipboard: bool, diagnostics: bool) -> Join {
    let clipboard = if clipboard { Clip::Ready } else { Clip::Off };
    Join { shield, clipboard, diagnostics, nmap: false, night: false }
}

#[test]
fn the_context_reads_the_configs() {
    let mut bar = BarConfig::default();
    let mut launcher = LauncherConfig::default();
    let c = context(&bar, &launcher, true, join_answers(false, false, false));
    assert_eq!(c.quick, bar.modules.contains(&ModuleId::Quick));
    assert!(c.timer && c.lock && c.session, "the defaults: a lock command, a session");
    assert!(!c.keep_awake && !c.night_light && !c.shield && c.clipboard == Clip::Off && !c.diagnostics);
    bar.quick.keep_awake.toggle = Some(Argv::fixed(&["ka"]));
    bar.quick.night_light.toggle = Some(Argv::fixed(&["nl"]));
    bar.quick.lock = None;
    launcher.tools.reload = Some(Argv::fixed(&["my-ctl", "reload-bar"]));
    let c = context(&bar, &launcher, false, join_answers(true, true, true));
    assert!(c.keep_awake && c.night_light && c.shield && c.clipboard == Clip::Ready && c.diagnostics);
    assert!(!c.lock && c.session && !c.timer, "the lock alone is gone, reboot and power off stay");
    bar.quick.reboot = None;
    bar.quick.poweroff = None;
    assert!(!context(&bar, &launcher, true, join_answers(false, false, false)).session);
    bar.modules = vec![ModuleId::Clock];
    let c = context(&bar, &launcher, true, join_answers(false, false, false));
    assert!(!c.quick && !c.notifications);
    bar.modules = vec![ModuleId::Quick, ModuleId::Notifications];
    let c = context(&bar, &launcher, true, join_answers(false, false, false));
    assert!(c.quick && c.notifications);
    // The USB reset follows `[tools.builtin] usb_reset`, nmap follows the open's `$PATH` (the join).
    assert!(!c.usb_reset == launcher.tools.builtin.usb_reset.is_none());
    assert!(context(&bar, &launcher, true, join_answers(false, false, false)).usb_reset, "set by default");
    launcher.tools.builtin.usb_reset = None;
    assert!(!context(&bar, &launcher, true, join_answers(false, false, false)).usb_reset, "[] hides it");
    let with_nmap = Join { nmap: true, ..join_answers(false, false, false) };
    assert!(context(&bar, &launcher, true, with_nmap).nmap);
    assert!(!context(&bar, &launcher, true, join_answers(false, false, false)).nmap);
}

/// The shutdown built-in needs the timer module (it is a mode of the timer) and a poweroff command.
#[test]
fn the_shutdown_needs_the_timer_and_a_poweroff_command() {
    let mut bar = BarConfig::default();
    let launcher = LauncherConfig::default();
    let join = || join_answers(false, false, false);
    assert!(bar.quick.poweroff.is_some(), "the default has a poweroff command");
    assert!(context(&bar, &launcher, true, join()).shutdown);
    assert!(!context(&bar, &launcher, false, join()).shutdown, "no timer module");
    bar.quick.poweroff = None;
    assert!(!context(&bar, &launcher, true, join()).shutdown, "no poweroff command: the entry is hidden");
    assert_eq!(context(&bar, &launcher, true, join()).shutdown_left, None, "no shutdown pending by itself");
}

#[test]
fn a_set_open_tab_runs_as_given() {
    let bin = Bin::new("tab", &["alpheus-toggle"]);
    let dirs = [bin.0.clone()];
    let open_tab = Argv::fixed(&["alpheus-toggle", "{tab}"]);
    assert_eq!(tab_argv(&open_tab, "network", &dirs), Some(strings(&["alpheus-toggle", "network"])));
    // open_tab's program missing: nothing, never a terminal in its place.
    assert_eq!(tab_argv(&Argv::fixed(&["no-such-opener", "{tab}"]), "sound", &dirs), None);
    // The slug is one whole element, whatever it holds.
    let o = Argv::fixed(&["alpheus-toggle", "--tab={tab}"]);
    assert_eq!(tab_argv(&o, "x y;z", &dirs), Some(strings(&["alpheus-toggle", "--tab=x y;z"])));
}

/// `commands::builtin_argv`, its command as words: what the asserts below compare.
fn builtin_argv(b: &Builtin, c: &Commands) -> Result<Option<Vec<String>>, String> {
    Ok(commands::builtin_argv(b, c)?.map(|a| a.as_slice().to_vec()))
}

/// `commands::tab_argv`, its command as words.
fn tab_argv(open_tab: &Argv, slug: &str, path_dirs: &[PathBuf]) -> Option<Vec<String>> {
    commands::tab_argv(open_tab, slug, path_dirs).map(|a| a.as_slice().to_vec())
}

/// `spawn_builtin` of a command's words.
fn spawn_builtin(
    exec: &dyn alpheus_common::exec::executor::Executor,
    runtime_dir: &Path,
    path_dirs: &[PathBuf],
    argv: Vec<String>,
) -> Result<(), String> {
    super::spawn_builtin(exec, runtime_dir, path_dirs, &Argv::new(argv).unwrap())
}

/// The held terminal of a test that runs nothing in it.
static NO_HOLD: std::sync::LazyLock<Argv> = std::sync::LazyLock::new(|| Argv::fixed(&["no-terminal"]));

/// The commands a built-in that spawns may run, from the five things that name them.
fn commands_with<'a>(quick: &'a QuickConfig, reload: Option<&'a Argv>, open_tab: Option<&'a Argv>, dirs: &'a [PathBuf]) -> Commands<'a> {
    Commands {
        quick,
        reload,
        open_tab,
        terminal_hold: &NO_HOLD,
        usb_reset: None,
        subnet: &NO_SUBNET,
        choice: None,
        text: None,
        path_dirs: dirs,
    }
}

struct FixedSubnet(Option<&'static str>);

impl Subnet for FixedSubnet {
    fn default_v4(&self) -> Option<String> {
        self.0.map(String::from)
    }
}

const NO_SUBNET: FixedSubnet = FixedSubnet(None);

#[test]
fn builtin_argv_is_only_the_configured_command() {
    let bin = Bin::new("argv", &["alpheus-lock", "ka", "my-ctl", "alpheus-toggle", "foot"]);
    let dirs = [bin.0.clone()];
    let mut quick = QuickConfig::default();
    quick.keep_awake.toggle = Some(Argv::fixed(&["ka", "--flip"]));
    quick.night_light.toggle = Some(Argv::fixed(&["no-such-toggle"]));
    let reload = Argv::fixed(&["my-ctl", "reload-bar"]);
    let open_tab = Argv::fixed(&["alpheus-toggle", "{tab}"]);
    let c = commands_with(&quick, Some(&reload), Some(&open_tab), &dirs);
    assert_eq!(builtin_argv(builtin_by_id("lock"), &c), Ok(Some(strings(&["alpheus-lock"]))));
    assert_eq!(builtin_argv(builtin_by_id("keep_awake"), &c), Ok(Some(strings(&["ka", "--flip"]))));
    assert_eq!(builtin_argv(builtin_by_id("reload"), &c), Ok(Some(strings(&["my-ctl", "reload-bar"]))));
    assert_eq!(builtin_argv(builtin_by_id("tab.displays"), &c), Ok(Some(strings(&["alpheus-toggle", "displays"]))));
    // A program that is not there: said in the box, never spawned.
    assert_eq!(builtin_argv(builtin_by_id("night_light"), &c), Err("no-such-toggle: program not found".into()));
    // The others spawn nothing of their own.
    for id in ["quick.sound", "dnd", "notes", "timer", "clipboard", "emoji", "power", "quick.shield", "process.kill"] {
        assert_eq!(builtin_argv(builtin_by_id(id), &c), Ok(None), "{id}");
    }
    let c = commands_with(&quick, None, Some(&open_tab), &dirs);
    assert_eq!(builtin_argv(builtin_by_id("reload"), &c), Ok(None), "no command: the daemon starts itself again");
}

#[test]
fn a_tab_with_no_program_to_open_it_names_the_open_tab_program() {
    let bin = Bin::new("tab-missing", &[]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let open_tab = Argv::fixed(&["no-such-opener", "{tab}"]);
    let named = |open_tab: &Argv| builtin_argv(builtin_by_id("tab.displays"), &commands_with(&quick, None, Some(open_tab), &dirs));
    assert_eq!(named(&open_tab), Err("no-such-opener: program not found".into()), "open_tab's program");
}

/// A tab or a preset with `[actions] open_tab` empty (the default) spawns nothing: it asks the managed
/// window, with the tab (and the preset) the entry stands for.
#[test]
fn a_tab_entry_asks_the_managed_window() {
    let quick = QuickConfig::default();
    let c = commands_with(&quick, None, None, &[]);
    let displays = builtin_by_id("tab.displays");
    assert_eq!(builtin_argv(displays, &c), Ok(None), "nothing to spawn");
    assert_eq!(displays.center_ask(), Some(CenterAsk { tab: Some("displays".into()), then: None }));
}

#[test]
fn a_preset_asks_the_managed_window() {
    let quick = QuickConfig::default();
    let c = commands_with(&quick, None, None, &[]);
    let usb = builtin_by_id("diag.preset.usb");
    assert_eq!(builtin_argv(usb, &c), Ok(None), "nothing to spawn");
    assert_eq!(usb.center_ask(), Some(CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("usb".into())) }));
    assert_eq!(builtin_by_id("quick.sound").center_ask(), None, "any other entry asks nothing");
}

#[test]
fn the_context_tells_the_quick_and_notifications_modules_apart() {
    let mut bar = BarConfig::default();
    let launcher = LauncherConfig::default();
    let none = join_answers(false, false, false);
    bar.modules = vec![ModuleId::Quick];
    let c = context(&bar, &launcher, false, none);
    assert!(c.quick && !c.notifications, "quick alone");
    bar.modules = vec![ModuleId::Notifications];
    let c = context(&bar, &launcher, false, none);
    assert!(!c.quick && c.notifications, "notifications alone");
}

#[test]
fn the_states_the_daemon_knows_are_dnd_and_the_toggles_that_answer() {
    use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};

    use alpheus_launcher::tools::catalog::Catalog;
    let mut bar = BarConfig { modules: vec![ModuleId::Quick, ModuleId::Notifications], ..Default::default() };
    bar.quick.keep_awake.toggle = Some(Argv::fixed(&["ka"]));
    bar.quick.night_light.toggle = Some(Argv::fixed(&["nl"]));
    let mut launcher = LauncherConfig::default();
    launcher.tools.entries.push(alpheus_config::tools::entry_config::EntryConfig {
        name: "Mine".into(),
        category: None,
        icon: None,
        order: None,
        run: Argv::fixed(&["mine"]),
        terminal: false,
        hold: false,
        confirm: false,
        state: None,
        choices: Vec::new(),
        choices_cmd: None,
        ask: None,
        key: None,
        description: None,
        position: 1,
    });
    let ctx = context(&bar, &launcher, true, join_answers(false, false, false));
    let catalog = Catalog::build(&launcher.tools, &ctx, &mut |_| {});
    // Reversed, so that the user's entry comes before the built-ins: it must be skipped, not end the walk.
    let mut entries = catalog.entries;
    entries.reverse();
    assert!(matches!(entries[0].kind, EntryKind::User(_)), "the user's entry is first");
    let position = |id: &str| {
        entries
            .iter()
            .position(|e| matches!(e.kind, EntryKind::Builtin(b) if BUILTINS[b].id == id))
            .unwrap_or_else(|| panic!("{id} is not in the catalog"))
    };
    // Do not disturb is off, keep awake is on and night light is unknown.
    let toggles = |t: Toggle| match t {
        Toggle::KeepAwake => Some(true),
        Toggle::NightLight => None,
    };
    let mut expected = vec![(position("dnd"), false), (position("keep_awake"), true)];
    expected.sort();
    assert_eq!(known_builtin_states(&entries, false, &toggles), expected);
    // Do not disturb is on, keep awake is off and night light is on.
    let toggles = |t: Toggle| match t {
        Toggle::KeepAwake => Some(false),
        Toggle::NightLight => Some(true),
    };
    let mut expected = vec![(position("dnd"), true), (position("keep_awake"), false), (position("night_light"), true)];
    expected.sort();
    assert_eq!(known_builtin_states(&entries, true, &toggles), expected);
}

/// Everything a built-in spawns is in its own scope (docs/decisions.md,
/// "Everything a built-in spawns runs in its own scope"), so a reload outlives the daemon's cgroup; detached only when there is no systemd.
#[test]
fn a_built_in_that_spawns_runs_in_its_own_scope() {
    let bin = Bin::new("wrap", &["my-ctl", "alpheus-lock", "alpheus-toggle"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let reload = Argv::fixed(&["my-ctl", "reload-bar"]);
    let open_tab = Argv::fixed(&["alpheus-toggle", "{tab}"]);
    let c = commands_with(&quick, Some(&reload), Some(&open_tab), &dirs);
    for id in ["reload", "lock", "tab.home"] {
        let argv = builtin_argv(builtin_by_id(id), &c).unwrap().unwrap();
        let fake = FakeExecutor::new();
        fake.ok(&wrap(Spawner::SystemdScope, Argv::new(argv.clone()).unwrap()).as_slice().join(" "), "");
        let ctx = RunContext { exec: &fake, spawner: Spawner::SystemdScope, path_dirs: &dirs };
        launch(&ctx, &Argv::new(argv.clone()).unwrap()).unwrap();
        let calls = fake.calls();
        assert_eq!(calls.len(), 1, "{id}");
        assert!(calls[0].starts_with("systemd-run --user --scope"), "{id}: {calls:?}");
        assert!(calls[0].ends_with(&argv.join(" ")), "{id}: {calls:?}");
    }
}

/// A state read of entry `entry` running the program `argv`.
fn a_state_job(entry: usize, argv: &str) -> StateJob {
    StateJob { entry, position: entry + 1, argv: Argv::new(strings(&[argv])).unwrap() }
}

/// A states read of `n` entries.
fn a_states_job(n: usize) -> Job {
    Job::States((0..n).map(|i| a_state_job(i, "s")).collect(), Counts::default())
}

/// A choices read of `entry` with this token.
fn a_choices_job(entry: usize, token: u64) -> Job {
    Job::Choices { entry, position: 1, argv: Argv::fixed(&["c"]), token }
}

/// Whether the job is a choices read.
fn is_a_choices_job(j: &(u64, Job)) -> bool {
    matches!(j.1, Job::Choices { .. })
}

#[test]
fn an_idle_reader_starts_the_first_job_at_once() {
    let mut s = Scheduler::new();
    assert!(matches!(s.offer(1, a_states_job(2), Some(1)), Some((1, Job::States(..)))));
    // Busy: the next ones wait, one slot per kind.
    assert!(s.offer(1, a_choices_job(0, 1), Some(1)).is_none());
    assert!(s.preempt.load(Ordering::Acquire), "a waiting choices read stops the states read after its entry");
}

/// The flag a waiting choices read raised is lowered when a job starts, so
/// the resumed states read goes through all its remaining entries in one thread.
#[test]
fn a_resumed_states_job_reads_all_the_remaining_entries_in_one_thread() {
    let fake = FakeExecutor::new();
    fake.capture_ok("s", Captured { stdout: Vec::new(), end: CaptureEnd::Exited(Some(0)) });
    let mut s = Scheduler::new();
    let first = s.offer(1, a_states_job(4), Some(1)).unwrap();
    assert!(s.offer(1, a_choices_job(9, 7), Some(1)).is_none());
    // The states job reads one entry, sees the flag, hands the rest back.
    let JobEvent::StatesDone { unread, counts } = run_job(first.1, &fake, &s.preempt, &mut |_| {}, &mut |_| {}) else { panic!() };
    assert_eq!((unread.len(), counts.on), (3, 1));
    s.resume(1, unread, counts, Some(1));
    // The slot is freed: the choices read goes first, and starting it lowers the flag.
    let next = s.finished(Some(1)).unwrap();
    assert!(is_a_choices_job(&next), "choices before the rest of the states");
    assert!(!s.preempt.load(Ordering::Acquire));
    let resumed = s.finished(Some(1)).unwrap();
    let mut seen = Vec::new();
    let JobEvent::StatesDone { unread, counts } = run_job(resumed.1, &fake, &s.preempt, &mut |e| seen.push(e), &mut |_| {}) else {
        panic!()
    };
    assert!(unread.is_empty(), "all the remaining entries in one go");
    assert_eq!((seen.len(), counts.on), (3, 4));
    assert!(s.finished(Some(1)).is_none());
}

#[test]
fn a_stale_delivery_frees_the_slot_and_starts_the_waiting_job() {
    let mut s = Scheduler::new();
    s.offer(1, a_states_job(1), Some(1)).unwrap();
    assert!(s.offer(2, a_choices_job(0, 3), Some(2)).is_none(), "a reopen while the first open's read runs");
    // The first open's last delivery arrives (stale for the open now showing): it still frees the slot.
    let next = s.finished(Some(2)).unwrap();
    assert_eq!((next.0, is_a_choices_job(&next)), (2, true));
}

#[test]
fn a_job_of_a_closed_or_replaced_open_is_never_started() {
    let mut s = Scheduler::new();
    s.offer(1, a_states_job(1), Some(1)).unwrap();
    s.offer(1, a_choices_job(0, 1), Some(1));
    s.offer(1, a_states_job(2), Some(1));
    // The launcher closed meanwhile: nothing waiting starts (a state command is the user's).
    assert!(s.finished(None).is_none());
    s.offer(1, a_states_job(1), Some(1)).unwrap();
    s.offer(1, a_choices_job(0, 1), Some(1));
    assert!(s.finished(Some(2)).is_none(), "another open");
}

#[test]
fn a_new_states_job_replaces_the_waiting_one() {
    let mut s = Scheduler::new();
    s.offer(1, a_states_job(1), Some(1)).unwrap();
    s.offer(1, a_states_job(2), Some(1));
    s.offer(1, a_states_job(3), Some(1));
    let Some((_, Job::States(jobs, _))) = s.finished(Some(1)) else { panic!() };
    assert_eq!(jobs.len(), 3);
    assert!(s.finished(Some(1)).is_none());
}

#[test]
fn an_unread_remainder_of_a_closed_open_is_dropped() {
    let mut s = Scheduler::new();
    s.offer(1, a_states_job(3), Some(1)).unwrap();
    s.resume(1, vec![a_state_job(1, "s")], Counts::default(), None);
    assert!(s.finished(None).is_none());
    s.resume(1, Vec::new(), Counts::default(), Some(1));
    assert!(s.finished(Some(1)).is_none(), "nothing unread, nothing queued");
}

/// The menu closing (or failing) raises the flag, so a running states read stops after
/// its current entry instead of running the user's `state` commands for a dead menu.
#[test]
fn a_closed_menu_stops_the_running_states_read_after_its_entry() {
    let fake = FakeExecutor::new();
    fake.capture_ok("s", Captured { stdout: Vec::new(), end: CaptureEnd::Exited(Some(0)) });
    let mut s = Scheduler::new();
    let first = s.offer(1, a_states_job(4), Some(1)).unwrap();
    assert!(!s.preempt.load(Ordering::Acquire));
    s.stop();
    let JobEvent::StatesDone { unread, counts } = run_job(first.1, &fake, &s.preempt, &mut |_| {}, &mut |_| {}) else { panic!() };
    assert_eq!((unread.len(), counts.on), (3, 1), "one entry read, the rest left");
    s.resume(1, unread, counts, None);
    assert!(s.finished(None).is_none(), "and never started again");
}

/// The spawn the glue really makes is wrapped when the runtime dir has systemd's
/// private socket, bare when it has none.
#[test]
fn the_glues_spawn_follows_the_runtime_dirs_systemd() {
    let bin = Bin::new("spawn", &["my-ctl"]);
    let dirs = [bin.0.clone()];
    let argv = strings(&["my-ctl", "reload-bar"]);
    let with_systemd = bin.0.join("rt-systemd");
    std::fs::create_dir_all(with_systemd.join("systemd")).unwrap();
    std::fs::write(with_systemd.join("systemd/private"), "").unwrap();
    let fake = FakeExecutor::new();
    fake.ok(&wrap(Spawner::SystemdScope, Argv::new(argv.clone()).unwrap()).as_slice().join(" "), "");
    spawn_builtin(&fake, &with_systemd, &dirs, argv.clone()).unwrap();
    assert!(fake.calls()[0].starts_with("systemd-run --user --scope"), "{:?}", fake.calls());
    let bare = bin.0.join("rt-bare");
    std::fs::create_dir_all(&bare).unwrap();
    let fake = FakeExecutor::new();
    fake.ok("my-ctl reload-bar", "");
    spawn_builtin(&fake, &bare, &dirs, argv).unwrap();
    assert_eq!(fake.calls(), ["my-ctl reload-bar"]);
}

/// A replayed verb that was refused is logged (by id); one that was done is not.
#[test]
fn a_refused_verb_reply_is_a_refusal() {
    use alpheus_ipc::launcher_ipc::reply::Reply;
    assert!(is_refusal(&Reply::Error("no".into())) && is_refusal(&Reply::Busy));
    assert!(!is_refusal(&Reply::Done) && !is_refusal(&Reply::Cancelled));
}

/// The clipboard built-in runs only when the history is on AND a protocol is bound (dim otherwise).
#[test]
fn the_clipboard_builtin_needs_the_history_on_and_bound() {
    use crate::features::clipboard::app::availability;
    use alpheus_launcher::tools::catalog::Catalog;
    use alpheus_launcher::tools::catalog::entry_kind::EntryKind;
    let shows = |enabled, bound| {
        let ctx = context(
            &BarConfig::default(),
            &LauncherConfig::default(),
            false,
            join_answers(false, availability(enabled, bound).is_ok(), false),
        );
        let cat = Catalog::build(&LauncherConfig::default().tools, &ctx, &mut |_| {});
        cat.entries.iter().any(|e| matches!(e.kind, EntryKind::Builtin(i) if BUILTINS[i].id == "clipboard") && e.blocked.is_none())
    };
    assert!(shows(true, true));
    assert!(!shows(true, false), "enabled with no protocol bound");
    assert!(!shows(false, true) && !shows(false, false));
}

/// The diagnostics' commands: the held terminal, a reset command, a fixed subnet.
fn diag_with<'a>(
    quick: &'a QuickConfig,
    hold: &'a Argv,
    reset: Option<&'a Argv>,
    subnet: &'a FixedSubnet,
    dirs: &'a [PathBuf],
    choice: Option<&'a str>,
    text: Option<&'a str>,
) -> Commands<'a> {
    Commands { terminal_hold: hold, usb_reset: reset, subnet, choice, text, ..commands_with(quick, None, None, dirs) }
}

#[test]
fn each_scan_runs_in_the_held_terminal_with_its_target_whole() {
    use alpheus_launcher::tools::diag::scan::Scan;
    let bin = Bin::new("scan", &["foot"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let hold = Argv::fixed(&["foot", "--hold", "-e"]);
    let net = FixedSubnet(Some("192.168.1.0/24"));
    let scan = builtin_by_id("diag.scan");
    let run =
        |choice: Scan, text: Option<&str>| builtin_argv(scan, &diag_with(&quick, &hold, None, &net, &dirs, Some(choice.label()), text));
    assert_eq!(run(Scan::HostDiscovery, None), Ok(Some(strings(&["foot", "--hold", "-e", "nmap", "-sn", "192.168.1.0/24"]))));
    assert_eq!(
        run(Scan::Udp, Some("a b; rm -rf /")),
        Ok(Some(strings(&["foot", "--hold", "-e", "sudo", "nmap", "-sU", "--top-ports", "20", "--", "a b; rm -rf /"]))),
        "the target is one element, behind `--`, and no shell is put in front"
    );
    assert_eq!(
        run(Scan::Ports, Some("10.0.0.5 22,80")),
        Ok(Some(strings(&["foot", "--hold", "-e", "nmap", "-p", "22,80", "--", "10.0.0.5"])))
    );
    assert!(run(Scan::Ports, Some("10.0.0.5")).unwrap_err().contains("ports"), "ports missing: said in the box");
    for bad in ["10.0.0.5 -oN /tmp/x", "10.0.0.5 --script=x", "10.0.0.5 22;ls"] {
        assert!(run(Scan::Ports, Some(bad)).unwrap_err().contains("digits, commas, dashes"), "{bad}");
    }
    assert!(run(Scan::Quick, None).is_err(), "a scan without a target runs nothing");
    // An unknown choice (a list that changed) runs nothing.
    let stale = builtin_argv(scan, &diag_with(&quick, &hold, None, &net, &dirs, Some("gone"), Some("h")));
    assert!(stale.is_err());
}

#[test]
fn host_discovery_without_a_subnet_says_so_and_runs_nothing() {
    use alpheus_launcher::tools::diag::scan::Scan;
    let bin = Bin::new("nosubnet", &["foot"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let hold = Argv::fixed(&["foot", "--hold", "-e"]);
    let c = diag_with(&quick, &hold, None, &NO_SUBNET, &dirs, Some(Scan::HostDiscovery.label()), None);
    assert_eq!(builtin_argv(builtin_by_id("diag.scan"), &c), Err("no network".into()));
}

#[test]
fn a_diagnostics_terminal_run_needs_the_held_terminal() {
    let bin = Bin::new("noterm", &[]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let hold = Argv::fixed(&["no-such-terminal", "-e"]);
    let c = diag_with(&quick, &hold, None, &NO_SUBNET, &dirs, None, None);
    assert_eq!(builtin_argv(builtin_by_id("diag.usb_events"), &c), Err("no-such-terminal: program not found".into()));
}

#[test]
fn usb_reset_runs_the_configured_command_in_the_terminal_after_confirm() {
    let bin = Bin::new("reset", &["foot"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let hold = Argv::fixed(&["foot", "--hold", "-e"]);
    let reset = Argv::fixed(&["sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"]);
    let c = diag_with(&quick, &hold, Some(&reset), &NO_SUBNET, &dirs, None, None);
    assert_eq!(
        builtin_argv(builtin_by_id("diag.usb_reset"), &c),
        Ok(Some(strings(&["foot", "--hold", "-e", "sh", "-c", "sudo modprobe -r xhci_pci && sudo modprobe xhci_pci"])))
    );
    // Its own command, whatever it is: alpheus never builds a sudo line of its own.
    let mine = Argv::fixed(&["my-reset"]);
    let c = diag_with(&quick, &hold, Some(&mine), &NO_SUBNET, &dirs, None, None);
    assert_eq!(builtin_argv(builtin_by_id("diag.usb_reset"), &c), Ok(Some(strings(&["foot", "--hold", "-e", "my-reset"]))));
    // The second Enter that confirms it is the navigation's (`the_usb_reset_asks_for_a_second_enter`).
    assert!(
        Catalog::build(&LauncherConfig::default().tools, &Context { usb_reset: true, ..Default::default() }, &mut |_| {})
            .entries
            .iter()
            .any(|e| e.name == "Reset USB (xHCI)" && e.confirm)
    );
}

#[test]
fn an_empty_usb_reset_command_runs_nothing() {
    let bin = Bin::new("noreset", &["foot"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let hold = Argv::fixed(&["foot", "-e"]);
    let c = diag_with(&quick, &hold, None, &NO_SUBNET, &dirs, None, None);
    assert!(builtin_argv(builtin_by_id("diag.usb_reset"), &c).is_err());
}

#[test]
fn the_usb_events_run_the_fixed_script_in_the_held_terminal() {
    let bin = Bin::new("events", &["foot"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    let hold = Argv::fixed(&["foot", "-e"]);
    let c = diag_with(&quick, &hold, None, &NO_SUBNET, &dirs, None, None);
    let argv = builtin_argv(builtin_by_id("diag.usb_events"), &c).unwrap().unwrap();
    assert_eq!(&argv[..4], &strings(&["foot", "-e", "sh", "-c"])[..]);
    assert!(
        argv[4].starts_with("trap 'trap - EXIT INT TERM; kill 0' EXIT INT TERM; udevadm monitor --udev --subsystem-match=usb &"),
        "{}",
        argv[4]
    );
}

#[test]
fn a_preset_asks_the_managed_window_even_with_open_tab_set() {
    use alpheus_ipc::diagnostics::query::preset::Preset;
    let bin = Bin::new("preset", &["alpheus"]);
    let dirs = [bin.0.clone()];
    let quick = QuickConfig::default();
    // `open_tab` takes a tab only, so it never carries a preset: nothing is spawned, whatever it says.
    for open_tab in [None, Some(Argv::fixed(&["alpheus", "--tab", "{tab}"]))] {
        let c = commands_with(&quick, None, open_tab.as_ref(), &dirs);
        for p in Preset::ALL {
            let b = builtin_by_id(&format!("diag.preset.{}", p.slug()));
            assert_eq!(builtin_argv(b, &c), Ok(None), "{p:?}");
        }
    }
}

/// The Wallpaper built-in spawns nothing through the Tools glue: the daemon draws the wallpaper itself
/// (`wallpaper/app/mod.rs`), after the box closed.
#[test]
fn the_wallpaper_builtin_spawns_nothing_through_the_tools_glue() {
    let quick = QuickConfig::default();
    let mut c = commands_with(&quick, None, None, &[]);
    c.choice = Some("a.png");
    assert_eq!(builtin_argv(builtin_by_id("wallpaper.pick"), &c), Ok(None));
}

/// The folder listed: `[wallpaper]` set and its folder resolved, with nothing read (a missing
/// folder, or a file in its place, is the reader thread's to find); off or a relative one lists
/// nothing.
#[test]
fn the_wallpaper_folder_is_the_configured_directory() {
    let bin = Bin::new("wallpaper-folder", &["a.png"]);
    let set = |dir: &str| WallpaperConfig { dir: dir.to_string(), ..WallpaperConfig::default() };
    let dir = bin.0.to_string_lossy().into_owned();
    assert_eq!(wallpaper_folder(&set(&dir), None), Some(bin.0.clone()));
    assert_eq!(wallpaper_folder(&set("~/"), Some(&bin.0)), Some(bin.0.join("")));
    assert_eq!(wallpaper_folder(&WallpaperConfig::default(), None), None, "no dir: off");
    assert_eq!(wallpaper_folder(&set(&format!("{dir}/a.png")), None), Some(bin.0.join("a.png")), "not checked on the loop");
    assert_eq!(wallpaper_folder(&set(&format!("{dir}/gone")), None), Some(bin.0.join("gone")), "not checked on the loop");
    assert_eq!(wallpaper_folder(&set("~/walls"), None), None, "no home");
}

// --- the Keybindings level's read ---

/// `RealFiles` behind a count of the reads, per path.
struct Counted<'a> {
    real: &'a RealFiles,
    reads: RefCell<Vec<PathBuf>>,
}

impl Files for Counted<'_> {
    fn read(&self, path: &Path, max: usize) -> Option<String> {
        self.reads.borrow_mut().push(path.to_path_buf());
        self.real.read(path, max)
    }

    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        self.real.list(dir)
    }
}

fn mango() -> Compositor {
    Compositor::Mango { socket: PathBuf::from("/run/user/1000/mango-1.sock") }
}

#[test]
fn a_glue_load_reads_through_real_files_only_once() {
    use alpheus_common::temp_path::TempPath;
    let home = TempPath::dir("binds-glue");
    let config = home.join(".config/mango");
    std::fs::create_dir_all(&config).unwrap();
    // An invented chain: the root, a relative source and a `~/` one.
    std::fs::write(config.join("config.conf"), "source=./keys.conf\nsource=~/extra.conf\nbind=SUPER,Return,spawn,foo-term\n").unwrap();
    std::fs::write(config.join("keys.conf"), "source=./config.conf\nbind=SUPER,b,spawn,browser\n").unwrap();
    std::fs::write(home.join("extra.conf"), "bind=SUPER,q,killclient\n").unwrap();
    let home_s = home.to_string_lossy().into_owned();
    let var = |k: &str| (k == "HOME").then(|| std::ffi::OsString::from(&home_s));
    let real = RealFiles { home: Some(home.to_path_buf()) };
    let files = Counted { real: &real, reads: RefCell::default() };
    let b = load_binds(Some(&mango()), var, &[], &files);
    assert!(b.found);
    let combos: Vec<&str> = b.binds.iter().map(|x| x.combo.as_str()).collect();
    assert_eq!(combos, ["Super+Return", "Super+B", "Super+Q"], "the `~/` source read from the home folder");
    let reads = files.reads.borrow().clone();
    assert_eq!(reads.len(), 3, "each file once, the cycle back to the root not followed: {reads:?}");

    // `binds_files` instead of the default place, `~/` expanded.
    let files = Counted { real: &real, reads: RefCell::default() };
    let b = load_binds(Some(&mango()), var, &["~/extra.conf".to_string()], &files);
    assert_eq!((b.binds.len(), files.reads.borrow().len()), (1, 1));

    // Without a detected compositor nothing is read (every known one now has a dialect; niri's
    // default places are covered by the launcher's `roots` tests, without touching `/etc`).
    let files = Counted { real: &real, reads: RefCell::default() };
    let b = load_binds(None, var, &[], &files);
    assert!(!b.found && b.binds.is_empty() && files.reads.borrow().is_empty());
}

#[test]
fn real_files_read_regular_files_only_and_within_max() {
    use alpheus_common::temp_path::TempPath;
    let dir = TempPath::dir("binds-real-files");
    let real = RealFiles { home: Some(dir.to_path_buf()) };
    std::fs::write(dir.join("a.conf"), "0123456789").unwrap();
    assert_eq!(real.read(&dir.join("a.conf"), 4).as_deref(), Some("0123"), "at most max bytes");
    assert_eq!(real.read(Path::new("~/a.conf"), 100).as_deref(), Some("0123456789"), "`~` is the home folder");
    assert_eq!(real.read(&dir, 100), None, "a folder is refused");
    assert_eq!(real.read(&dir.join("missing"), 100), None);
    // A FIFO with no writer: refused at once, never waited on.
    let fifo = dir.join("pipe");
    let c = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid NUL-terminated path; mkfifo only creates the node.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let started = Instant::now();
    assert_eq!(real.read(&fifo, 100), None);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert_eq!(real.read(Path::new("/dev/zero"), 100), None, "a device is refused");
    std::fs::write(dir.join("b.conf"), "").unwrap();
    let listed = real.list(&dir);
    let names: Vec<String> = listed.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["a.conf", "b.conf", "pipe"], "sorted");
}

#[test]
fn real_files_list_keeps_the_first_names_of_a_big_folder() {
    use alpheus_common::temp_path::TempPath;
    let dir = TempPath::dir("binds-real-list");
    for i in (0..300).rev() {
        std::fs::write(dir.join(format!("f{i:03}.conf")), "").unwrap();
    }
    let real = RealFiles { home: None };
    let names: Vec<String> = real.list(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    let expected: Vec<String> = (0..256).map(|i| format!("f{i:03}.conf")).collect();
    assert_eq!(names, expected, "the 256 first by name, sorted");
}

#[test]
fn the_dialect_maps_each_known_compositor() {
    assert_eq!(binds_dialect(Some(&mango())), Some(Dialect::Mango));
    assert_eq!(binds_dialect(Some(&Compositor::Sway { socket: PathBuf::from("/s") })), Some(Dialect::Sway));
    assert_eq!(binds_dialect(Some(&Compositor::Hyprland { directory: PathBuf::from("/h") })), Some(Dialect::Hyprland));
    assert_eq!(binds_dialect(Some(&Compositor::Niri { socket: PathBuf::from("/n") })), Some(Dialect::Niri));
    assert_eq!(binds_dialect(None), None);
}

/// `--binds` without a detected compositor is refused with the documented text; Mango, Sway,
/// Hyprland and niri are accepted.
#[test]
fn the_binds_verb_is_refused_without_a_dialect() {
    let refused = Some("no key bindings source for this compositor");
    let hyprland = Compositor::Hyprland { directory: PathBuf::from("/run/hypr/x") };
    let niri = Compositor::Niri { socket: PathBuf::from("/run/niri.sock") };
    assert_eq!(binds_refusal(None), refused);
    assert_eq!(binds_refusal(Some(&mango())), None);
    assert_eq!(binds_refusal(Some(&Compositor::Sway { socket: PathBuf::from("/run/sway.sock") })), None);
    assert_eq!(binds_refusal(Some(&hyprland)), None);
    assert_eq!(binds_refusal(Some(&niri)), None);
}

#[test]
fn the_tools_entry_follows_the_native_light() {
    let bar = BarConfig::default();
    let launcher = LauncherConfig::default();
    let none = join_answers(false, false, false);
    assert!(!context(&bar, &launcher, true, none).night_light, "no command, no native light: no entry");
    let native = Join { night: true, ..none };
    let c = context(&bar, &launcher, true, native);
    assert!(c.night_light, "the native light shows the entry with no command");
    let b = builtin_by_id("night_light");
    assert!(alpheus_launcher::tools::catalog::availability::shown(b, &c));
    assert!(drives_native_night(b, true), "and the daemon toggles it, no command");
    assert!(!drives_native_night(b, false), "with a command the command runs");
    assert!(!drives_native_night(builtin_by_id("keep_awake"), true), "only the night light");
}

/// The native light with every gamma control dead: nothing is done to the gamma, and the reply says
/// "in use", as the quick row does; otherwise the toggle answers nothing.
#[test]
fn the_night_entry_says_in_use_while_every_gamma_control_is_dead() {
    use alpheus_shield::auto::night::NightRow;
    assert_eq!(night_reply(Some(NightRow::InUse)), Some(Reply::Error("in use".into())));
    assert!(is_refusal(&night_reply(Some(NightRow::InUse)).unwrap()), "logged as refused");
    for row in [None, Some(NightRow::Auto), Some(NightRow::OnUntil(0)), Some(NightRow::OffUntil(0))] {
        assert_eq!(night_reply(row), None, "{row:?}");
    }
}

#[test]
fn the_wifi_qr_entry_spawns_the_program_alone() {
    // The program is the open's `$PATH`'s, run with no argument.
    let dir = alpheus_common::temp_path::TempPath::dir("tools-wifi-qr");
    std::fs::write(dir.join("alpheus-wifi-qr"), b"").unwrap();
    let (quick, dirs) = (QuickConfig::default(), vec![dir.to_path_buf()]);
    let c = commands_with(&quick, None, None, &dirs);
    let found = dir.join("alpheus-wifi-qr").to_str().unwrap().to_string();
    assert_eq!(builtin_argv(builtin_by_id("wifi.qr"), &c), Ok(Some(vec![found])));
    // Neither on the `$PATH` nor beside the test binary: said in the box.
    let none = Commands { path_dirs: &[], ..c };
    assert_eq!(builtin_argv(builtin_by_id("wifi.qr"), &none), Err("not installed".to_string()));
}

/// When systemd-run is missing and the bare start fails too, the message names the program, not
/// systemd-run: only the scoped start's failure is systemd-run's.
#[test]
fn a_failed_bare_retry_names_the_program() {
    let bin = Bin::new("bare-retry", &["firefox"]);
    let dirs = [bin.0.clone()];
    let fake = FakeExecutor::new();
    let ctx = RunContext { exec: &fake, spawner: Spawner::SystemdScope, path_dirs: &dirs };
    assert_eq!(launch(&ctx, &Argv::fixed(&["firefox"])), Err("firefox: program not found".to_string()));
}
