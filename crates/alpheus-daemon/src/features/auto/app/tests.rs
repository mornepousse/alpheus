use super::*;
use crate::clock::LocalTime;
use crate::notify::NotifyView;
use crate::system::Sample;

/// One message of every variant. The match is exhaustive: a new variant breaks this build until
/// the list covers it.
fn every_msg() -> Vec<Msg> {
    let all = vec![
        Msg::Compositor(None),
        Msg::Clock(LocalTime { year: 2026, month: 12, day: 14, weekday: 0, hour: 9, minute: 0, second: 0 }),
        Msg::Sound(None),
        Msg::Network(None),
        Msg::Bluetooth(None),
        Msg::Battery(None),
        Msg::Profile(None),
        Msg::Wifi { open: None, state: None },
        Msg::Bt { open: None, state: None },
        Msg::Vpn { open: None, state: None },
        Msg::Units(None),
        Msg::UnitsRead,
        Msg::UserUnits(None),
        Msg::Resources(Sample::default()),
        Msg::Tray(Vec::new()),
        Msg::Media(None),
        Msg::Notifications(NotifyView { unread: 0, dnd: false, serving: true }),
        Msg::Timer(None),
    ];
    for m in &all {
        match m {
            Msg::Compositor(_)
            | Msg::Clock(_)
            | Msg::Sound(_)
            | Msg::Network(_)
            | Msg::Bluetooth(_)
            | Msg::Battery(_)
            | Msg::Profile(_)
            | Msg::Wifi { .. }
            | Msg::Bt { .. }
            | Msg::Vpn { .. }
            | Msg::Units(_)
            | Msg::UnitsRead
            | Msg::UserUnits(_)
            | Msg::Resources(_)
            | Msg::Tray(_)
            | Msg::Media(_)
            | Msg::Notifications(_)
            | Msg::Timer(_) => {}
        }
    }
    all
}

#[test]
fn nothing_configured_holds_nothing() {
    let mut auto = AutoApp::new(&BarConfig::default());
    assert!(auto.idle(), "no key, no machine");
    for m in every_msg() {
        assert!(auto.feed(&m).is_empty(), "{m:?}");
    }
}
