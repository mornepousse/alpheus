//! Tests of the notices' summaries and bodies.

use crate::shield::notice_kind::NoticeKind;
use crate::shield::notice_kind::notice;
use alpheus_config::commands::shield_config::ShieldConfig;

#[test]
fn shield_failures_read_command_failed() {
    let c = ShieldConfig::default();
    assert_eq!(notice(&NoticeKind::SwitchFailed, &c).1, "Command failed");
    assert_eq!(notice(&NoticeKind::AllowFailed, &c).1, "Command failed");
}

#[test]
fn each_notice_has_its_summary_and_body() {
    let c = ShieldConfig::default();
    assert_eq!(notice(&NoticeKind::On, &c), ("Shield on".into(), "Protections for public networks are on.".into()));
    assert_eq!(notice(&NoticeKind::Off, &c), ("Shield off".into(), "Back to the usual settings.".into()));
    let c = ShieldConfig { on_text: Some("Up".into()), off_text: Some("Down".into()), ..Default::default() };
    assert_eq!(notice(&NoticeKind::On, &c).1, "Up");
    assert_eq!(notice(&NoticeKind::Off, &c).1, "Down");
    assert_eq!(notice(&NoticeKind::SwitchFailed, &c), ("Shield unchanged".into(), "Command failed".into()));
    assert_eq!(notice(&NoticeKind::Allowed("Test Stick".into()), &c), ("USB device allowed".into(), "Test Stick".into()));
    assert_eq!(notice(&NoticeKind::AllowFailed, &c), ("USB device not allowed".into(), "Command failed".into()));
    assert_eq!(notice(&NoticeKind::NothingBlocked, &c).0, "No blocked USB device");
}
