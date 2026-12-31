use super::super::bar::*;
use super::super::msg::*;
use crate::state::failed::Failed;
use crate::state::feed::Feed;
use alpheus_base::sys::clock::LocalTime;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::resources::readings::Resources;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::device_name::DeviceName;
use alpheus_sources::sound::sink::Sink;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::power::power_state::PowerState;

/// The system manager's count is kept (and says when it changed); the word that it
/// was read again is no state and no redraw.
#[test]
fn the_failed_count_is_kept_and_its_read_word_changes_nothing() {
    let mut b = Bar::new(BarConfig::default());
    assert_eq!(b.failed, Failed::default());
    assert!(b.apply(Msg::Units(Some(2))));
    assert_eq!(b.failed, Failed { system: Some(2), user: None });
    assert!(!b.apply(Msg::Units(Some(2))), "the same count: no redraw");
    assert!(!b.apply(Msg::UnitsRead), "a read is no change");
    assert!(b.apply(Msg::UserUnits(Some(1))));
    assert_eq!(b.failed, Failed { system: Some(2), user: Some(1) });
    assert!(!b.apply(Msg::UserUnits(Some(1))), "the same count: no redraw");
    // A count going unknown keeps the last known one (no flicker, a source down is no state).
    assert!(!b.apply(Msg::UserUnits(None)));
    assert_eq!(b.failed, Failed { system: Some(2), user: Some(1) });
    assert!(!b.apply(Msg::Units(None)));
    assert_eq!(b.failed, Failed { system: Some(2), user: Some(1) });
    assert!(b.apply(Msg::Units(Some(0))), "known again: the new value");
    let mut fresh = Bar::new(BarConfig::default());
    assert!(!fresh.apply(Msg::Units(None)) && !fresh.apply(Msg::UserUnits(None)), "unknown from the start: nothing");
    assert_eq!(fresh.failed, Failed::default());
}

const H: LocalTime = LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 };

/// The list belongs to the open panel (`quick_take` moves it there first); the bar
/// never keeps one, whatever reaches it.
#[test]
fn the_bar_never_keeps_a_sink_list() {
    let mut b = Bar::new(BarConfig::default());
    let sinks = vec![Sink { id: 99, label: "Speaker".into(), default: true }];
    let s = SoundState { sink: Some(Volume { percent: 84, muted: false }), sinks: Some(sinks), ..SoundState::default() };
    assert!(b.apply(Msg::Sound(Some(s))));
    assert!(matches!(&b.sound, Feed::Ready(s) if s.sinks.is_none()), "{:?}", b.sound);
}

#[test]
fn set_if_changed_stores_and_reports_only_a_change() {
    let mut slot = 1;
    assert!(!set_if_changed(&mut slot, 1), "same value: nothing changed");
    assert!(set_if_changed(&mut slot, 2));
    assert_eq!(slot, 2, "the new value is kept");
    assert!(!set_if_changed(&mut slot, 2));
}

#[test]
fn a_message_changes_the_state_and_says_whether_the_bar_must_repaint() {
    let mut b = Bar::new(BarConfig::default());
    assert_eq!(b.compositor, Feed::Waiting);
    assert!(b.apply(Msg::Compositor(Some(example()))));
    assert!(!b.apply(Msg::Compositor(Some(example()))), "same state: nothing to redraw");
    assert!(b.apply(Msg::Compositor(None)));
    assert_eq!(b.compositor, Feed::Down);
    assert!(!b.apply(Msg::Compositor(None)));
    assert!(b.apply(Msg::Clock(H)));
    assert!(!b.apply(Msg::Clock(H)));
    assert_eq!(b.clock, Some(H));
}

#[test]
fn a_toplevels_only_change_is_stored_without_a_redraw() {
    let mut b = Bar::new(BarConfig::default());
    assert!(b.apply(Msg::Compositor(Some(example()))));
    let mut e = example();
    e.toplevels[0].title = "vim notes.md".into();
    assert!(!b.apply(Msg::Compositor(Some(e.clone()))), "a background title: the bar draws the same");
    assert_eq!(b.compositor, Feed::Ready(e.clone()), "but the launcher's list is up to date");
    e.toplevels.pop();
    assert!(!b.apply(Msg::Compositor(Some(e.clone()))), "a window closed elsewhere: same drawing");
    e.window = None;
    assert!(b.apply(Msg::Compositor(Some(e.clone()))), "the focused window drawn: redraw");
    e.workspaces[0].windows = 3;
    assert!(b.apply(Msg::Compositor(Some(e))), "workspaces drawn: redraw");
}

/// The keyboard module draws the layout and the mode: a change of either alone redraws (Sway's
/// `input` and `mode` events change nothing else).
#[test]
fn a_layout_or_mode_only_change_redraws() {
    let mut b = Bar::new(BarConfig::default());
    assert!(b.apply(Msg::Compositor(Some(example()))));
    let mut e = example();
    e.layout = Some("French".into());
    assert!(b.apply(Msg::Compositor(Some(e.clone()))), "the layout drawn: redraw");
    e.mode = Some("resize".into());
    assert!(b.apply(Msg::Compositor(Some(e.clone()))), "the mode drawn: redraw");
    assert!(!b.apply(Msg::Compositor(Some(e))), "the same: nothing to redraw");
}

#[test]
fn system_messages_and_changes() {
    let mut b = Bar::new(BarConfig::default());
    assert_eq!((&b.sound, &b.network, &b.bluetooth, &b.battery), (&Feed::Waiting, &Feed::Waiting, &Feed::Waiting, &Feed::Waiting));
    let s = SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() };
    assert!(b.apply(Msg::Sound(Some(s.clone()))));
    assert!(!b.apply(Msg::Sound(Some(s))), "same volume: nothing to redraw");
    assert!(b.apply(Msg::Sound(None)));
    assert_eq!(b.sound, Feed::Down);
    assert!(b.apply(Msg::Network(Some(NetState::Offline))));
    assert!(!b.apply(Msg::Network(Some(NetState::Offline))));
    assert!(b.apply(Msg::Bluetooth(Some(BtState::Off))));
    assert_eq!(b.bluetooth, Feed::Ready(BtState::Off));
    assert!(b.apply(Msg::Battery(Some(PowerState::default()))));
    assert!(!b.apply(Msg::Battery(Some(PowerState::default()))));
    assert!(b.apply(Msg::Battery(None)));
    assert_eq!(b.battery, Feed::Down);
}

/// The profile is kept for the panel; nothing in the bar draws it.
#[test]
fn a_profile_change_is_kept_and_redraws_no_bar() {
    let mut b = Bar::new(BarConfig::default());
    let p = ProfileState { active: Some(Profile::Balanced), offered: Profile::ALL.to_vec() };
    assert!(!b.apply(Msg::Profile(Some(p.clone()))));
    assert_eq!(b.profile, Feed::Ready(p));
    assert!(!b.apply(Msg::Profile(None)));
    assert_eq!(b.profile, Feed::Down);
}

/// The Wi-Fi state is the open panel's (quick_take moves it there first);
/// the bar keeps nothing and redraws nothing for it.
#[test]
fn a_wifi_state_is_never_kept_nor_drawn_by_the_bar() {
    let mut b = Bar::new(BarConfig::default());
    assert!(!b.apply(Msg::Wifi { open: Some(1), state: Some(WifiState { enabled: true, device: None, stale: false }) }));
    assert!(!b.apply(Msg::Wifi { open: None, state: None }));
}

/// The Bluetooth view is the open panel's, as the Wi-Fi state is.
#[test]
fn a_bt_view_is_never_kept_nor_drawn_by_the_bar() {
    let mut b = Bar::new(BarConfig::default());
    assert!(!b.apply(Msg::Bt { open: Some(1), state: Some(BtView::default()) }));
    assert!(!b.apply(Msg::Bt { open: None, state: None }));
}

/// Quick VPN: the VPN reading is the open panel's too.
#[test]
fn a_vpn_state_is_never_kept_nor_drawn_by_the_bar() {
    let mut b = Bar::new(BarConfig::default());
    assert!(!b.apply(Msg::Vpn { open: Some(1), state: Some(VpnState::default()) }));
    assert!(!b.apply(Msg::Vpn { open: None, state: None }));
}

/// The bar draws the sink only. A microphone or label change is kept (the OSD reads
/// it from the same message) but redraws nothing.
#[test]
fn a_microphone_or_label_change_alone_does_not_redraw_the_bar() {
    let mut b = Bar::new(BarConfig::default());
    let s = SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() };
    assert!(b.apply(Msg::Sound(Some(s.clone()))));
    let mic = SoundState { source: Some(Volume { percent: 100, muted: true }), ..s.clone() };
    assert!(!b.apply(Msg::Sound(Some(mic.clone()))), "the bar draws the sink only");
    assert_eq!(b.sound, Feed::Ready(mic), "kept all the same");
    let named = |node: &str| Some(DeviceName { node: node.into(), label: node.into() });
    let switched = SoundState { sink_name: named("speaker"), ..s.clone() };
    assert!(!b.apply(Msg::Sound(Some(switched.clone()))), "another sink at the same volume: the bar draws the same");
    assert_eq!(b.sound, Feed::Ready(switched), "kept for the OSD's name card");
    let louder = SoundState { sink: Some(Volume { percent: 85, muted: false }), ..s };
    assert!(b.apply(Msg::Sound(Some(louder))), "the sink moved: redraw");
    assert!(b.apply(Msg::Sound(None)), "down: redraw");
}

/// With the OSD on and the volume module off, the bar draws no sound at all, so no
/// sound message re-lays it out (the OSD alone keeps pw-dump running).
#[test]
fn without_the_volume_module_a_sound_change_never_redraws_the_bar() {
    let mut config = BarConfig::default();
    config.modules.retain(|m| *m != ModuleId::Volume);
    assert!(config.modules.contains(&ModuleId::Osd));
    let mut b = Bar::new(config);
    let s = SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() };
    assert!(!b.apply(Msg::Sound(Some(s.clone()))), "the first state");
    let louder = SoundState { sink: Some(Volume { percent: 90, muted: true }), ..s };
    assert!(!b.apply(Msg::Sound(Some(louder.clone()))), "the sink moved");
    assert_eq!(b.sound, Feed::Ready(louder), "kept all the same");
    assert!(!b.apply(Msg::Sound(None)), "down");
}

#[test]
fn a_repeated_sample_is_not_a_change() {
    let mut r = Resources::default();
    let s = Sample { cpu: Some(12), memory: Some(61), temperature: Some(45), ..Sample::default() };
    assert!(r.push(s), "the first reading");
    assert!(!r.push(s), "the same reading again: nothing to redraw");
    assert!(r.push(Sample { cpu: Some(13), ..s }), "the CPU moved");
    let mut b = Bar::new(BarConfig::default());
    assert!(b.apply(Msg::Resources(s)));
    assert!(!b.apply(Msg::Resources(s)));
    assert_eq!(b.resources.history.len(), 2, "both stored, though the second changed nothing");
}

#[test]
fn media_message_redraws_only_on_change() {
    use alpheus_vocab::media::media_view::MediaView;
    let song = |playing| Some(MediaView { playing, title: "Bohemian Rhapsody".into() });
    let mut b = Bar::new(BarConfig::default());
    assert_eq!(b.media, None, "nothing at start");
    assert!(!b.apply(Msg::Media(None)), "still nothing: no redraw");
    assert!(b.apply(Msg::Media(song(true))));
    assert!(!b.apply(Msg::Media(song(true))), "the same mark and title: no redraw");
    assert!(b.apply(Msg::Media(song(false))), "paused: the mark changes");
    assert_eq!(b.media, song(false));
    assert!(b.apply(Msg::Media(None)), "the last player left");
    assert_eq!(b.media, None);
}

#[test]
fn a_timer_message_redraws_only_on_change() {
    use alpheus_vocab::timer::{chip_look::ChipLook, timer_chip::DONE, timer_chip::TIMER, timer_chip::TimerChip};
    let chip = |text: Option<&str>| Some(TimerChip { glyph: TIMER, text: text.map(str::to_string), look: ChipLook::Running });
    let mut b = Bar::new(BarConfig::default());
    assert_eq!(b.timer, None, "nothing at start");
    assert!(!b.apply(Msg::Timer(None)), "still nothing: no redraw");
    assert!(b.apply(Msg::Timer(chip(Some("25m")))));
    assert!(!b.apply(Msg::Timer(chip(Some("25m")))), "the same chip: no redraw");
    assert!(b.apply(Msg::Timer(chip(Some("24m")))), "a minute later");
    assert_eq!(b.timer, chip(Some("24m")));
    let done = Some(TimerChip { glyph: DONE, text: Some("done".into()), look: ChipLook::Done });
    assert!(b.apply(Msg::Timer(done)));
    assert!(b.apply(Msg::Timer(None)), "hidden");
    assert_eq!(b.timer, None);
}

#[test]
fn notifications_message_redraws_only_on_change() {
    use alpheus_vocab::notify::notify_view::NotifyView;
    let v = |unread| NotifyView { unread, dnd: false, serving: true };
    let mut b = Bar::new(BarConfig::default());
    assert_eq!(b.notifications, None, "nothing heard at start: no bell");
    assert!(b.apply(Msg::Notifications(v(0))), "the first word shows the bell");
    assert!(!b.apply(Msg::Notifications(v(0))), "the same view: no redraw");
    assert!(b.apply(Msg::Notifications(v(2))));
    assert!(b.apply(Msg::Notifications(NotifyView { dnd: true, ..v(2) })));
    assert_eq!(b.notifications, Some(NotifyView { unread: 2, dnd: true, serving: true }));
}

#[test]
fn custom_message_redraws_only_on_change() {
    use crate::state::custom::CustomSlot;
    use alpheus_ipc::launcher_ipc::verbs::custom::CustomHue;
    let slot = |text: &str| CustomSlot {
        id: "weather".into(),
        icon: Some('W'),
        text: text.into(),
        hue: Some(CustomHue::Cyan),
        tooltip: String::new(),
    };
    let mut b = Bar::new(BarConfig::default());
    assert!(b.custom.is_empty());
    assert!(!b.apply(Msg::Custom(Vec::new())), "still empty: no redraw");
    assert!(b.apply(Msg::Custom(vec![slot("18C")])));
    assert!(!b.apply(Msg::Custom(vec![slot("18C")])), "unchanged: no redraw");
    assert!(b.apply(Msg::Custom(vec![slot("19C")])));
    assert!(b.apply(Msg::Custom(Vec::new())), "cleared");
    assert!(b.custom.is_empty());
}

#[test]
fn tray_message_redraws_only_on_change() {
    use alpheus_sources::session::tray::icon::Icon;
    use alpheus_sources::session::tray::item_key::ItemKey;
    use alpheus_sources::session::tray::status::Status;
    use alpheus_sources::session::tray::tray_icon::TrayIcon;
    let icon = |c: char, status| TrayIcon {
        key: ItemKey { owner: ":1.7".into(), path: "/StatusNotifierItem".into() },
        icon: Icon::Letter(c),
        status,
    };
    let mut b = Bar::new(BarConfig::default());
    assert!(b.tray.is_empty(), "empty at start");
    assert!(!b.apply(Msg::Tray(vec![])), "still empty: nothing to redraw");
    assert!(b.apply(Msg::Tray(vec![icon('N', Status::Active)])));
    assert!(!b.apply(Msg::Tray(vec![icon('N', Status::Active)])), "same icons: nothing to redraw");
    assert!(b.apply(Msg::Tray(vec![icon('N', Status::NeedsAttention)])), "a status change redraws");
    assert_eq!(b.tray, vec![icon('N', Status::NeedsAttention)]);
    assert!(b.apply(Msg::Tray(vec![])));
    assert!(b.tray.is_empty());
}
