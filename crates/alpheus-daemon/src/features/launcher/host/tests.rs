use super::*;
use alpheus_common::launcher_ipc::{CaptureVerb, DndVerb, OsdVerb, QuickVerb, TimerVerb};

fn dmenu() -> Request {
    Request::Dmenu { prompt: Some("Pick: ".into()), lines: vec!["a".into(), "b".into()], flags: DmenuFlags::default() }
}

/// A Duration safely past `TOGGLE_DEBOUNCE`, for rows that exercise the
/// ordinary (non-debounced) behaviour.
const PAST_DEBOUNCE: Duration = Duration::from_millis(300);

#[test]
fn every_request_in_every_state() {
    use CloseReason as R;
    use Opened::{Apps, Binds, Clipboard, Processes, Script, Switcher, Tools};
    let script = Action::OpenScript { prompt: Some("Pick: ".into()), lines: vec!["a".into(), "b".into()], flags: DmenuFlags::default() };
    let not_ours = || Action::Nothing;
    let refused = || Some(Reply::Error("not a launcher request".into()));
    let done = || Some(Reply::Done);
    let rows = [
        (Request::Toggle, None, Action::OpenApps, done()),
        (Request::Toggle, Some(Apps), Action::Close(R::Toggle), done()),
        (Request::Toggle, Some(Script), Action::Close(R::Toggle), done()),
        (Request::Toggle, Some(Switcher), Action::Close(R::Toggle), done()),
        (Request::Close, None, Action::Nothing, done()),
        (Request::Close, Some(Apps), Action::Close(R::Close), done()),
        (Request::Close, Some(Script), Action::Close(R::Close), done()),
        (Request::Close, Some(Switcher), Action::Close(R::Close), done()),
        (dmenu(), None, script.clone(), None),
        (dmenu(), Some(Apps), script.clone(), None),
        (dmenu(), Some(Script), Action::Nothing, Some(Reply::Busy)),
        (dmenu(), Some(Switcher), script.clone(), None),
        (Request::Dnd(DndVerb::Toggle), None, not_ours(), refused()),
        (Request::ClearNotifications, Some(Script), not_ours(), refused()),
        (Request::FailedRefresh, None, not_ours(), refused()),
        (Request::Osd(OsdVerb::Brightness), None, not_ours(), refused()),
        (Request::Notes, Some(Apps), not_ours(), refused()),
        (Request::Capture(CaptureVerb::Select), Some(Apps), not_ours(), refused()),
        (Request::Clipboard, None, Action::OpenClipboard, done()),
        (Request::Clipboard, Some(Clipboard), Action::Close(R::Toggle), done()),
        (Request::Clipboard, Some(Apps), Action::OpenClipboard, done()),
        (Request::Clipboard, Some(Script), Action::OpenClipboard, done()),
        (Request::Clipboard, Some(Switcher), Action::OpenClipboard, done()),
        (Request::ClipboardClear, Some(Apps), not_ours(), refused()),
        // The power menu is answered before the launcher (`Route::Power`).
        (Request::Power, Some(Apps), not_ours(), refused()),
        (Request::Tools, None, Action::OpenTools, done()),
        (Request::Tools, Some(Tools), Action::Close(R::Toggle), done()),
        (Request::Tools, Some(Apps), Action::OpenTools, done()),
        (Request::Tools, Some(Script), Action::OpenTools, done()),
        (Request::Tools, Some(Switcher), Action::OpenTools, done()),
        (Request::Tools, Some(Clipboard), Action::OpenTools, done()),
        // `--binds` toggles the Keybindings level alone and replaces anything else open; a
        // `--tools` or a Toggle on it closes the box, as on the Tools menu.
        (Request::Binds, None, Action::OpenBinds, done()),
        (Request::Binds, Some(Binds), Action::Close(R::Toggle), done()),
        (Request::Binds, Some(Tools), Action::OpenBinds, done()),
        (Request::Binds, Some(Apps), Action::OpenBinds, done()),
        (Request::Binds, Some(Script), Action::OpenBinds, done()),
        (Request::Binds, Some(Processes), Action::OpenBinds, done()),
        (Request::Tools, Some(Binds), Action::Close(R::Toggle), done()),
        (Request::Toggle, Some(Binds), Action::Close(R::Toggle), done()),
        (Request::Kill, Some(Binds), Action::OpenProcesses, done()),
        (Request::Kill, None, Action::OpenProcesses, done()),
        (Request::Kill, Some(Processes), Action::Close(R::Toggle), done()),
        (Request::Kill, Some(Apps), Action::OpenProcesses, done()),
        (Request::Kill, Some(Script), Action::OpenProcesses, done()),
        (Request::Kill, Some(Switcher), Action::OpenProcesses, done()),
        (Request::Kill, Some(Clipboard), Action::OpenProcesses, done()),
        (Request::Kill, Some(Tools), Action::OpenProcesses, done()),
        (Request::Toggle, Some(Processes), Action::Close(R::Toggle), done()),
        (Request::Close, Some(Processes), Action::Close(R::Close), done()),
        (Request::Calc, Some(Processes), Action::Close(R::Toggle), done()),
        (Request::Windows, Some(Processes), Action::OpenWindows, done()),
        (Request::Clipboard, Some(Processes), Action::OpenClipboard, done()),
        (Request::Tools, Some(Processes), Action::OpenTools, done()),
        (dmenu(), Some(Processes), script.clone(), None),
        (Request::Toggle, Some(Tools), Action::Close(R::Toggle), done()),
        (Request::Close, Some(Tools), Action::Close(R::Close), done()),
        (Request::Calc, Some(Tools), Action::Close(R::Toggle), done()),
        (Request::Windows, Some(Tools), Action::OpenWindows, done()),
        (Request::Clipboard, Some(Tools), Action::OpenClipboard, done()),
        (dmenu(), Some(Tools), script.clone(), None),
        (Request::Toggle, Some(Clipboard), Action::Close(R::Toggle), done()),
        (Request::Close, Some(Clipboard), Action::Close(R::Close), done()),
        (Request::Calc, Some(Clipboard), Action::Close(R::Toggle), done()),
        (Request::Windows, Some(Clipboard), Action::OpenWindows, done()),
        (dmenu(), Some(Clipboard), script.clone(), None),
        (Request::Calc, None, Action::OpenCalc, done()),
        (Request::Calc, Some(Apps), Action::Close(R::Toggle), done()),
        (Request::Calc, Some(Script), Action::Close(R::Toggle), done()),
        (Request::Calc, Some(Switcher), Action::Close(R::Toggle), done()),
        (Request::Windows, None, Action::OpenWindows, done()),
        (Request::Windows, Some(Apps), Action::OpenWindows, done()),
        (Request::Windows, Some(Script), Action::OpenWindows, done()),
        (Request::Windows, Some(Switcher), Action::StepWindows, done()),
        (Request::Quick(QuickVerb::Sound), Some(Apps), not_ours(), refused()),
        (Request::Timer(TimerVerb::Popup), Some(Apps), not_ours(), refused()),
        (Request::Timer(TimerVerb::Start(60)), None, not_ours(), refused()),
        (Request::Outputs, None, not_ours(), refused()),
        (Request::OutputsTry(String::new()), Some(Script), not_ours(), refused()),
        (Request::OutputsKeep, None, not_ours(), refused()),
        (Request::OutputsRevert, Some(Switcher), not_ours(), refused()),
    ];
    for (request, open, action, reply) in rows {
        let label = format!("{request:?} while {open:?}");
        assert_eq!(decide(request, open, PAST_DEBOUNCE), (action, reply), "{label}");
    }
}

/// A `--windows` within `TOGGLE_DEBOUNCE` of the switcher's own open is Hyprland's press-bind
/// refire and is ignored (still answered Done), so the previous window stays selected; past it
/// every repeat steps, however close to the last one (the time counts from the open, not from
/// the last step).
#[test]
fn a_repeated_windows_steps_past_the_debounce_only() {
    let switcher = Some(Opened::Switcher);
    assert_eq!(decide(Request::Windows, switcher, Duration::from_millis(10)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Windows, switcher, Duration::from_millis(249)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Windows, switcher, TOGGLE_DEBOUNCE), (Action::StepWindows, Some(Reply::Done)));
    assert_eq!(decide(Request::Windows, switcher, Duration::from_millis(300)), (Action::StepWindows, Some(Reply::Done)));
    assert_eq!(
        decide(Request::Windows, switcher, Duration::from_millis(310)),
        (Action::StepWindows, Some(Reply::Done)),
        "10 ms after the last step: steps again"
    );
}

/// `--clipboard` toggles the history, ignoring a press-bind refire inside the debounce, and
/// replaces any other open launcher (the state becomes the history).
#[test]
fn clipboard_toggles_with_the_debounce_and_replaces_others() {
    let open = Some(Opened::Clipboard);
    assert_eq!(decide(Request::Clipboard, open, Duration::from_millis(10)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Clipboard, open, Duration::from_millis(300)), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    for other in [Opened::Apps, Opened::Script, Opened::Switcher] {
        for since in [Duration::from_millis(10), PAST_DEBOUNCE] {
            assert_eq!(decide(Request::Clipboard, Some(other), since), (Action::OpenClipboard, Some(Reply::Done)), "{other:?}");
        }
    }
    assert_eq!(open_after(Some(Opened::Apps), &Action::OpenClipboard), open);
    let model = Launcher::for_clipboard(LauncherConfig::default(), vec![]);
    assert_eq!(opened(&model), Opened::Clipboard);
    assert_eq!(opened(&apps_model()), Opened::Apps);
}

/// `--windows` replaces another launcher (as a script does); the state becomes the switcher.
#[test]
fn windows_replaces_another_launcher() {
    for open in [Opened::Apps, Opened::Script] {
        let (action, reply) = decide(Request::Windows, Some(open), Duration::from_millis(10));
        assert_eq!((action.clone(), reply), (Action::OpenWindows, Some(Reply::Done)), "{open:?}");
        assert_eq!(open_after(Some(open), &action), Some(Opened::Switcher));
    }
    assert_eq!(open_after(Some(Opened::Script), &Action::OpenWindows), Some(Opened::Switcher));
    assert_eq!(open_after(Some(Opened::Switcher), &Action::StepWindows), Some(Opened::Switcher), "a step keeps the state");
}

/// A Toggle closes a switcher as it closes an app launcher.
#[test]
fn toggle_closes_a_switcher_as_an_app_launcher() {
    let model = Launcher::for_windows(LauncherConfig::default(), vec![]);
    assert_eq!(opened(&model), Opened::Switcher);
    assert_eq!(decide(Request::Toggle, Some(opened(&model)), PAST_DEBOUNCE), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    assert_eq!(opened(&Launcher::for_calc(LauncherConfig::default())), Opened::Apps, "the calculator counts as Apps");
}

/// `--calc` opens the calculator; a second one closes it, unless it is the press-bind refire
/// inside the debounce window (ignored, still answered Done). A plain Toggle closes an open
/// calculator, which the app launcher's open state stands for.
#[test]
fn a_second_calc_closes_the_calculator_unless_debounced() {
    let (action, reply) = decide(Request::Calc, None, Duration::ZERO);
    assert_eq!((action.clone(), reply), (Action::OpenCalc, Some(Reply::Done)));
    assert_eq!(open_after(None, &action), Some(Opened::Apps), "no script: the apps' state");
    let open = open_after(None, &action);
    assert_eq!(decide(Request::Calc, open, Duration::from_millis(100)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Calc, open, PAST_DEBOUNCE), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    assert_eq!(decide(Request::Toggle, open, PAST_DEBOUNCE), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    assert_eq!(decide(Request::Toggle, open, Duration::from_millis(100)), (Action::Nothing, Some(Reply::Done)));
}

/// A scan's catalog or a source's entries (the previous open's, still in flight) never go to a
/// calculator or a script menu: neither has a list to feed.
#[test]
fn a_calculator_takes_no_scan_delivery() {
    assert!(takes_scan_deliveries(&apps_model()));
    assert!(!takes_scan_deliveries(&script_model()));
    assert!(!takes_scan_deliveries(&Launcher::for_calc(LauncherConfig::default())));
}

/// A Toggle arriving less than `TOGGLE_DEBOUNCE` after the open is the
/// Hyprland press-bind refire: it must
/// be ignored, not close the box right back — but the socket still
/// replies Done, so `alpheus-launch` exits 0.
#[test]
fn a_toggle_within_the_debounce_window_is_ignored_but_still_acked() {
    let (action, reply) = decide(Request::Toggle, Some(Opened::Apps), Duration::from_millis(100));
    assert_eq!(action, Action::Nothing, "the Hyprland press-bind refire must not close the box");
    assert_eq!(reply, Some(Reply::Done), "alpheus-launch must still exit 0");
}

/// Past the debounce window, a Toggle is a real one again and closes.
#[test]
fn a_toggle_past_the_debounce_window_closes() {
    let (action, reply) = decide(Request::Toggle, Some(Opened::Apps), Duration::from_millis(300));
    assert_eq!(action, Action::Close(CloseReason::Toggle));
    assert_eq!(reply, Some(Reply::Done));
}

/// Two Toggles in a row are the exact shape of the Hyprland press-bind refire, which would
/// otherwise open the box and close it again at once: the quick second Toggle is swallowed and
/// the box stays open; only once `TOGGLE_DEBOUNCE` has elapsed does a Toggle close it.
#[test]
fn toggle_twice_quickly_is_debounced_and_leaves_it_open() {
    let (action, reply) = decide(Request::Toggle, None, Duration::ZERO);
    assert_eq!(reply, Some(Reply::Done));
    let open = open_after(None, &action);
    assert_eq!(open, Some(Opened::Apps));
    let (action, reply) = decide(Request::Toggle, open, Duration::from_millis(100));
    assert_eq!(reply, Some(Reply::Done));
    assert_eq!(open_after(open, &action), open, "the second, quick Toggle changes nothing");
    let (action, _) = decide(Request::Toggle, open, PAST_DEBOUNCE);
    assert_eq!(open_after(open, &action), None, "a Toggle once the window has passed closes it");
}

#[test]
fn a_dmenu_replaces_an_app_launcher_and_a_second_dmenu_is_busy() {
    let (action, reply) = decide(dmenu(), Some(Opened::Apps), PAST_DEBOUNCE);
    assert!(matches!(action, Action::OpenScript { .. }) && reply.is_none(), "the connection is kept for the answer");
    let open = open_after(Some(Opened::Apps), &action);
    assert_eq!(open, Some(Opened::Script));
    let (action, reply) = decide(dmenu(), open, PAST_DEBOUNCE);
    assert_eq!((action.clone(), reply), (Action::Nothing, Some(Reply::Busy)));
    assert_eq!(open_after(open, &action), Some(Opened::Script), "the first script menu stays open");
}

#[test]
fn a_dmenus_flags_reach_the_menu() {
    let flags = DmenuFlags { index: true, password: true, visible: Some(2) };
    let (action, _) = decide(Request::Dmenu { prompt: None, lines: vec![], flags }, None, PAST_DEBOUNCE);
    assert_eq!(action, Action::OpenScript { prompt: None, lines: vec![], flags });
}

#[test]
fn a_stale_catalog_is_ignored_once_the_open_launcher_has_its_own() {
    assert!(catalog_is_current(Some((3, true)), 3), "its own, matching generation");
    assert!(!catalog_is_current(Some((3, true)), 2), "already fed its own: a scan from a previous open is stale");
    assert!(!catalog_is_current(None, 3), "closed: nobody to give it to");
}

/// Closed and reopened (generation 3) while the previous
/// open's scan (generation 2) is still running — `spawn_scan` refused a
/// second one (`WouldBlock`, `launcher_open_apps`), so generation 3 has
/// no scan of its own in flight. Whatever catalog arrives next is
/// adopted, whichever generation it carries: `spawn_scan` allows only
/// one scan at a time, so it can only be that same in-flight one.
#[test]
fn a_quick_reopen_during_a_scan_adopts_the_in_flight_catalog() {
    assert!(catalog_is_current(Some((3, false)), 2), "no catalog of its own yet: adopts the in-flight scan's result");
    assert!(catalog_is_current(Some((3, false)), 99), "whatever generation it carries");
    assert!(catalog_is_current(Some((3, false)), 3), "its own generation too, obviously");
}

#[test]
fn entries_follow_the_catalog_rule_on_an_app_launcher_only() {
    assert!(entries_are_current(Some((3, false)), true, 3), "its own open");
    assert!(entries_are_current(Some((3, false)), true, 2), "no entries yet: adopts the run in flight");
    assert!(!entries_are_current(Some((3, true)), true, 2), "already fed: a previous open's run is stale");
    assert!(!entries_are_current(None, false, 3), "closed");
    assert!(!entries_are_current(Some((3, false)), false, 3), "a script menu has no use for entries");
}

#[test]
fn launcher_toml_invalid_gives_defaults_and_one_log_line_per_open() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-config-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut lines = Vec::new();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |m| lines.push(m.to_string())), LauncherConfig::default());
    assert!(lines.is_empty(), "absent: defaults, no message");
    std::fs::write(dir.join("launcher.toml"), "rows = \"many\"\n").unwrap();
    for _ in 0..2 {
        let mut config = read_config(&dir, &toml::Table::new(), &mut |m| lines.push(m.to_string()));
        assert!(config.ignored.take().is_some(), "said on the help line too");
        assert_eq!(config, LauncherConfig::default());
    }
    assert_eq!(lines.len(), 2, "one line per open, read again each time: {lines:?}");
    assert!(lines.iter().all(|l| l.contains("launcher.toml")), "{lines:?}");
    std::fs::write(dir.join("launcher.toml"), "rows = 5\n").unwrap();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).rows, 5, "changes apply at the next open");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An invalid launcher.toml is also said on screen (`LauncherConfig::ignored`, the help line): the
/// file, that it is ignored, and the error with its line, without the list of every valid key.
#[test]
fn read_config_says_an_ignored_file() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-ignored-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).ignored, None, "absent");
    std::fs::write(dir.join("launcher.toml"), "rows = 5\n").unwrap();
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).ignored, None, "valid");
    std::fs::write(dir.join("launcher.toml"), "\nrowz = 3\n").unwrap();
    let said = read_config(&dir, &toml::Table::new(), &mut |_| {}).ignored.expect("invalid");
    assert!(
        said.starts_with("launcher.toml ignored: unknown field `rowz`") && said.ends_with(", line 2") && !said.contains("expected"),
        "{said}"
    );
    // With values saved from the control center over the file, the file's error is still said.
    let over = read_config(&dir, &saved("rows = 4"), &mut |_| {}).ignored;
    assert_eq!(over.as_deref(), Some(said.as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_config_logs_the_notes() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-notes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = (0..17).map(|i| format!("[[tools.category]]\nname = \"c{i}\"\n")).collect();
    std::fs::write(dir.join("launcher.toml"), text).unwrap();
    for _ in 0..2 {
        let mut lines = Vec::new();
        let config = read_config(&dir, &toml::Table::new(), &mut |m| lines.push(m.to_string()));
        assert_eq!(config.tools.categories.len(), 16);
        assert_eq!(lines, ["tools: 17 categories in launcher.toml, the first 16 kept"], "once per open, counts only");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--tools` toggles the menu, ignoring a press-bind refire inside the debounce,
/// and replaces any other open launcher.
#[test]
fn tools_toggles_with_the_debounce_and_replaces_others() {
    let open = Some(Opened::Tools);
    assert_eq!(decide(Request::Tools, open, Duration::from_millis(10)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Tools, open, Duration::from_millis(249)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Tools, open, TOGGLE_DEBOUNCE), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    for other in [Opened::Apps, Opened::Script, Opened::Switcher, Opened::Clipboard] {
        for since in [Duration::from_millis(10), PAST_DEBOUNCE] {
            assert_eq!(decide(Request::Tools, Some(other), since), (Action::OpenTools, Some(Reply::Done)), "{other:?}");
        }
    }
    assert_eq!(open_after(None, &Action::OpenTools), Some(Opened::Tools));
}

/// `--kill` toggles the list, ignoring a press-bind refire inside the debounce, and replaces any
/// other open launcher; a model in the kill-list mode is the one it closes.
#[test]
fn kill_toggles_with_the_debounce_and_replaces_others() {
    let open = Some(Opened::Processes);
    assert_eq!(decide(Request::Kill, open, Duration::from_millis(10)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Kill, open, TOGGLE_DEBOUNCE), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    for other in [Opened::Apps, Opened::Script, Opened::Switcher, Opened::Clipboard, Opened::Tools] {
        assert_eq!(decide(Request::Kill, Some(other), Duration::from_millis(10)), (Action::OpenProcesses, Some(Reply::Done)), "{other:?}");
    }
    assert_eq!(open_after(None, &Action::OpenProcesses), open);
    assert_eq!(opened(&Launcher::for_processes(LauncherConfig::default(), vec![])), Opened::Processes);
}

/// A second `--binds` inside the debounce is a press-bind refire: ignored, still answered Done.
#[test]
fn a_repeated_binds_inside_the_debounce_is_ignored() {
    let open = Some(Opened::Binds);
    assert_eq!(decide(Request::Binds, open, Duration::from_millis(10)), (Action::Nothing, Some(Reply::Done)));
    assert_eq!(decide(Request::Binds, open, PAST_DEBOUNCE), (Action::Close(CloseReason::Toggle), Some(Reply::Done)));
    assert_eq!(open_after(None, &Action::OpenBinds), open);
}

/// A Tools model on the Keybindings level is `Opened::Binds`, wherever the level was opened from.
#[test]
fn a_tools_model_at_its_binds_level_is_opened_binds() {
    use crate::features::tools::Binds;
    use crate::features::tools::{Catalog, Context};
    let config = LauncherConfig::default();
    let context = Context { binds: true, ..Context::default() };
    let catalog = Catalog::build(&config.tools, &context, &mut |_| {});
    let mut m = Launcher::for_tools(config, catalog, History::empty(200), 0);
    assert_eq!(opened(&m), Opened::Tools);
    m.open_binds_alone(Binds::default());
    assert_eq!(opened(&m), Opened::Binds);
}

/// A Mod+Space open that jumped into the Tools mode is one `--tools` closes; a `--tools` open too.
#[test]
fn a_model_in_the_tools_mode_is_opened_tools() {
    use crate::features::tools::{Catalog, Context};
    let config = LauncherConfig::default();
    let catalog = || Catalog::build(&config.tools, &Context::default(), &mut |_| {});
    let only = Launcher::for_tools(config.clone(), catalog(), History::empty(200), 0);
    assert_eq!(opened(&only), Opened::Tools);
    let mut m = apps_model();
    assert_eq!(opened(&m), Opened::Apps);
    m.set_tools(catalog());
    m.key(crate::keys::Key::Char('/'));
    assert_eq!(opened(&m), Opened::Tools);
    m.key(crate::keys::Key::Backspace);
    assert_eq!(opened(&m), Opened::Apps);
}

fn apps_model() -> Launcher {
    Launcher::for_apps(LauncherConfig::default(), Vec::new(), History::empty(200), 0)
}

fn script_model() -> Launcher {
    Launcher::for_script(LauncherConfig::default(), None, vec!["a".into()])
}

/// Deliveries follow how the open began, not its mode. A Mod+Space open that jumped into the
/// Tools menu keeps the catalog, the source entries and the windows for the way back; a
/// `--tools` open takes none.
#[test]
fn an_apps_open_keeps_its_deliveries_in_tools() {
    use crate::features::tools::{Catalog, Context};
    let config = LauncherConfig::default();
    let catalog = Catalog::build(&config.tools, &Context::default(), &mut |_| {});
    let mut m = Launcher::for_apps(config.clone(), Vec::new(), History::empty(200), 0);
    m.set_tools(Catalog::build(&config.tools, &Context::default(), &mut |_| {}));
    m.key(crate::keys::Key::Char('/'));
    assert_eq!(m.mode, crate::features::launcher::matching::Mode::Tools);
    assert!(takes_scan_deliveries(&m), "the jump keeps them");
    assert!(feeds_windows(Some(&m)));
    let only = Launcher::for_tools(config, catalog, History::empty(200), 0);
    assert!(!takes_scan_deliveries(&only), "a --tools open takes none");
    assert!(!feeds_windows(Some(&only)));
}

#[test]
fn a_switcher_takes_no_scan_delivery_but_is_fed_windows() {
    let m = Launcher::for_windows(LauncherConfig::default(), vec![]);
    assert!(!takes_scan_deliveries(&m));
    assert!(feeds_windows(Some(&m)));
}

#[test]
fn only_an_open_app_launcher_is_fed_windows() {
    assert!(!feeds_windows(None), "closed: nobody to feed");
    assert!(feeds_windows(Some(&apps_model())));
    assert!(!feeds_windows(Some(&script_model())), "a script menu has nothing to rank windows against");
}

fn toplevel(selector: &str) -> Toplevel {
    Toplevel { selector: selector.into(), class: "c".into(), title: "t".into(), workspace: "1".into(), focused: false, pid: None }
}

#[test]
fn set_windows_is_skipped_when_nothing_changed() {
    let a = vec![toplevel("id:1")];
    assert!(!windows_changed(&a, &a.clone()), "the same list fed again: no re-rank");
    let b = vec![toplevel("id:2")];
    assert!(windows_changed(&a, &b), "a real change: must re-rank");
    assert!(windows_changed(&[], &a), "windows appearing for the first time: a real change");
}

/// Checks `scan_failure_message`'s format string only; it says nothing about WHEN a scan refusal
/// is shown. That behaviour (box stays open, no retry, shown only when warranted) is
/// `scan_refusal_is_an_error`, tested below.
#[test]
fn scan_failure_message_formats_the_io_error() {
    let e = io::Error::new(io::ErrorKind::WouldBlock, "the previous scan is still running");
    assert_eq!(scan_failure_message(&e), "could not scan applications: the previous scan is still running");
}

#[test]
fn a_quick_reopen_during_a_scan_shows_no_error() {
    let busy = io::ErrorKind::WouldBlock;
    assert!(!scan_refusal_is_an_error(busy, None), "no scan known to be running yet: wait quietly");
    assert!(
        !scan_refusal_is_an_error(busy, Some(SCAN_STUCK_AFTER - Duration::from_millis(1))),
        "still well within a normal scan's time: not an error"
    );
}

#[test]
fn a_scan_stuck_long_enough_is_shown_as_an_error() {
    let busy = io::ErrorKind::WouldBlock;
    assert!(scan_refusal_is_an_error(busy, Some(SCAN_STUCK_AFTER)), "run for SCAN_STUCK_AFTER: likely a hung mount");
    assert!(scan_refusal_is_an_error(busy, Some(SCAN_STUCK_AFTER + Duration::from_secs(60))));
}

#[test]
fn any_other_scan_refusal_is_always_an_error() {
    assert!(scan_refusal_is_an_error(io::ErrorKind::Other, None), "not WouldBlock: shown right away, whatever `running_for`");
    assert!(scan_refusal_is_an_error(io::ErrorKind::PermissionDenied, Some(Duration::ZERO)));
}

/// An apps open offers the Nerd glyphs by the bar's font, as the host builds the model: the default
/// family is a Nerd Font, a plain one is not.
#[test]
fn an_apps_open_offers_nerd_glyphs_by_the_bars_font() {
    use alpheus_config::config::FontConfig;
    let open = |font: &FontConfig| apps_open_model(LauncherConfig::default(), Vec::new(), (History::empty(200), 0), font);
    assert!(open(&FontConfig::default()).nerd, "the default family is a Nerd Font");
    let plain = FontConfig { family: "DejaVu Sans Mono".into(), fallback: Vec::new(), ..FontConfig::default() };
    assert!(!open(&plain).nerd);
}

use super::scan_mail::{adopt_catalog, adopt_entries, adopt_files};
use crate::features::launcher::scan::Catalog;
use crate::features::launcher::sources::Entries;

fn recent_file(name: &str) -> crate::features::launcher::files::RecentFile {
    use crate::features::launcher::files::{FileKind, RecentFile};
    RecentFile {
        path: format!("/home/user/{name}"),
        href: format!("file:///home/user/{name}"),
        recency: 1,
        kind: FileKind::File,
        mime: None,
        remote: false,
        missing: false,
        facts: None,
    }
}

/// The recent files follow the entries' rule: the open's own generation, or any while it has none
/// yet; a later delivery of a previous open is dropped.
#[test]
fn a_stale_files_delivery_is_dropped_once_the_open_has_its_own() {
    let mut m = apps_model();
    assert!(m.recent.is_none());
    assert!(adopt_files(&mut m, 3, 2, vec![recent_file("a")]), "none yet: adopts the run in flight");
    assert_eq!(m.recent.as_ref().map(Vec::len), Some(1));
    assert!(!adopt_files(&mut m, 3, 2, vec![recent_file("b"), recent_file("c")]), "already fed: a previous open's is stale");
    assert_eq!(m.recent.as_ref().map(Vec::len), Some(1), "unchanged");
    assert!(adopt_files(&mut m, 3, 3, vec![recent_file("d"), recent_file("e")]), "its own generation");
    assert_eq!(m.recent.as_ref().map(Vec::len), Some(2));
    let mut script = script_model();
    assert!(!adopt_files(&mut script, 3, 3, vec![recent_file("a")]), "a script menu takes none");
    assert!(script.recent.is_none());
}

/// A catalog is given to the open app launcher it is for: a later one of a previous open is stale,
/// and a script menu takes none.
#[test]
fn a_catalog_is_adopted_by_the_open_it_is_for_and_a_stale_one_is_dropped() {
    let mut m = apps_model();
    assert!(m.catalog.is_none());
    assert!(adopt_catalog(&mut m, 3, 2, Catalog::default()), "none yet: adopts the scan in flight");
    assert!(m.catalog.is_some());
    assert!(!adopt_catalog(&mut m, 3, 2, Catalog::default()), "already fed: a previous open's is stale");
    assert!(adopt_catalog(&mut m, 3, 3, Catalog::default()), "its own generation");
    let mut script = script_model();
    assert!(!adopt_catalog(&mut script, 3, 3, Catalog::default()), "a script menu takes none");
    assert!(script.catalog.is_none());
}

/// The source entries follow the same rule, on an app launcher only.
#[test]
fn the_source_entries_are_adopted_under_the_catalogs_rule() {
    let entries = || Entries { sources: Vec::new(), items: Vec::new() };
    let mut m = apps_model();
    assert!(adopt_entries(&mut m, 3, 2, entries()), "none yet: adopts the run in flight");
    assert!(m.entries.is_some());
    assert!(!adopt_entries(&mut m, 3, 2, entries()), "already fed: stale");
    let mut script = script_model();
    assert!(!adopt_entries(&mut script, 3, 3, entries()), "a script menu has no use for entries");
    assert!(script.entries.is_none());
}

/// The windows reach the model only when they changed.
#[test]
fn the_windows_reach_the_model_only_when_they_changed() {
    let mut m = apps_model();
    assert!(adopt_windows(&mut m, vec![toplevel("id:1")]), "new windows");
    assert_eq!(m.windows, [toplevel("id:1")]);
    assert!(!adopt_windows(&mut m, vec![toplevel("id:1")]), "the same list fed again");
    assert!(adopt_windows(&mut m, vec![toplevel("id:2")]), "a real change");
    assert_eq!(m.windows, [toplevel("id:2")]);
}

/// A scan that failed for good leaves no `None` behind: the files are as empty as the catalog.
#[test]
fn a_failed_scan_settles_the_recent_files_too() {
    let mut m = apps_model();
    assert!(m.recent.is_none(), "scanning");
    scan_failed(&mut m, &io::Error::other("refused"));
    assert_eq!(m.recent.as_ref().map(Vec::len), Some(0), "an empty list, not still scanning");
}

fn saved(text: &str) -> toml::Table {
    text.parse().unwrap()
}

/// A launcher key set from the control center applies at the next open, over launcher.toml.
#[test]
fn saved_launcher_values_apply_at_the_next_open() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("launcher.toml"), "rows = 8\nhistory = 50\n").unwrap();
    let on_top = saved("rows = 12\n[wallpaper]\nremember = true\n");
    let c = read_config(&dir, &on_top, &mut |_| {});
    assert_eq!((c.rows, c.history, c.wallpaper.remember), (12, 50, true), "saved over the file over the default, key by key");
    std::fs::write(dir.join("launcher.toml"), "rows = 9\n").unwrap();
    assert_eq!(read_config(&dir, &on_top, &mut |_| {}).rows, 12, "a later hand edit does not unmask it");
    assert_eq!(read_config(&dir, &toml::Table::new(), &mut |_| {}).rows, 9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A saved value that no longer passes is dropped for that open, alone, and named by its key.
#[test]
fn a_saved_launcher_value_that_no_longer_passes_is_dropped_for_that_open_and_reported_stale() {
    let dir = std::env::temp_dir().join(format!("alpheus-host-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("launcher.toml"), "rows = 8\n").unwrap();
    let mut lines = Vec::new();
    let c = read_config(&dir, &saved("rows = 99\nhistory = 20\n"), &mut |m| lines.push(m.to_string()));
    assert_eq!((c.rows, c.history), (8, 20), "the bad one is dropped alone");
    assert_eq!(lines, ["settings: a saved setting was not applied: launcher.rows"], "a key name, never a value");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The saved values are in memory: the open reads launcher.toml and nothing of the settings file.
#[test]
fn the_open_reads_no_settings_file() {
    let state = alpheus_common::temp_path::TempPath::new("host-no-settings-file");
    alpheus_base::state_file::write_private(&state, "settings.toml", b"[launcher]\nrows = 12\n").unwrap();
    let (settings, _) =
        crate::features::settings::SettingsApp::at_start_with(alpheus_config::config::BarConfig::default(), &state, &mut |_| {});
    std::fs::remove_file(state.join("settings.toml")).unwrap();
    let c = read_config(&state.join("none"), &settings.saved.launcher, &mut |_| {});
    assert_eq!(c.rows, 12);
}
