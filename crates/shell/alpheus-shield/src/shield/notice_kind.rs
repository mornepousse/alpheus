//! `NoticeKind`, the notices Shield gives, and each one's summary and body.

use alpheus_config::commands::shield_config::ShieldConfig;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;

/// The notices' kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeKind {
    On,
    Off,
    SwitchFailed,
    Allowed(String),
    AllowFailed,
    NothingBlocked,
}

/// A notice as the server takes it: app `alpheus`, normal urgency, the server's default timeout.
pub fn incoming(kind: &NoticeKind, config: &ShieldConfig) -> Incoming {
    let (summary, body) = notice(kind, config);
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary,
        body,
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
        value: None,
    }
}

/// A notice's summary and body.
pub fn notice(kind: &NoticeKind, config: &ShieldConfig) -> (String, String) {
    const FAILED: &str = "Command failed";
    let (summary, body) = match kind {
        NoticeKind::On => ("Shield on", config.on_body()),
        NoticeKind::Off => ("Shield off", config.off_body()),
        NoticeKind::SwitchFailed => ("Shield unchanged", FAILED),
        // The one notice whose body is not a fixed text: the device's cleaned name.
        NoticeKind::Allowed(name) => return ("USB device allowed".into(), name.clone()),
        NoticeKind::AllowFailed => ("USB device not allowed", FAILED),
        NoticeKind::NothingBlocked => ("No blocked USB device", ""),
    };
    (summary.into(), body.into())
}
