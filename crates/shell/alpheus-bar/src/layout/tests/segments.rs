use super::super::segments::glyphs::*;
use super::super::segments::*;
use crate::layout::bar::lay_out;
use crate::layout::battery;
use crate::layout::grid::Grid;
use crate::layout::segment::Segment;
use crate::layout::target::Target;
use crate::state::capture_view::CaptureView;
use crate::state::failed::Failed;
use crate::state::feed::Feed;
use crate::state::modules::row::ModuleRow as _;
use crate::state::{bar::Bar, msg::Msg};
use alpheus_base::sys::clock::LocalTime;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_compositor::state::compositor_state::CompositorState;
use alpheus_compositor::state::example::example;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_config::{
    modules::battery_config::BatteryConfig, modules::keyboard_config::KeyboardConfig, modules::resources::ResourcesConfig,
};
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_sources::bluetooth::bt_device::BtDevice;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;
use alpheus_sources::resources::readings::Resources;
use alpheus_sources::resources::sample::Sample;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::media_view::MediaView;
use alpheus_vocab::notify::notify_view::NotifyView;
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;
use alpheus_vocab::power::peripheral::Peripheral;
use alpheus_vocab::power::peripheral_kind::PeripheralKind;
use alpheus_vocab::power::power_state::PowerState;
use alpheus_vocab::privacy::capture::Capture;
use alpheus_vocab::privacy::indicator::Indicator;
use alpheus_vocab::timer::chip_look::ChipLook;
use alpheus_vocab::timer::timer_chip::TimerChip;

// The segments under `module_colors = "none"` (no module takes its hue), shadowing the real ones: the
// tests of the modules' own shapes stay as they were; the hue tests call `super::…` with a setting.
fn volume(f: &Feed<SoundState>) -> Option<Segment> {
    super::super::segments::volume(f, &alpheus_config::modules::volume_config::VolumeConfig::default(), ModuleColors::None)
}
fn network(f: &Feed<NetState>) -> Option<Segment> {
    super::super::segments::network(f, false, ModuleColors::None)
}
/// The network's segment with no `vpn` module in the list.
fn network_with_badge(f: &Feed<NetState>) -> Option<Segment> {
    super::super::segments::network(f, true, ModuleColors::None)
}
fn vpn(f: &Feed<NetState>) -> Option<Segment> {
    super::super::segments::vpn(f)
}
fn peripherals(f: &Feed<PowerState>, c: &BatteryConfig) -> Option<Segment> {
    battery::peripherals(f, c, ModuleColors::None)
}
fn bluetooth(f: &Feed<BtState>) -> Option<Segment> {
    super::super::segments::bluetooth(f, &alpheus_config::modules::bluetooth_config::BluetoothConfig::default(), ModuleColors::None)
}
fn battery(f: &Feed<PowerState>) -> Option<Segment> {
    battery::chip(f, None, ModuleColors::None)
}
pub(super) fn resources(r: &Resources) -> Option<Segment> {
    resources::resources(r, &ResourcesConfig::default(), ModuleColors::None)
}

pub(super) const SUN: LocalTime = LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 };

/// A segment alone, laid out: its text (margins removed) and one style code per cell.
pub(super) fn draw(s: &Segment) -> (String, String) {
    let w = s.width();
    let g = lay_out(std::slice::from_ref(s), w + 2, None);
    (g.text()[1..].trim_end().to_string(), g.styles()[1..1 + w as usize].to_string())
}

pub(super) fn snapshot(g: &Grid) -> String {
    format!("{}\n{}", g.text(), g.styles())
}

fn sound(percent: u8, muted: bool) -> Feed<SoundState> {
    Feed::Ready(SoundState { sink: Some(Volume { percent, muted }), ..SoundState::default() })
}

fn online(link: Link, vpns: usize, limited: bool) -> Feed<NetState> {
    Feed::Ready(NetState::Online {
        link,
        vpns,
        reach: if limited { Reach::Limited } else { Reach::Full },
        connectivity: if limited { 3 } else { 0 },
    })
}

fn on(devices: &[(&str, Option<u8>)]) -> Feed<BtState> {
    Feed::Ready(BtState::On { devices: devices.iter().map(|(n, b)| BtDevice { name: n.to_string(), battery: *b }).collect() })
}

#[test]
fn volume_icon_and_percent() {
    // Icon and number only (the stair gauge said the same thing twice); the number's width reserved.
    assert_eq!(draw(&volume(&sound(62, false)).unwrap()), ("\u{f0580} 62%".into(), "......".into()));
    assert_eq!(draw(&volume(&sound(0, false)).unwrap()), ("\u{f057f} 0%".into(), "......".into()));
    assert_eq!(draw(&volume(&sound(150, false)).unwrap()), ("\u{f057e} 150%".into(), "......".into()));
    assert_eq!(
        draw(&volume(&sound(62, true)).unwrap()),
        ("\u{f0581} —".into(), "mmmmmm".into()),
        "muted: crossed out, dimmed, a dash in the figure's cells"
    );
    let f = sound(62, false);
    let vc = alpheus_config::modules::volume_config::VolumeConfig::default();
    assert_eq!(draw(&super::super::segments::volume(&f, &vc, ModuleColors::None).unwrap()).1, "......");
    assert_eq!(draw(&super::super::segments::volume(&f, &vc, ICONS).unwrap()).1, "BB....", "icon style under icons");
    assert_eq!(draw(&super::super::segments::volume(&f, &vc, FULL).unwrap()).1, "BBBBBB", "icon and text style under full");
    let compact = alpheus_config::modules::volume_config::VolumeConfig { compact: true };
    assert_eq!(draw(&super::super::segments::volume(&f, &compact, ModuleColors::None).unwrap()), ("\u{f0580}".into(), ".".into()));
    assert_eq!(
        draw(&super::super::segments::volume(&sound(62, true), &compact, ModuleColors::None).unwrap()),
        ("\u{f0581}".into(), "m".into())
    );
    // The source down: compact keeps to its icon and dash, the full form to the figure's cells.
    assert_eq!(
        draw(&super::super::segments::volume(&Feed::Down, &compact, ModuleColors::None).unwrap()),
        ("\u{f057e} –".into(), "mmm".into())
    );
    assert_eq!(draw(&volume(&Feed::Down).unwrap()), ("\u{f057e} –".into(), "mmmmmm".into()));
}

#[test]
fn compact_bluetooth_and_dotless_workspaces() {
    let compact_bt = alpheus_config::modules::bluetooth_config::BluetoothConfig { compact: true };
    let hi = on(&[("CasqueBT", Some(80))]);
    assert_eq!(
        draw(&super::super::segments::bluetooth(&hi, &compact_bt, ModuleColors::None).unwrap()),
        ("\u{f00b1}".into(), "a".into()),
        "compact bluetooth omits device name and high battery"
    );
    let lo = on(&[("CasqueBT", Some(15))]);
    let (text, styles) = draw(&super::super::segments::bluetooth(&lo, &compact_bt, ModuleColors::None).unwrap());
    assert_eq!(text, "\u{f00b1} 15%", "compact bluetooth surfaces low battery");
    assert_eq!(styles, "awwww", "low battery keeps warn tint");

    let ws_cfg = alpheus_config::modules::workspaces_config::WorkspacesConfig { dots: false, ..Default::default() };
    let state = Feed::Ready(CompositorState {
        workspaces: vec![
            alpheus_compositor::state::workspace::Workspace {
                name: "1".into(),
                reference: "1".into(),
                output: "HDMI-A-1".into(),
                windows: 3,
                focused: true,
                visible: true,
                urgent: false,
            },
            alpheus_compositor::state::workspace::Workspace {
                name: "2".into(),
                reference: "2".into(),
                output: "HDMI-A-1".into(),
                windows: 2,
                focused: false,
                visible: false,
                urgent: true,
            },
        ],
        ..Default::default()
    });
    let seg = workspaces::workspaces(&state, &ws_cfg, "HDMI-A-1").unwrap();
    assert_eq!(draw(&seg).0, " 1  2!", "dotless workspaces keep numbers and urgent mark");
}

#[test]
fn volume_icon_boundaries() {
    // Low/medium at 33/34, medium/high at 66/67 (see the `<` chain in
    // `volume`; each edge is covered by its own case below).
    assert_eq!(draw(&volume(&sound(33, false)).unwrap()).0.chars().next(), Some(VOLUME_LOW));
    assert_eq!(draw(&volume(&sound(34, false)).unwrap()).0.chars().next(), Some(VOLUME_MEDIUM));
    assert_eq!(draw(&volume(&sound(66, false)).unwrap()).0.chars().next(), Some(VOLUME_MEDIUM));
    assert_eq!(draw(&volume(&sound(67, false)).unwrap()).0.chars().next(), Some(VOLUME_HIGH));
}

#[test]
fn volume_hidden_while_waiting_or_without_sink_dash_when_down() {
    assert!(volume(&Feed::Waiting).is_none());
    assert!(volume(&Feed::Ready(SoundState::default())).is_none());
    assert_eq!(draw(&volume(&Feed::Down).unwrap()), ("\u{f057e} –".into(), "mmmmmm".into()), "as wide as the percentage");
}

#[test]
fn network_draws_the_link_only() {
    assert_eq!(
        draw(&network(&online(Link::Wifi, 2, false)).unwrap()),
        ("\u{f05a9}".into(), "...".into()),
        "no name and no VPN: the link's icon, then the portal mark's cells left blank"
    );
    assert_eq!(draw(&network(&online(Link::Ethernet, 1, false)).unwrap()).0, "\u{f0200}");
    assert_eq!(draw(&network(&online(Link::Vpn, 0, false)).unwrap()).0, "\u{f0582}");
    assert_eq!(draw(&network(&online(Link::Other, 0, false)).unwrap()).0, "\u{f059f}");
    assert_eq!(
        draw(&network(&online(Link::Wifi, 0, true)).unwrap()),
        ("\u{f05a9} !".into(), "eee".into()),
        "limited connectivity: error tint"
    );
    let portal = Feed::Ready(NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Portal { uri: None }, connectivity: 2 });
    assert_eq!(draw(&network(&portal).unwrap()), ("\u{f05a9} !".into(), "eee".into()), "a portal keeps the same glyph and tint");
    assert_eq!(draw(&network(&Feed::Ready(NetState::Offline)).unwrap()), ("\u{f0c9b}".into(), "mmm".into()));
    assert!(network(&Feed::Ready(NetState::Absent)).is_none());
    assert!(network(&Feed::Waiting).is_none());
    assert_eq!(
        draw(&network(&Feed::Down).unwrap()),
        ("\u{f0317} –".into(), "mmm".into()),
        "down: a neutral icon (not Wi-Fi-specific — the link isn't known while down)"
    );
}

#[test]
fn the_vpn_indicator_counts_and_signals() {
    let one = vpn(&online(Link::Wifi, 1, false)).unwrap();
    assert_eq!((one.module, draw(&one)), (ModuleId::Vpn, ("\u{f0582}".into(), "a".into())), "one VPN: no count");
    assert_eq!(draw(&vpn(&online(Link::Ethernet, 2, false)).unwrap()), ("\u{f0582} 2".into(), "aaa".into()));
    for none in [online(Link::Wifi, 0, false), Feed::Ready(NetState::Offline), Feed::Ready(NetState::Absent), Feed::Waiting, Feed::Down] {
        assert!(vpn(&none).is_none(), "{none:?}");
    }
}

#[test]
fn a_network_without_a_vpn_module_draws_the_badge() {
    let badge = |f| draw(&network_with_badge(&f).unwrap());
    assert_eq!(badge(online(Link::Wifi, 0, false)), ("\u{f05a9}".into(), "...".into()), "no VPN: as with the module");
    assert_eq!(badge(online(Link::Wifi, 1, false)), ("\u{f05a9} \u{f0582}".into(), ".aa".into()));
    assert_eq!(badge(online(Link::Ethernet, 2, false)), ("\u{f0200} \u{f0582} 2".into(), ".aaaa".into()));
    assert_eq!(badge(online(Link::Wifi, 1, true)), ("\u{f05a9} ! \u{f0582}".into(), "eeeaa".into()));
}

/// The list decides where the VPN and the devices' batteries are drawn: in their own modules when
/// it names them, else in `network` and `battery`. Nothing goes from the bar either way.
#[test]
fn a_list_without_the_split_modules_keeps_their_drawing_in_the_parent() {
    use ModuleId::{Battery as Laptop, Clock, Network, Peripherals, Vpn};
    let grid = |modules: &[ModuleId]| {
        let mut b = Bar::new(crate::test_config::classic_config());
        b.config.modules = modules.to_vec();
        b.apply(Msg::Clock(SUN));
        b.apply(Msg::Network(Some(NetState::Online { link: Link::Wifi, vpns: 1, reach: Reach::Full, connectivity: 0 })));
        b.apply(Msg::Battery(Some(PowerState {
            laptop: Some(Battery { percent: 93, charge: Charge::Discharging }),
            peripherals: vec![Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(15), low: false }],
            ..Default::default()
        })));
        b.grid("HDMI-A-1", 100)
    };
    let owner = |g: &Grid, icon: char| {
        let at = g.cells().iter().position(|c| c.ch == icon).unwrap_or_else(|| panic!("not drawn: {}", g.text()));
        g.target_at(at as u16).cloned()
    };
    let (vpn_glyph, mouse) = ('\u{f0582}', '\u{f037d}');
    let old = grid(&[Network, Laptop, Clock]);
    assert_eq!((owner(&old, vpn_glyph), owner(&old, mouse)), (Some(Target::Module(Network)), Some(Target::Module(Laptop))));
    let new = grid(&[Network, Vpn, Laptop, Peripherals, Clock]);
    assert_eq!((owner(&new, vpn_glyph), owner(&new, mouse)), (Some(Target::Module(Vpn)), Some(Target::Module(Peripherals))));
    for g in [old, new] {
        let t = g.text();
        assert_eq!((t.matches(vpn_glyph).count(), t.matches(mouse).count()), (1, 1), "drawn once: {t}");
    }
}

/// A value of the fixed block that gains a digit, or a state of the link, slides no icon.
#[test]
fn fixed_block_values_keep_their_width() {
    let same = |segments: Vec<Option<Segment>>, what: &str| {
        let widths: Vec<u16> = segments.into_iter().map(|s| s.expect("drawn").width()).collect();
        assert!(widths.windows(2).all(|w| w[0] == w[1]), "{what}: {widths:?}");
    };
    let volumes = [sound(8, false), sound(64, false), sound(100, false), sound(64, true), Feed::Down];
    same(volumes.iter().map(volume).collect(), "volume, muted and down too");
    same([discharging(9), discharging(100), Feed::Down].iter().map(battery).collect(), "battery");
    let s = |cpu, temperature, memory| {
        let sample = Sample { cpu: Some(cpu), temperature: Some(temperature), memory: Some(memory), ..Sample::default() };
        resources(&resources_with(sample))
    };
    same(vec![s(8, 67, 61), s(100, 100, 99)], "cpu, temperature and memory");
    // From 10 GiB installed the used figure can reach five cells: they are kept from the start.
    let big = |memory| resources(&resources_with(Sample { memory: Some(memory), memory_total: Some(160), ..Sample::default() }));
    same(vec![big(5), big(99), big(100), big(159)], "memory of a 16 GiB machine");
    same([0, 3, 12, 99].map(|n| notifications(Some(&bell(n, false, true)))).into(), "the bell");
    let portal = Feed::Ready(NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Portal { uri: None }, connectivity: 2 });
    let states = [online(Link::Wifi, 0, false), portal, Feed::Ready(NetState::Offline), Feed::Down];
    same(states.iter().map(network).collect(), "network");
    // The blanks follow the value: one cell between each icon and a small one.
    let small = [
        volume(&sound(8, false)),
        volume(&sound(8, true)),
        volume(&Feed::Down),
        battery(&discharging(9)),
        battery(&Feed::Down),
        notifications(Some(&bell(3, false, true))),
    ];
    for segment in small {
        let text = draw(&segment.expect("drawn")).0;
        assert_one_blank_after(&text, text.chars().next().expect("an icon"));
    }
    let text = draw(&big(5).expect("drawn")).0;
    assert_one_blank_after(&text, MEMORY);
    let text = draw(&s(8, 7, 5).expect("drawn")).0;
    for icon in [CPU, MEMORY, THERMOMETER] {
        assert_one_blank_after(&text, icon);
    }
}

/// One cell, then the value.
fn assert_one_blank_after(text: &str, icon: char) {
    let after: Vec<char> = text.chars().skip_while(|c| *c != icon).skip(1).take(2).collect();
    assert!(matches!(after[..], [' ', value] if value != ' '), "{icon:?} in {text:?}");
}

#[test]
fn bluetooth_device_battery_and_others() {
    assert_eq!(draw(&bluetooth(&on(&[("CasqueBT", Some(72))])).unwrap()), ("\u{f00b1} CasqueBT 72%".into(), "aa........mmmm".into()));
    assert_eq!(
        draw(&bluetooth(&on(&[("CasqueBT", Some(15)), ("ClavierBT", None)])).unwrap()),
        ("\u{f00b1} CasqueBT 15% +1".into(), "aa........wwwwmmm".into()),
        "low battery in the warn tint, the other devices counted"
    );
    assert_eq!(draw(&bluetooth(&on(&[("ClavierBT", None)])).unwrap()).0, "\u{f00b1} ClavierBT");
    assert_eq!(draw(&bluetooth(&on(&[])).unwrap()), ("\u{f00af}".into(), "m".into()), "on, nothing connected");
    for hidden in [Feed::Waiting, Feed::Ready(BtState::Off), Feed::Ready(BtState::Absent)] {
        assert!(bluetooth(&hidden).is_none(), "{hidden:?}");
    }
    assert_eq!(draw(&bluetooth(&Feed::Down).unwrap()), ("\u{f00af} –".into(), "mmm".into()));
}

/// The warn tint is strictly below LOW (20 %, 2026-10-04: 19 % is low, 20 % is not), on the
/// Bluetooth device, the laptop battery and each peripheral independently; the error tint of the
/// temperature starts at HOT (85 degrees, waybar's own critical threshold). Each row: what a module
/// draws for the levels given, the last one below and the first one at the threshold.
#[test]
fn the_tints_change_at_their_thresholds() {
    type Render = Box<dyn Fn(&[u8]) -> (String, String)>;
    // (levels, the text where it is checked, the tint)
    type Case = (&'static [u8], Option<&'static str>, &'static str);
    let mouse = |percent| Peripheral { kind: PeripheralKind::Mouse, name: "Souris".into(), percent: Some(percent), low: false };
    let rows: [(&str, Render, &[Case]); 4] = [
        (
            "bluetooth",
            Box::new(|l| draw(&bluetooth(&on(&[("CasqueBT", Some(l[0]))])).unwrap())),
            &[(&[19], None, "aa........wwww"), (&[20], None, "aa........mmmm")],
        ),
        (
            "battery",
            Box::new(|l| {
                let laptop = Feed::Ready(PowerState {
                    laptop: Some(Battery { percent: l[0], charge: Charge::Discharging }),
                    peripherals: vec![],
                    ..Default::default()
                });
                draw(&battery(&laptop).unwrap())
            }),
            &[(&[19], None, "wwwwww"), (&[20], None, "......")],
        ),
        (
            "peripherals: the first (19 %) warns, the second (20 %) is drawn plain",
            Box::new(move |l| {
                let s = Feed::Ready(PowerState { laptop: None, peripherals: l.iter().map(|&p| mouse(p)).collect(), ..Default::default() });
                draw(&peripherals(&s, &BatteryConfig::default()).unwrap())
            }),
            &[(&[19, 20], None, "wwwww......")],
        ),
        (
            "temperature",
            Box::new(|l| {
                let s = Sample { cpu: Some(50), memory: None, temperature: Some(i16::from(l[0])), ..Sample::default() };
                draw(&resources(&resources_with(s)).unwrap())
            }),
            &[
                (&[84], Some("\u{f061a} 50%  \u{f050f} 84\u{b0}"), "............."),
                (&[85], Some("\u{f061a} 50%  \u{f050f} 85\u{b0}"), "......eeeeeee"),
            ],
        ),
    ];
    for (name, render, cases) in rows {
        for &(levels, text, tint) in cases {
            let (t, m) = render(levels);
            assert_eq!(m, tint, "{name} at {levels:?}");
            if let Some(text) = text {
                assert_eq!(t, text, "{name} at {levels:?}");
            }
        }
    }
}

#[test]
fn hostile_names_truncated_without_controls() {
    // The only name the bar shows: a Bluetooth device's (the network shows icons only).
    let name = format!("a\tb\n\u{1b}[31m🦀 {}", "x".repeat(40));
    let b = bluetooth(&Feed::Ready(BtState::On { devices: vec![BtDevice { name, battery: None }] })).unwrap();
    let (t, _) = draw(&b);
    assert!(!t.contains(['\t', '\n', '\u{1b}']), "{t:?}");
    assert!(t.ends_with('…'), "{t:?}");
    assert_eq!(b.width(), 2 + DEVICE_MAX, "icon, space, then the name cut at {DEVICE_MAX} cells");
}

#[test]
fn device_name_trimmed_before_truncation() {
    // Surrounding whitespace, controls and zero-width characters are
    // trimmed before truncating, so they never pad the shown name.
    let padded = bluetooth(&on(&[("  \t CasqueBT \n ", None)])).unwrap();
    assert_eq!(draw(&padded).0, "\u{f00b1} CasqueBT");

    // Nothing left after the trim: no name piece at all (icon alone),
    // not a blank.
    let blank = bluetooth(&on(&[("\u{200b}\u{feff}\t\u{2060}", None)])).unwrap();
    assert_eq!(draw(&blank).0, "\u{f00b1}");
    assert_eq!(blank.width(), 1, "icon alone, no leading space either");
}

#[test]
fn launcher_button_is_one_glyph_and_one_click_zone() {
    let s = launcher();
    assert_eq!(draw(&s), ("\u{f0349}".into(), ".".into()));
    assert_eq!(s.width(), 1, "one cell, like the other icons");
    assert_eq!(s.target, Some(Target::Module(ModuleId::Launcher)));
    assert_eq!(crate::layout::grid::text_width(&LAUNCHER.to_string()), 1);
}

fn song(playing: bool, title: &str) -> MediaView {
    MediaView { playing, title: title.into() }
}

#[test]
fn media_shows_its_mark_and_title() {
    let s = media(Some(&song(true, "Bohemian Rhapsody")), ModuleColors::None).unwrap();
    assert_eq!(draw(&s), ("\u{f040a} Bohemian Rhapsody".into(), ".".repeat(19)));
    assert_eq!((s.module, &s.target), (ModuleId::Media, &Some(Target::Module(ModuleId::Media))), "one click zone");
    let paused = media(Some(&song(false, "Bohemian Rhapsody")), ModuleColors::None).unwrap();
    assert_eq!(draw(&paused), ("\u{f03e4} Bohemian Rhapsody".into(), "m".repeat(19)), "paused: the pause mark, dimmed");
    let bare = media(Some(&song(true, "")), ModuleColors::None).unwrap();
    assert_eq!((draw(&bare).0.as_str(), bare.width()), ("\u{f040a}", 1), "no title: the mark alone, no trailing space");
}

#[test]
fn media_is_hidden_without_a_player() {
    for mc in [ModuleColors::None, ICONS, FULL, ModuleColors::Pills] {
        assert!(media(None, mc).is_none(), "{mc:?}");
    }
    let mut b = Bar::new(crate::test_config::classic_config());
    b.config.modules = vec![ModuleId::Workspaces, ModuleId::Media, ModuleId::Clock];
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Clock(SUN));
    let t = b.grid("HDMI-A-1", 60).text();
    assert_eq!(t.matches("  ·  ").count(), 1, "no \"· ·\" without a player: {t}");
    b.apply(Msg::Media(Some(song(true, "Song"))));
    let t = b.grid("HDMI-A-1", 60).text();
    assert_eq!(t.matches("  ·  ").count(), 2, "{t}");
    assert!(t.contains("  ·  \u{f040a} Song "), "{t}");
}

#[test]
fn media_takes_the_purple_by_module_colours_and_paused_stays_dim() {
    let at = |playing, mc| draw(&media(Some(&song(playing, "Song")), mc).unwrap()).1;
    assert_eq!(at(true, ModuleColors::None), "......");
    assert_eq!(at(true, ICONS), "pp....", "the purple mark (and its space)");
    assert_eq!(at(true, FULL), "pppppp", "and the title");
    assert_eq!(at(true, ModuleColors::Pills), "pppppp", "pills lays out as full");
    for mc in [ModuleColors::None, ICONS, FULL, ModuleColors::Pills] {
        assert_eq!(at(false, mc), "mmmmmm", "paused stays dim under {mc:?}");
        let flags = |playing| media(Some(&song(playing, "Song")), mc).unwrap().withhold_hue;
        assert_eq!((flags(true), flags(false)), (false, true), "only a paused block withholds its hue ({mc:?})");
    }
}

fn shown(mic: bool, camera: bool, screen: bool) -> CaptureView {
    let held = |on: bool| Indicator { names: Vec::new(), unnamed: on };
    CaptureView::new(Capture { mic: held(mic), camera: held(camera), screen: held(screen) }, false)
}

/// The styles of the cells `glyphs` sit on in a whole bar's grid, under `mc` (the layout is where
/// `module_colors` acts: a segment alone never sees it).
fn bar_styles(b: &mut Bar, mc: ModuleColors, glyphs: &str) -> String {
    b.module_colors = mc;
    let g = b.grid("HDMI-A-1", 200);
    let (text, styles) = (g.text(), g.styles());
    let styles: Vec<char> = styles.chars().collect();
    text.chars().enumerate().filter(|(_, c)| glyphs.contains(*c)).map(|(i, _)| styles[i]).collect()
}

/// Each active glyph in its fixed hue, whatever `module_colors` says.
#[test]
fn the_privacy_segment_shows_each_active_glyph_in_its_hue() {
    for mc in [ModuleColors::None, ICONS, FULL, ModuleColors::Pills] {
        let mut b = full_bar();
        b.privacy = shown(true, true, true);
        assert_eq!(bar_styles(&mut b, mc, "\u{f036c}\u{f0100}\u{f0379}"), "ogr", "in the bar under {mc:?}");
        let s = privacy(&shown(true, true, true)).unwrap();
        assert_eq!(draw(&s), ("\u{f036c} \u{f0100} \u{f0379}".into(), "oggrr".into()), "{mc:?}");
        assert_eq!((s.module, &s.target, s.withhold_hue), (ModuleId::Privacy, &Some(Target::Module(ModuleId::Privacy)), true));
    }
    assert_eq!(draw(&privacy(&shown(false, true, false)).unwrap()), ("\u{f0100}".into(), "g".into()), "the camera alone, no join");
    assert_eq!(draw(&privacy(&shown(false, false, true)).unwrap()), ("\u{f0379}".into(), "r".into()));
    assert_eq!(draw(&privacy(&shown(true, false, true)).unwrap()), ("\u{f036c} \u{f0379}".into(), "orr".into()));
}

#[test]
fn the_muted_microphone_is_dim_and_only_it() {
    let p = CaptureView::new(shown(true, true, false).shown().clone(), true);
    assert!(p.mic_muted());
    assert_eq!(draw(&privacy(&p).unwrap()), ("\u{f036c} \u{f0100}".into(), "mgg".into()));
}

#[test]
fn the_privacy_segment_is_hidden_when_nothing_is_shown() {
    assert!(privacy(&CaptureView::default()).is_none());
    assert!(privacy(&shown(false, false, false)).is_none());
}

/// `󰀦 N` in the error role whatever `module_colors` says; nothing at 0 or
/// when neither manager's count is known.
#[test]
fn failed_two() {
    let two = Failed { system: Some(1), user: Some(1) };
    let s = failed(&two).unwrap();
    assert_eq!(draw(&s), ("\u{f0026} 2".into(), "eee".into()));
    assert_eq!((s.module, &s.target, s.withhold_hue), (ModuleId::Failed, &Some(Target::Module(ModuleId::Failed)), false));
    assert_eq!(draw(&failed(&Failed { system: Some(12), user: None }).unwrap()), ("\u{f0026} 12".into(), "eeee".into()));
}

/// Under every `module_colors`, `pills` included, the block has no hue: the glyph stays in the error role.
#[test]
fn failed_two_pills() {
    let two = Failed { system: Some(2), user: Some(0) };
    assert_eq!(ModuleId::Failed.spec().hue, None);
    let mut b = Bar::new(crate::test_config::classic_config());
    b.failed = two;
    for mc in [ModuleColors::None, ICONS, FULL, ModuleColors::Pills] {
        b.module_colors = mc;
        let s = (ModuleId::Failed.spec().segment.unwrap())(&b, "HDMI-A-1").unwrap();
        assert_eq!(draw(&s), ("\u{f0026} 2".into(), "eee".into()), "{mc:?}");
    }
}

#[test]
fn failed_is_hidden_at_zero_and_unknown() {
    assert!(failed(&Failed { system: Some(0), user: Some(0) }).is_none());
    assert!(failed(&Failed { system: Some(0), user: None }).is_none());
    assert!(failed(&Failed::default()).is_none(), "neither known: nothing");
}

fn bell(unread: u16, dnd: bool, serving: bool) -> NotifyView {
    NotifyView { unread, dnd, serving }
}

#[test]
fn the_bell_counts_the_unread_in_the_accent() {
    let s = notifications(Some(&bell(0, false, true))).unwrap();
    assert_eq!(draw(&s), ("\u{f009a}".into(), ".....".into()), "nothing unread: the count's cells stay blank, as wide as 99+");
    assert_eq!((s.module, &s.target), (ModuleId::Notifications, &Some(Target::Module(ModuleId::Notifications))), "one click zone");
    assert_eq!(draw(&notifications(Some(&bell(3, false, true))).unwrap()), ("\u{f009a} 3".into(), ".aaaa".into()));
    assert_eq!(draw(&notifications(Some(&bell(42, false, true))).unwrap()).0, "\u{f009a} 42");
    assert_eq!(draw(&notifications(Some(&bell(99, false, true))).unwrap()).0, "\u{f009a} 99");
    assert_eq!(draw(&notifications(Some(&bell(150, false, true))).unwrap()).0, "\u{f009a} 99+", "never wider than 99+");
}

#[test]
fn do_not_disturb_crosses_the_bell_and_not_serving_dims_it() {
    let d = |v: NotifyView| draw(&notifications(Some(&v)).unwrap());
    assert_eq!(d(bell(0, true, true)), ("\u{f009b}".into(), "mmmmm".into()));
    assert_eq!(d(bell(2, true, true)), ("\u{f009b} 2".into(), "mmmmm".into()), "the count stays, dimmed");
    assert_eq!(d(bell(0, false, false)), ("\u{f009a}".into(), "mmmmm".into()), "another server holds the name: a dim bell");
    assert_eq!(d(bell(5, false, false)), ("\u{f009a} 5".into(), "mmmmm".into()), "with the history it already has");
    assert_eq!(d(bell(1, true, false)), ("\u{f009b} 1".into(), "mmmmm".into()));
    assert!(notifications(None).is_none(), "nothing heard yet: no segment");
}

fn three_modules_bar() -> Bar {
    let mut b = Bar::new(crate::test_config::classic_config());
    b.config.modules = vec![
        ModuleId::Workspaces,
        ModuleId::Window,
        ModuleId::Volume,
        ModuleId::Network,
        ModuleId::Vpn,
        ModuleId::Bluetooth,
        ModuleId::Clock,
    ];
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Clock(SUN));
    b.apply(Msg::Sound(Some(SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() })));
    b.apply(Msg::Network(Some(NetState::Online { link: Link::Ethernet, vpns: 2, reach: Reach::Full, connectivity: 0 })));
    b.apply(Msg::Bluetooth(Some(BtState::On { devices: vec![BtDevice { name: "CasqueBT".into(), battery: Some(72) }] })));
    b
}

#[test]
fn each_module_segment_is_one_click_zone() {
    let g = three_modules_bar().grid("HDMI-A-1", 100);
    let t = g.text();
    assert!(t.contains("  ·  \u{f057e} 84%   ·  \u{f0200}    ·  \u{f0582} 2  ·  \u{f00b1} CasqueBT 72%  ·  Sun 4 Oct 14:05 "), "{t}");
    for (icon, module, width) in [
        (VOLUME_HIGH, ModuleId::Volume, 6u16),
        (ETHERNET, ModuleId::Network, 3),
        (VPN, ModuleId::Vpn, 3),
        (BLUETOOTH_CONNECTED, ModuleId::Bluetooth, 14),
    ] {
        let start = g.cells().iter().position(|c| c.ch == icon).unwrap() as u16;
        assert_eq!(g.target_at(start), Some(&Target::Module(module)), "first cell of {module:?}");
        assert_eq!(g.target_at(start + width - 1), Some(&Target::Module(module)), "last cell of {module:?}");
        assert_eq!(g.target_at(start + width), None, "separator after {module:?}");
        assert_eq!(g.target_at(start - 1), None, "separator before {module:?}");
    }
    insta::assert_snapshot!("sound_network_bluetooth_100", snapshot(&g));
}

pub(super) fn resources_with(last: Sample) -> Resources {
    let mut r = Resources::default();
    r.push(last);
    r
}

pub(super) fn full_bar() -> Bar {
    // Without the quick button (`quick_cell_draws_its_glyph` is about it): the snapshots are of the other modules.
    let mut config = crate::test_config::classic_config();
    config.quick.glyph = String::new();
    let mut b = Bar::new(config);
    b.apply(Msg::Compositor(Some(example())));
    b.apply(Msg::Clock(SUN));
    b.apply(Msg::Sound(Some(SoundState { sink: Some(Volume { percent: 84, muted: false }), ..SoundState::default() })));
    b.apply(Msg::Network(Some(NetState::Online { link: Link::Ethernet, vpns: 2, reach: Reach::Full, connectivity: 0 })));
    b.apply(Msg::Bluetooth(Some(BtState::On { devices: vec![BtDevice { name: "CasqueBT".into(), battery: Some(72) }] })));
    b.apply(Msg::Battery(Some(PowerState {
        laptop: Some(Battery { percent: 93, charge: Charge::Charging }),
        peripherals: vec![],
        ..Default::default()
    })));
    for cpu in [12, 38, 55, 90] {
        b.apply(Msg::Resources(Sample { cpu: Some(cpu), memory: Some(61), temperature: Some(67), ..Sample::default() }));
    }
    b
}

// ---- module colours ----

pub(super) const ICONS: ModuleColors = ModuleColors::Icons;
pub(super) const FULL: ModuleColors = ModuleColors::Full;

fn discharging(percent: u8) -> Feed<PowerState> {
    Feed::Ready(PowerState { laptop: Some(Battery { percent, charge: Charge::Discharging }), peripherals: vec![], ..Default::default() })
}

#[test]
fn none_tints_nothing_and_icons_tints_only_the_icons() {
    let v = sound(84, false);
    let vc = alpheus_config::modules::volume_config::VolumeConfig::default();
    let bc = alpheus_config::modules::bluetooth_config::BluetoothConfig::default();
    assert_eq!(draw(&super::super::segments::volume(&v, &vc, ModuleColors::None).unwrap()).1, "......");
    assert_eq!(
        draw(&super::super::segments::volume(&v, &vc, ICONS).unwrap()).1,
        "BB....",
        "blue icon (and its space), the number as before"
    );
    assert_eq!(draw(&super::super::segments::volume(&v, &vc, FULL).unwrap()).1, "BBBBBB", "the number takes the blue too");
    let n = online(Link::Wifi, 1, false);
    assert_eq!(draw(&super::super::segments::network(&n, false, ModuleColors::None).unwrap()).1, "...");
    assert_eq!(draw(&super::super::segments::network(&n, false, ICONS).unwrap()).1, "ccc", "cyan icon");
    assert_eq!(draw(&super::super::segments::network(&n, false, FULL).unwrap()).1, "ccc", "no text beside the icon");
    let b = on(&[("CasqueBT", Some(72))]);
    assert_eq!(draw(&super::super::segments::bluetooth(&b, &bc, ModuleColors::None).unwrap()).1, "aa........mmmm");
    assert_eq!(draw(&super::super::segments::bluetooth(&b, &bc, ICONS).unwrap()).1, "pp........mmmm", "purple icon in the accent's place");
    assert_eq!(draw(&super::super::segments::bluetooth(&b, &bc, FULL).unwrap()).1, "ppppppppppmmmm", "and the name; the battery stays dim");
}

#[test]
fn battery_and_resources_take_their_hues() {
    let f = discharging(55);
    assert_eq!(draw(&battery::chip(&f, None, ModuleColors::None).unwrap()).1, "......");
    assert_eq!(draw(&battery::chip(&f, None, ICONS).unwrap()).1, "gg....", "green icon");
    assert_eq!(draw(&battery::chip(&f, None, FULL).unwrap()).1, "gggggg", "green icon and number");
    let s = Sample { cpu: Some(50), memory: Some(61), temperature: Some(67), ..Sample::default() };
    let r = resources_with(s);
    let rc = ResourcesConfig::default();
    let none = draw(&resources::resources(&r, &rc, ModuleColors::None).unwrap());
    let (text, icons) = draw(&resources::resources(&r, &rc, ICONS).unwrap());
    let (_, full) = draw(&resources::resources(&r, &rc, FULL).unwrap());
    assert_eq!(text, none.0, "the text never changes");
    assert_eq!(none.1, "....................", "none: no hue at all");
    assert_eq!(icons, "oo....yy.....rr.....", "the three icons (their leading spaces too)");
    assert_eq!(full, "ooooooyyyyyyyrrrrrrr", "icons and texts, each in its hue");
}

#[test]
fn states_win_over_the_hues() {
    for mc in [ICONS, FULL, ModuleColors::Pills] {
        assert_eq!(draw(&battery::chip(&discharging(15), None, mc).unwrap()).1, "wwwwww", "low battery stays warn under {mc:?}");
        assert_eq!(draw(&battery::chip(&discharging(9), None, mc).unwrap()).1, "eeeeee", "critical stays error under {mc:?}");
        let charging = Feed::Ready(PowerState {
            laptop: Some(Battery { percent: 93, charge: Charge::Charging }),
            peripherals: vec![],
            ..Default::default()
        });
        let want = match mc {
            ModuleColors::None => "aaaaaa",
            ModuleColors::Icons => "gg....",
            ModuleColors::Full | ModuleColors::Pills => "gggggg",
        };
        assert_eq!(draw(&battery::chip(&charging, None, mc).unwrap()).1, want, "charging: accent under None, green otherwise ({mc:?})");
        let hot = Sample { cpu: Some(50), memory: None, temperature: Some(85), ..Sample::default() };
        let rc = ResourcesConfig::default();
        let vc = alpheus_config::modules::volume_config::VolumeConfig::default();
        let bc = alpheus_config::modules::bluetooth_config::BluetoothConfig::default();
        assert_eq!(
            draw(&resources::resources(&resources_with(hot), &rc, mc).unwrap()).1[6..],
            *"eeeeeee",
            "hot temperature stays error under {mc:?}"
        );
        assert_eq!(
            draw(&super::super::segments::network(&online(Link::Wifi, 0, true), false, mc).unwrap()).1,
            "eee",
            "limited connectivity stays error under {mc:?}"
        );
        assert_eq!(draw(&super::super::segments::volume(&sound(84, true), &vc, mc).unwrap()).1, "mmmmmm", "muted stays dim under {mc:?}");
        assert_eq!(
            draw(&super::super::segments::network(&Feed::Ready(NetState::Offline), false, mc).unwrap()).1,
            "mmm",
            "offline stays dim under {mc:?}"
        );
        assert_eq!(
            draw(&super::super::segments::bluetooth(&Feed::Down, &bc, mc).unwrap()).1,
            "mmm",
            "a source that is down stays dim under {mc:?}"
        );
    }
}

/// The same bar under each setting: the representative snapshots. The battery discharges (a
/// charging one is green too, or accent under None), so the green shows.
fn hue_bar(mc: ModuleColors) -> Bar {
    let mut b = full_bar();
    b.apply(Msg::Battery(Some(PowerState {
        laptop: Some(Battery { percent: 55, charge: Charge::Discharging }),
        peripherals: vec![],
        ..Default::default()
    })));
    b.module_colors = mc;
    b
}

/// `pills` lays out exactly as `full`: only the block styles' painter tells them apart.
#[test]
fn the_grid_of_pills_is_the_grid_of_full() {
    for w in [160u16, 120, 60] {
        let (pills, full) = (hue_bar(ModuleColors::Pills).grid("HDMI-A-1", w), hue_bar(FULL).grid("HDMI-A-1", w));
        assert_eq!(snapshot(&pills), snapshot(&full), "{w} columns");
    }
    let v = sound(84, false);
    let vc = alpheus_config::modules::volume_config::VolumeConfig::default();
    assert_eq!(
        draw(&super::super::segments::volume(&v, &vc, ModuleColors::Pills).unwrap()).1,
        "BBBBBB",
        "the number in blue, as under full"
    );
}

#[test]
fn a_full_bar_under_each_module_colours_setting() {
    insta::assert_snapshot!("hues_none_160", snapshot(&hue_bar(ModuleColors::None).grid("HDMI-A-1", 160)));
    insta::assert_snapshot!("hues_icons_160", snapshot(&hue_bar(ICONS).grid("HDMI-A-1", 160)));
    insta::assert_snapshot!("hues_full_160", snapshot(&hue_bar(FULL).grid("HDMI-A-1", 160)));
}

#[test]
fn narrow_screens_drop_modules_in_order() {
    // Paths spelled out: `Battery`, `Resources`, `Volume` are also system types here.
    let (window, volume, network, bluetooth, battery, resources) =
        (ModuleId::Window, ModuleId::Volume, ModuleId::Network, ModuleId::Bluetooth, ModuleId::Battery, ModuleId::Resources);
    let (launcher, vpn) = (ModuleId::Launcher, ModuleId::Vpn);
    let b = full_bar();
    let marks = [
        (launcher, "\u{f0349}"),
        (window, "Web page"),
        (volume, "\u{f057e}"),
        (network, "\u{f0200}"),
        (vpn, "\u{f0582}"),
        (bluetooth, "\u{f00b1}"),
        (battery, "\u{f008b}"),
        (resources, "\u{f061a}"),
    ];
    let shown = |w: u16| {
        let t = b.grid("HDMI-A-1", w).text();
        marks.iter().filter(|(_, s)| t.contains(s)).map(|(m, _)| *m).collect::<Vec<_>>()
    };
    // Widths measured on this bar (the separator is 5 cells wide, the volume and the resources
    // carry no gauge or graph): each width sits clear of the title's truncation band, which
    // hides the "Web page" mark before the module itself leaves.
    assert_eq!(shown(160), [launcher, window, volume, network, vpn, bluetooth, battery, resources]);
    assert_eq!(shown(125), [launcher, window, volume, network, vpn, bluetooth, battery], "resources leave first");
    // Each width pins one more step of REMOVAL's order; a swap inside it
    // (title/Bluetooth, Bluetooth/VPN, VPN/network, volume/battery or
    // battery/launcher) turns one of these red (see the "prove it bites"
    // mutations).
    assert_eq!(shown(115), [launcher, volume, network, vpn, bluetooth, battery], "then the title");
    assert_eq!(shown(100), [launcher, volume, network, vpn, battery], "then Bluetooth");
    assert_eq!(shown(84), [launcher, volume, network, battery], "then the VPN count");
    assert_eq!(shown(74), [launcher, volume, battery], "then network");
    assert_eq!(shown(63), [launcher, battery], "then volume");
    assert_eq!(shown(55), [launcher], "then battery");
    assert_eq!(shown(50), [launcher], "the button still fits whole");
    assert_eq!(shown(49), Vec::<ModuleId>::new(), "the launcher button last but for ⏻");
    for w in [160u16, 125, 115, 100, 84, 74, 63, 55, 50, 49] {
        let g = b.grid("HDMI-A-1", w);
        assert_eq!(g.width(), w);
        let t = g.text();
        assert!(w < 50 || t.starts_with(" \u{f0349}  ·  "), "launcher button whole and first at {w}: {t}");
        assert!(t.ends_with(" 14:05  ·  \u{23fb} ") && t.contains(" 4!····+ "), "workspaces, clock and ⏻ whole at {w}: {t}");
    }
    insta::assert_snapshot!("full_160", snapshot(&b.grid("HDMI-A-1", 160)));
    insta::assert_snapshot!("full_120", snapshot(&b.grid("HDMI-A-1", 120)));
}

fn chip(glyph: char, text: Option<&str>, look: ChipLook) -> TimerChip {
    TimerChip { glyph, text: text.map(str::to_string), look }
}

/// A running chip in the yellow (icon, then text under `full`), a paused one dim,
/// `done` in warn, the idle glyph dim, nothing without a chip.
#[test]
fn the_timer_chip_by_look() {
    use alpheus_vocab::timer::{chip_look::ChipLook, timer_chip::DONE, timer_chip::TIMER};
    let at = |c: &TimerChip, mc| draw(&timer(Some(c), mc).unwrap());
    let running = chip(TIMER, Some("25m"), ChipLook::Running);
    assert_eq!(at(&running, FULL), ("\u{f051b} 25m".into(), "yyyyy".into()));
    assert_eq!(at(&running, ICONS), ("\u{f051b} 25m".into(), "yy...".into()), "only the glyph (and its space) under icons");
    assert_eq!(at(&running, ModuleColors::None), ("\u{f051b} 25m".into(), ".....".into()));
    assert_eq!(at(&running, ModuleColors::Pills).1, "yyyyy", "pills lays out as full");
    let paused = chip(PAUSE, Some("24m"), ChipLook::Paused);
    for mc in [ModuleColors::None, ICONS, FULL] {
        assert_eq!(at(&paused, mc), ("\u{f03e4} 24m".into(), "mmmmm".into()), "{mc:?}");
    }
    let done = chip(DONE, Some("done"), ChipLook::Done);
    for mc in [ModuleColors::None, ICONS, FULL] {
        assert_eq!(at(&done, mc), ("\u{f009e} done".into(), "wwwwww".into()), "{mc:?}");
    }
    // A shutdown in its last minute reads like `done`: warn, glyph and text.
    let warn = chip('\u{23fb}', Some("1m"), ChipLook::Warn);
    for mc in [ModuleColors::None, ICONS, FULL] {
        assert_eq!(at(&warn, mc), ("\u{23fb} 1m".into(), "wwww".into()), "{mc:?}");
    }
    let idle = chip(TIMER, None, ChipLook::Idle);
    for mc in [ModuleColors::None, ICONS, FULL] {
        assert_eq!(at(&idle, mc), ("\u{f051b}".into(), "m".into()), "{mc:?}");
    }
    let s = timer(Some(&running), FULL).unwrap();
    assert_eq!((s.module, &s.target), (ModuleId::Timer, &Some(Target::Module(ModuleId::Timer))), "one click zone");
    assert!(timer(None, FULL).is_none());
    for (c, withheld) in [(&running, false), (&paused, true), (&done, false), (&idle, true)] {
        assert_eq!(timer(Some(c), FULL).unwrap().withhold_hue, withheld, "{:?}", c.look);
    }
}

/// The glyph only while on, always green whatever `module_colors` says.
#[test]
fn the_shield_glyph_shows_only_while_on() {
    for mc in [ModuleColors::None, ICONS, FULL, ModuleColors::Pills] {
        let mut b = full_bar();
        b.shield = Some(alpheus_vocab::shield::shield_view::ShieldView {
            state: Some(true),
            switching: false,
            failed_until: None,
            can_list: true,
            can_allow: true,
        });
        assert_eq!(bar_styles(&mut b, mc, "\u{f0498}"), "g", "in the bar under {mc:?}");
        let s = shield(Some(true)).unwrap_or_else(|| panic!("{mc:?}"));
        assert_eq!(draw(&s), ("\u{f0498}".into(), "g".into()), "{mc:?}");
        assert_eq!((s.module, &s.target, s.withhold_hue), (ModuleId::Shield, &Some(Target::Module(ModuleId::Shield)), true));
    }
    assert!(shield(Some(false)).is_none(), "off: nothing");
    assert!(shield(None).is_none(), "unknown: nothing");
}

fn kb(layout: Option<&str>, mode: Option<&str>) -> Feed<CompositorState> {
    Feed::Ready(CompositorState { layout: layout.map(String::from), mode: mode.map(String::from), ..Default::default() })
}

const SHORT: KeyboardConfig = KeyboardConfig { short: true, show_mode: true };

#[test]
fn the_keyboard_segment_shows_the_layout_and_the_mode() {
    let s = keyboard(&kb(Some("English (US)"), Some("default")), &SHORT).unwrap();
    assert_eq!(KEYBOARD, '\u{f030c}');
    assert_eq!((s.module, &s.target, s.withhold_hue), (ModuleId::Keyboard, &None, false), "display only: no click zone");
    let full = KeyboardConfig { short: false, ..SHORT };
    let quiet = KeyboardConfig { show_mode: false, ..SHORT };
    // (layout, mode, config, shown text and, where checked, tint: None text when the segment is absent)
    let rows = [
        (Some("English (US)"), Some("default"), &SHORT, Some("\u{f030c} us"), Some("....")),
        (Some("English (US)"), None, &full, Some("\u{f030c} English (US)"), None),
        (Some("English (US)"), Some("resize"), &SHORT, Some("\u{f030c} us resize"), Some("....aaaaaaa")),
        (None, Some("resize"), &SHORT, Some("\u{f030c} resize"), Some(".aaaaaaa")),
        (Some("English (US)"), Some("resize"), &quiet, Some("\u{f030c} us"), None),
        (None, Some("resize"), &quiet, None, None),
        (None, Some("default"), &SHORT, None, None),
        (None, None, &SHORT, None, None),
    ];
    for (layout, mode, config, text, tint) in rows {
        let shown = keyboard(&kb(layout, mode), config).map(|s| draw(&s));
        assert_eq!(shown.as_ref().map(|d| d.0.as_str()), text, "{layout:?} {mode:?}");
        if let (Some(d), Some(tint)) = (&shown, tint) {
            assert_eq!(d.1, tint, "{layout:?} {mode:?}: the mode in the accent");
        }
    }
    assert!(keyboard(&Feed::Down, &SHORT).is_none(), "not a status that can be down");
    assert!(keyboard(&Feed::Waiting, &SHORT).is_none());
}

#[test]
fn quick_cell_draws_its_glyph() {
    let mut c = crate::test_config::classic_config();
    assert_eq!(draw(&quick(&c.quick).unwrap()).0, "\u{F062E}");
    c.quick.glyph = "Q".into();
    let s = quick(&c.quick).unwrap();
    assert_eq!((draw(&s).0.as_str(), s.target.clone()), ("Q", Some(Target::Module(ModuleId::Quick))));
}

#[test]
fn quick_glyph_empty_draws_no_cell() {
    let mut c = crate::test_config::classic_config();
    c.quick.glyph = String::new();
    assert!(quick(&c.quick).is_none());
    let mut b = Bar::new(c);
    b.config.modules = vec![ModuleId::Quick];
    assert!(!b.grid("eDP-1", 80).zones().iter().any(|z| z.target == Target::Module(ModuleId::Quick)));
}
