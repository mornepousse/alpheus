//! Which styles space their modules with separators or by zone, and what `calm` keeps still.

use super::super::spacing::*;
use super::segments::SUN;
use crate::layout::grid::Grid;
use crate::state::bar::Bar;
use crate::state::msg::Msg;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::session::tray::glyphs::STEAM;
use alpheus_sources::session::tray::icon::Icon;
use alpheus_sources::session::tray::item_key::ItemKey;
use alpheus_sources::session::tray::status::Status;
use alpheus_sources::session::tray::tray_icon::TrayIcon;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::peripheral::Peripheral;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::timer::chip_look::ChipLook;
use alpheus_vocab::timer::timer_chip::{TIMER, TimerChip};

const VOLUME_MARKS: [char; 4] = ['\u{f057f}', '\u{f0580}', '\u{f057e}', '\u{f0581}'];
const BATTERY_CHARGING: char = '\u{f008b}';
const BLUETOOTH: char = '\u{f00b1}';
const MEDIA_PLAYING: char = '\u{f040a}';
const RESOURCES: char = '\u{f061a}';
const ETHERNET: char = '\u{f0200}';

#[test]
fn the_vpn_the_peripherals_and_the_custom_slots_move() {
    for module in [ModuleId::Vpn, ModuleId::Peripherals, ModuleId::Custom] {
        assert_eq!(zone(module), Zone::Moving, "{module:?}");
    }
}

#[test]
fn only_flat_uses_separators_and_only_calm_spaces_by_zone() {
    for style in BarStyle::ALL {
        let want = match style {
            BarStyle::Flat => Spacing::Separators,
            BarStyle::Calm => Spacing::Zones,
            _ => Spacing::Blocks,
        };
        assert_eq!(spacing(style), want, "{style:?}");
    }
}

fn sound(percent: u8, muted: bool) -> Msg {
    Msg::Sound(Some(SoundState { sink: Some(Volume { percent, muted }), ..SoundState::default() }))
}

fn power(peripherals: Vec<Peripheral>) -> Msg {
    Msg::Battery(Some(PowerState { laptop: Some(Battery { percent: 93, charge: Charge::Charging }), peripherals, ..Default::default() }))
}

fn network(vpns: usize) -> Msg {
    Msg::Network(Some(NetState::Online { link: Link::Ethernet, vpns, reach: Reach::Full, connectivity: 0 }))
}

fn headset() -> Msg {
    Msg::Bluetooth(Some(BtState::On { devices: vec![BtDevice { name: "Casque".into(), battery: Some(72) }] }))
}

fn unread(n: u16) -> Msg {
    Msg::Notifications(NotifyView { unread: n, dnd: false, serving: true })
}

/// The default bar under `calm`, with what a laptop at rest has.
fn calm_bar(config: BarConfig) -> Bar {
    let mut b = Bar::new(config);
    b.style = BarStyle::Calm;
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Clock(SUN));
    b.apply(sound(64, false));
    b.apply(network(0));
    b.apply(power(Vec::new()));
    b.apply(Msg::Resources(Sample { cpu: Some(8), memory: Some(61), temperature: Some(47), ..Sample::default() }));
    b.apply(unread(3));
    b
}

fn column(g: &Grid, marks: &[char]) -> usize {
    g.cells().iter().position(|c| marks.contains(&c.ch)).unwrap_or_else(|| panic!("no {marks:?} in {}", g.text()))
}

/// The blank cells right before the first of `marks`.
fn blanks_before(g: &Grid, marks: &[char]) -> usize {
    g.cells()[..column(g, marks)].iter().rev().take_while(|c| c.ch == ' ').count()
}

#[test]
fn calm_spaces_by_zone() {
    use ModuleId as M;
    // The power button ends the list, so the free space (no window here) goes before it and not
    // between the segments measured.
    let modules = vec![M::Media, M::Bluetooth, M::Resources, M::Volume, M::Battery, M::Power];
    let mut b = calm_bar(BarConfig { modules, ..BarConfig::default() });
    b.apply(Msg::Media(Some(MediaView { playing: true, title: "Song".into() })));
    b.apply(headset());
    // A value at its widest: no blank of its own before the next icon.
    b.apply(sound(100, false));
    let g = b.grid("HDMI-A-1", 100);
    assert_eq!(g.cells()[1].ch, MEDIA_PLAYING, "the margin, no block pad: {}", g.text());
    assert_eq!(blanks_before(&g, &[BATTERY_CHARGING]), 2, "two cells inside the fixed block: {}", g.text());
    assert_eq!(blanks_before(&g, &[BLUETOOTH]), 2, "two cells inside the moving zone: {}", g.text());
    assert_eq!(blanks_before(&g, &[RESOURCES]), 3, "three cells between two zones: {}", g.text());
    assert!(g.groups().is_empty(), "calm draws no block");
    assert_eq!(g.cells()[g.cells().len() - 2].ch, '\u{23fb}', "the margin at the end, no block pad: {}", g.text());
}

#[test]
fn the_fixed_block_never_moves() {
    // 1024 logical px at 8 px a cell, then a wider screen.
    for columns in [128u16, 200] {
        let mut b = calm_bar(BarConfig::default());
        let marks: [&[char]; 6] = [&[RESOURCES], &[ETHERNET], &VOLUME_MARKS, &[BATTERY_CHARGING], &['\u{f009a}'], &['\u{23fb}']];
        let places = |b: &Bar| {
            let g = b.grid("HDMI-A-1", columns);
            marks.map(|m| column(&g, m))
        };
        let first = places(&b);
        let tray = TrayIcon {
            key: ItemKey { owner: ":1.1".into(), path: "/StatusNotifierItem".into() },
            icon: Icon::Letter('K'),
            status: Status::Active,
        };
        let mouse = Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(80), low: false };
        let steps = [
            ("a Bluetooth device", headset()),
            // One badge is as wide as the blanks the link keeps: two are what would grow it.
            ("two VPNs", network(2)),
            ("a peripheral battery", power(vec![mouse])),
            ("a tray item", Msg::Tray(vec![tray])),
            ("media", Msg::Media(Some(MediaView { playing: true, title: "Song".into() }))),
            ("a running timer", Msg::Timer(Some(TimerChip { glyph: TIMER, text: Some("4:59".into()), look: ChipLook::Running }))),
            ("volume 8", sound(8, false)),
            ("volume 100", sound(100, false)),
            ("muted", sound(100, true)),
            ("unread 12", unread(12)),
            ("unread 100", unread(100)),
            ("no window", Msg::Compositor(None)),
        ];
        for (what, msg) in steps {
            b.apply(msg);
            assert_eq!(places(&b), first, "{what} moved the fixed block at {columns}: {}", b.grid("HDMI-A-1", columns).text());
        }
    }
}

/// The default bar with modules of both zones on it; the clock in its place, so the title is cut by
/// the width alone.
fn crowded_calm_bar() -> Bar {
    let mut config = BarConfig::default();
    config.clock.center = false;
    let mut b = calm_bar(config);
    b.apply(sound(84, false));
    b.apply(network(1));
    b.apply(headset());
    let mouse = Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(80), low: false };
    b.apply(power(vec![mouse]));
    b.apply(Msg::Media(Some(MediaView { playing: true, title: "Song".into() })));
    b.apply(Msg::Timer(Some(TimerChip { glyph: TIMER, text: Some("4:59".into()), look: ChipLook::Running })));
    b.apply(Msg::Tray(vec![TrayIcon {
        key: ItemKey { owner: ":1.1".into(), path: "/StatusNotifierItem".into() },
        icon: Icon::Glyph(STEAM.to_string()),
        status: Status::Active,
    }]));
    b
}

/// Everything that moves, and the left, leaves before any module of the fixed block.
#[test]
fn narrow_screens_keep_the_fixed_block_whole() {
    use ModuleId as M;
    let b = crowded_calm_bar();
    let marks = [
        (M::Tray, STEAM.to_string()),
        (M::Peripherals, "\u{f037d}".into()),
        (M::Media, MEDIA_PLAYING.into()),
        (M::Window, "Web".into()),
        (M::Bluetooth, BLUETOOTH.into()),
        (M::Vpn, "\u{f0582}".into()),
        (M::Launcher, "\u{f0349}".into()),
        (M::Timer, TIMER.into()),
        (M::Resources, RESOURCES.into()),
        (M::Network, ETHERNET.into()),
        (M::Volume, "\u{f057e}".into()),
        (M::Battery, BATTERY_CHARGING.into()),
        (M::Power, "\u{23fb}".into()),
    ];
    let mut gone: Vec<ModuleId> = Vec::new();
    for w in (0u16..=200).rev() {
        let g = b.grid("HDMI-A-1", w);
        assert_eq!(g.width(), w);
        let t = g.text();
        if w == 200 {
            assert!(marks.iter().all(|(_, s)| t.contains(s.as_str())), "everything on a wide screen: {t}");
        }
        for (m, mark) in &marks {
            if !gone.contains(m) && !t.contains(mark.as_str()) {
                gone.push(*m);
            }
        }
    }
    assert_eq!(gone, marks.map(|(m, _)| m), "the order the modules leave in");
}
