//! Tests of the configuration errors' bubbles: said once, kept while not served, one per click.

use crate::config_errors::{config_errors_app::ConfigErrorsApp, out::Out};
use alpheus_bar::input::button::Button;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_vocab::notify::incoming::Incoming;

/// The bubble an answer says, None for nothing.
fn check(out: Out) -> Option<Incoming> {
    match out {
        Out::Nothing => None,
        Out::Notice(n) => Some(*n),
    }
}

#[test]
fn given_once_when_served() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml invalid: unknown field `modles`, expected one of `a`, line 4".into()));
    let n = check(c.take_bar_notice(true)).expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "bar.toml ignored, defaults in use", "unknown field `modles`, line 4\nFix it, then Reload the bar (Tools)")
    );
    assert!(check(c.take_bar_notice(true)).is_none(), "said once");
}

/// A `[voice]` section left in a file that is kept is said as such: not "defaults in use".
#[test]
fn a_kept_file_is_not_said_ignored() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml: the voice feature was removed: delete the [voice] section, line 7".into()));
    let n = check(c.take_bar_notice(true)).expect("first");
    assert_eq!(
        (n.summary.as_str(), n.body.as_str()),
        (
            "bar.toml: a section is ignored",
            "the voice feature was removed: delete the [voice] section, line 7\nFix it, then Reload the bar (Tools)"
        )
    );
    assert!(check(c.take_bar_notice(true)).is_none(), "said once");
}

/// Without the daemon's own server holding the name, the notice is not taken: it waits, and goes
/// out the first time the server holds it.
#[test]
fn kept_while_not_served() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml invalid: duplicate key, line 2".into()));
    assert!(check(c.take_bar_notice(false)).is_none(), "no server: kept");
    assert!(check(c.take_bar_notice(false)).is_none());
    assert_eq!(
        check(c.take_bar_notice(true)).map(|n| n.body).as_deref(),
        Some("duplicate key, line 2\nFix it, then Reload the bar (Tools)")
    );
}

#[test]
fn no_notice_without_an_error() {
    assert!(check(ConfigErrorsApp::new(None).take_bar_notice(true)).is_none());
}

/// The missing font and a wrong bar.toml are two notices: each is said, once, when served.
#[test]
fn a_missing_font_is_said_once_when_served() {
    let mut c =
        ConfigErrorsApp::new(Some("bar.toml invalid: duplicate key, line 2".into())).with_missing_font(Some("Some Nerd Font".into()));
    assert!(check(c.take_font_notice(false)).is_none(), "no server: kept");
    assert!(check(c.take_bar_notice(true)).is_some());
    let n = check(c.take_font_notice(true)).expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "Font not found, icons may be blank", "Some Nerd Font\nInstall it, then Reload the bar (Tools)")
    );
    assert!(check(c.take_font_notice(true)).is_none(), "said once");
}

#[test]
fn no_font_notice_when_the_font_is_there() {
    assert!(check(ConfigErrorsApp::new(None).take_font_notice(true)).is_none());
    assert!(check(ConfigErrorsApp::new(None).with_missing_font(None).take_font_notice(true)).is_none());
}

#[test]
fn a_click_is_said_once_per_module_and_button() {
    let mut c = ConfigErrorsApp::new(None);
    let n = check(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true)).expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "Could not start the command of this click", "resources · right click: not found")
    );
    assert!(check(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true)).is_none(), "said once");
    assert!(check(c.click_result(ModuleId::Volume, Button::Middle, Err("not found"), true)).is_some(), "another click");
    assert!(check(c.click_result(ModuleId::Resources, Button::Right, Ok(()), true)).is_none());
    assert!(check(c.click_result(ModuleId::Resources, Button::Right, Err("io"), true)).is_some(), "again after a start");
}

#[test]
fn not_said_without_a_server_and_kept_for_later() {
    let mut c = ConfigErrorsApp::new(None);
    assert!(check(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), false)).is_none());
    assert!(check(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true)).is_some());
}

#[test]
fn a_missing_terminal_is_said_once_until_one_starts() {
    let mut c = ConfigErrorsApp::new(None);
    let n = check(c.terminal(Err("foot"), true)).expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "Control center: no terminal to open it in", "foot not found")
    );
    assert!(check(c.terminal(Err("foot"), true)).is_none(), "said once");
    assert!(check(c.terminal(Ok(()), true)).is_none(), "a start says nothing");
    assert!(check(c.terminal(Err("foot"), true)).is_some(), "again after a start");
}

#[test]
fn a_missing_terminal_waits_for_a_server() {
    let mut c = ConfigErrorsApp::new(None);
    assert!(check(c.terminal(Err("foot"), false)).is_none());
    assert!(check(c.terminal(Err("foot"), true)).is_some());
}

#[test]
fn the_wheel_and_the_other_buttons_have_their_words() {
    let mut c = ConfigErrorsApp::new(None);
    let body = |c: &mut ConfigErrorsApp, b| check(c.click_result(ModuleId::Volume, b, Err("timeout"), true)).map(|n| n.body).unwrap();
    assert_eq!(body(&mut c, Button::WheelUp), "volume · wheel up click: timeout");
    assert_eq!(body(&mut c, Button::WheelDown), "volume · wheel down click: timeout");
    assert_eq!(body(&mut c, Button::Left), "volume · left click: timeout");
    assert_eq!(body(&mut c, Button::Middle), "volume · middle click: timeout");
}
