use crate::files::action_row::{key_action, row_actions};
use crate::files::row_action::RowAction;
use crate::matching::source::Source;
use crate::state::launcher::Launcher;
use crate::testing::file;
use alpheus_config::launcher::launcher_config::LauncherConfig;
use alpheus_launcher_kit::usage::history::History;

const TWO_ACTIONS: &str = "[[file_actions]]\nname = \"Send to phone\"\nrun = [\"send\", \"{path}\"]\n\
    [[file_actions]]\nname = \"Print\"\nrun = [\"print-it\", \"{path}\"]\n";

pub(crate) fn launcher(text: &str) -> Launcher {
    let config = LauncherConfig::from_text(&format!("open = [\"opener\"]\ncopy = [\"clip-it\"]\n{text}")).unwrap();
    let mut l = Launcher::for_apps(config, vec![], History::empty(200), 1_800_000_000);
    l.set_recent(vec![file("/home/user/Documents/report.pdf", false)]);
    l
}

fn rows(l: &Launcher, source: Source) -> Vec<(String, String)> {
    row_actions(l, source).iter().map(|r| (r.label.to_string(), r.keys.join(" "))).collect()
}

#[test]
fn file_actions_in_order_with_alt_keys() {
    let l = launcher(TWO_ACTIONS);
    let rows = rows(&l, Source::File(0));
    let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(&labels[..5], ["Open", "Open folder", "Copy path", "Copy name", "Preview"]);
    assert_eq!(rows.get(5), Some(&("Send to phone".to_string(), "Alt 1".to_string())));
    assert_eq!(rows.get(6), Some(&("Print".to_string(), "Alt 2".to_string())));
    assert_eq!(rows.get(2).map(|r| r.1.as_str()), Some("Ctrl C"));
    assert_eq!(rows.get(3).map(|r| r.1.as_str()), Some("Ctrl Shift C"));
    assert_eq!(rows.len(), 7);
}

#[test]
fn an_empty_open_or_copy_hides_what_needs_them() {
    let mut l = launcher("");
    l.config.open = None;
    let labels = |l: &Launcher| rows(l, Source::File(0)).into_iter().map(|r| r.0).collect::<Vec<_>>();
    assert_eq!(labels(&l), ["Copy path", "Copy name", "Preview"], "both ways of opening use the opener");
    let mut l = launcher("");
    l.config.copy = None;
    assert_eq!(labels(&l), ["Open", "Open folder", "Preview"]);
}

#[test]
fn only_files_and_symbols_have_a_list() {
    let l = launcher("");
    assert!(row_actions(&l, Source::Calc).is_empty());
    assert!(row_actions(&l, Source::App(0)).is_empty());
}

#[test]
fn a_key_runs_what_the_list_says() {
    use alpheus_surface::keys::key::Key;
    let l = launcher(TWO_ACTIONS);
    let f = Source::File(0);
    assert_eq!(key_action(Key::Enter, f, &l), Some(RowAction::Open));
    assert_eq!(key_action(Key::CtrlEnter, f, &l), Some(RowAction::OpenFolder));
    assert_eq!(key_action(Key::CtrlC, f, &l), Some(RowAction::CopyPath));
    assert_eq!(key_action(Key::CtrlShiftC, f, &l), Some(RowAction::CopyName));
    assert_eq!(key_action(Key::Alt(2), f, &l), Some(RowAction::User(1)));
    assert_eq!(key_action(Key::Alt(3), f, &l), None, "no third action");
    assert_eq!(key_action(Key::Alt(1), Source::Calc, &l), None);
    let mut l = launcher("");
    l.config.open = None;
    assert_eq!(key_action(Key::Enter, f, &l), None, "Open is hidden without an opener");

    // Clipboard history rows offer Copy (Enter) and Send to Notes (Ctrl+K only: Ctrl+Enter pins).
    let clip = Source::Clip(0);
    let clip_rows = row_actions(&l, clip);
    assert_eq!(clip_rows.iter().map(|r| r.action).collect::<Vec<_>>(), vec![RowAction::ClipCopy, RowAction::ClipToNotes]);
    assert_eq!(key_action(Key::Enter, clip, &l), Some(RowAction::ClipCopy));
    assert_eq!(key_action(Key::CtrlEnter, clip, &l), None, "Ctrl+Enter stays the pin");
    assert_eq!(key_action(Key::CtrlC, clip, &l), None);
}
