use super::*;

#[test]
fn given_once_when_served() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml invalid: unknown field `modles`, expected one of `a`, line 4".into()));
    let n = c.take_bar_notice(true).expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "bar.toml ignored, defaults in use", "unknown field `modles`, line 4\nFix it, then Reload the bar (Tools)")
    );
    assert!(c.take_bar_notice(true).is_none(), "said once");
}

/// Without the daemon's own server holding the name, the notice is not taken: it waits, and goes
/// out the first time the server holds it.
#[test]
fn kept_while_not_served() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml invalid: duplicate key, line 2".into()));
    assert!(c.take_bar_notice(false).is_none(), "no server: kept");
    assert!(c.take_bar_notice(false).is_none());
    assert_eq!(c.take_bar_notice(true).map(|n| n.body).as_deref(), Some("duplicate key, line 2\nFix it, then Reload the bar (Tools)"));
}

#[test]
fn no_notice_without_an_error() {
    assert!(ConfigErrorsApp::new(None).take_bar_notice(true).is_none());
}

#[test]
fn a_click_is_said_once_per_module_and_button() {
    let mut c = ConfigErrorsApp::new(None);
    let n = c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true).expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "Could not start the command of this click", "resources · right click: not found")
    );
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true).is_none(), "said once");
    assert!(c.click_result(ModuleId::Volume, Button::Middle, Err("not found"), true).is_some(), "another click");
    assert!(c.click_result(ModuleId::Resources, Button::Right, Ok(()), true).is_none());
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("io"), true).is_some(), "again after a start");
}

#[test]
fn not_said_without_a_server_and_kept_for_later() {
    let mut c = ConfigErrorsApp::new(None);
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), false).is_none());
    assert!(c.click_result(ModuleId::Resources, Button::Right, Err("not found"), true).is_some());
}

#[test]
fn the_wheel_and_the_other_buttons_have_their_words() {
    let mut c = ConfigErrorsApp::new(None);
    let body = |c: &mut ConfigErrorsApp, b| c.click_result(ModuleId::Volume, b, Err("timeout"), true).map(|n| n.body).unwrap();
    assert_eq!(body(&mut c, Button::WheelUp), "volume · wheel up click: timeout");
    assert_eq!(body(&mut c, Button::WheelDown), "volume · wheel down click: timeout");
    assert_eq!(body(&mut c, Button::Left), "volume · left click: timeout");
    assert_eq!(body(&mut c, Button::Middle), "volume · middle click: timeout");
}
