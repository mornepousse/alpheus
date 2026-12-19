use super::*;

#[test]
fn given_once_when_served() {
    let mut c = ConfigErrorsApp::new(Some("bar.toml invalid: unknown field `modles`, expected one of `a`, line 4".into()));
    let n = c.take_bar_notice().expect("first");
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str()),
        ("alpheus", "bar.toml ignored, defaults in use", "unknown field `modles`, line 4")
    );
    assert!(c.take_bar_notice().is_none(), "said once");
}

#[test]
fn no_notice_without_an_error() {
    assert!(ConfigErrorsApp::new(None).take_bar_notice().is_none());
}
