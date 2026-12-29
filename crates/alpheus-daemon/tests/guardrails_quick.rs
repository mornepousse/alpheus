//! The quick panel's command allowlist: every command it can build is one of the exact shapes.
//! Separate from `guardrails.rs`, which sits at its ceiling.

use alpheus_bar::input::button::Button;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::radios::rfkill::airplane::Airplane;
use alpheus_config::panels::{quick_config::QuickConfig, toggle_config::ToggleConfig};
use alpheus_quick::layout::{line, row};
use alpheus_quick::panel::backlight::Backlight;
use alpheus_quick::panel::focus::Focus;
use alpheus_quick::panel::live::Live;
use alpheus_quick::panel::quick::{self, Quick};
use alpheus_quick::panel::quick_action::QuickAction;
use alpheus_sources::bluetooth::bt_adapter::BtAdapter;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::bluetooth::bt_view::BtView;
use alpheus_sources::network::portal_ask::PortalAsk;
use alpheus_sources::network::vpn::active_vpn::ActiveVpn;
use alpheus_sources::network::vpn::vpn_kind::VpnKind;
use alpheus_sources::network::vpn::vpn_profile::VpnProfile;
use alpheus_sources::network::vpn::vpn_state::VpnState;
use alpheus_sources::network::wifi::access_point::AccessPoint;
use alpheus_sources::network::wifi::saved_wifi::SavedWifi;
use alpheus_sources::network::wifi::security::Security;
use alpheus_sources::network::wifi::wifi_device::WifiDevice;
use alpheus_sources::network::wifi::wifi_state::WifiState;
use alpheus_sources::power::profile::Profile;
use alpheus_sources::power::profile_state::ProfileState;
use alpheus_sources::sound::headset::Headset;
use alpheus_sources::sound::headset_mode::HeadsetMode;
use alpheus_sources::sound::sink::Sink;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// Every command the panel can build — every key on every row (twice: the
/// confirmation's second activation), the outputs detail, every press of every cell with every
/// button (twice), the wheel both ways — is one of the exact shapes; the configured commands run as
/// given. And each shape is reached.
/// The private values of the fixtures below: the SSIDs, the audio device names, the VPN profile
/// names and the connections' UUIDs. Each is checked to be one the commands really carry.
const PRIVATE: [&str; 13] = [
    "Maison-Test",
    "Bureau-Test",
    "Cafe-Libre",
    "Atelier-Test",
    "Speaker",
    "AG06/AG03",
    "CasqueBT",
    "VPN-Test-1",
    "WG-Test",
    "11111111-2222-4333-8444-555555555555",
    "33333333-4444-4555-8666-777777777777",
    "00000000-0000-4000-8000-000000000001",
    "00000000-0000-4000-8000-000000000002",
];

/// The log words (`what`) that carry a private value of the fixtures, whatever its case: `quick:
/// <what>` is written to the log as it is (spawn.rs). `calls` proves the list is live: at least
/// four of `PRIVATE`'s values reach a command line, so a `what` built from an argument would too.
fn whats_naming(whats: &[String], calls: &[String]) -> Vec<String> {
    let source = include_str!("guardrails_quick.rs");
    for word in PRIVATE {
        assert!(source.matches(word).count() >= 2, "{word} is no longer in a fixture: PRIVATE follows the fixtures");
    }
    assert!(PRIVATE.iter().filter(|w| calls.iter().any(|c| c.contains(*w))).count() >= 4, "the fixtures' values reach the commands");
    let lower: Vec<String> = PRIVATE.iter().map(|w| w.to_lowercase()).collect();
    whats.iter().filter(|what| lower.iter().any(|w| what.to_lowercase().contains(w))).cloned().collect()
}

/// The log words of one action: one per command it runs.
fn whats_of(a: &QuickAction) -> Vec<String> {
    match a {
        QuickAction::Run { what, .. } | QuickAction::RunAndClose { what, .. } | QuickAction::RunSecret { what, .. } => vec![what.clone()],
        QuickAction::RunEach(each) => each.iter().map(|(_, what)| what.clone()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn every_quick_command_stays_on_the_allowlist() {
    const UUID_HOME: &str = "11111111-2222-4333-8444-555555555555";
    const UUID_SAVED: &str = "33333333-4444-4555-8666-777777777777";
    const UUID_VPN_1: &str = "00000000-0000-4000-8000-000000000001";
    const UUID_VPN_2: &str = "00000000-0000-4000-8000-000000000002";
    let config = QuickConfig {
        keep_awake: ToggleConfig { toggle: Some(alpheus_common::exec::argv::Argv::fixed(&["fake-keep-awake"])), state: String::new() },
        night_light: ToggleConfig {
            toggle: Some(alpheus_common::exec::argv::Argv::fixed(&["fake-night", "--toggle"])),
            state: String::new(),
        },
        logout: Some(alpheus_common::exec::argv::Argv::fixed(&["fake-logout"])),
        wifi_more: alpheus_common::exec::argv::Override::Run(alpheus_common::exec::argv::Argv::fixed(&["fake-more"])),
        vpn_more: alpheus_common::exec::argv::Override::Run(alpheus_common::exec::argv::Argv::fixed(&["fake-vpn-more"])),
        mixer: alpheus_common::exec::argv::Override::Run(alpheus_common::exec::argv::Argv::fixed(&["fake-mixer"])),
        ..QuickConfig::default()
    };
    let sound = SoundState {
        sink: Some(Volume { percent: 64, muted: false }),
        source: Some(Volume { percent: 100, muted: false }),
        ..SoundState::default()
    };
    let profile = ProfileState { active: Some(Profile::Balanced), offered: Profile::ALL.to_vec() };
    let live = Live { sound: Some(&sound), dnd: Some(false), profile: Some(&profile), ..Live::bare(&config) };
    let sinks = vec![Sink { id: 99, label: "Speaker".into(), default: false }, Sink { id: 122, label: "AG06/AG03".into(), default: true }];
    let backlight = Backlight { device: "intel_backlight".into(), percent: 50 };
    let fresh = || {
        let mut q = Quick::new(Focus::Top, &live, sinks.clone(), Some(backlight.clone()), [Some(false), None], 40);
        q.set_headset(Some(Headset { device: 61, label: "CasqueBT".into(), active: HeadsetMode::HiFi, hifi: 1, mic: 3 }));
        q.set_kbd(Some(Kbd { device: "fake::kbd_backlight".into(), level: 1, max: 2 }));
        q.set_airplane(Some(Airplane::Off));
        q
    };
    let t = Instant::now();
    // A second activation counts only from CONFIRM_AFTER on; past COALESCE too.
    let later = t + quick::CONFIRM_AFTER.max(quick::follow::COALESCE);
    let mut calls: Vec<String> = Vec::new();
    let mut record = |a: QuickAction| match a {
        QuickAction::Run { argv, .. } | QuickAction::RunSecret { argv, .. } => calls.push(argv.join(" ")),
        QuickAction::RunAndClose { argv, .. } => calls.push(argv.as_slice().join(" ")),
        QuickAction::RunEach(each) => calls.extend(each.iter().map(|(argv, _)| argv.join(" "))),
        _ => {}
    };
    // What each command is called in the log (`quick: <what>`, spawn.rs), kept before the command is.
    let mut whats: Vec<String> = Vec::new();
    let mut record = |a: QuickAction| {
        whats.extend(whats_of(&a));
        record(a);
    };
    let keys = [Key::Up, Key::Down, Key::Left, Key::Right, Key::Char(' '), Key::Char('s'), Key::Enter, Key::Home, Key::End, Key::Escape];
    for row in row::shown(&live, &fresh()) {
        for k in keys {
            let mut q = fresh();
            q.selected = row;
            record(q.key(&live, k, false, t));
            record(q.key(&live, k, false, later));
        }
    }
    // Airplane mode on: every key on every row and every press again, from that state.
    let fresh_on = || {
        let mut q = fresh();
        q.set_airplane(Some(Airplane::On));
        q
    };
    for row in row::shown(&live, &fresh_on()) {
        for k in keys {
            let mut q = fresh_on();
            q.selected = row;
            record(q.key(&live, k, false, t));
            record(q.key(&live, k, false, later));
        }
    }
    for y in 0..line::lines(&live, &fresh_on()).len() as u16 {
        for x in 0..quick::WIDTH + 2 {
            for b in [Button::Left, Button::Right, Button::Middle] {
                let mut q = fresh_on();
                record(q.press(&live, (x, y), b, t));
                record(q.press(&live, (x, y), b, later));
            }
        }
    }
    let mut q = fresh();
    for k in [Key::Enter, Key::Up, Key::Enter, Key::Down, Key::Enter] {
        record(q.key(&live, k, false, t));
    }
    let lines = line::lines(&live, &fresh()).len() as u16;
    for y in 0..lines {
        for x in 0..quick::WIDTH + 2 {
            for b in [Button::Left, Button::Right, Button::Middle] {
                let mut q = fresh();
                record(q.press(&live, (x, y), b, t));
                record(q.press(&live, (x, y), b, later));
            }
            for steps in [-1, 1, -3] {
                record(fresh().scroll(&live, Some((x, y)), steps, t));
            }
        }
    }
    // The Wi-Fi row and its detail, the radio on and off, a network of every
    // kind; every key on every pick (twice), every press of every cell with every button (twice).
    let ap = |s: &str, strength: u8, security: Security| AccessPoint { ssid: s.as_bytes().to_vec(), strength, security };
    let wifi_state = |enabled: bool| WifiState {
        enabled,
        device: Some(WifiDevice {
            state: 100,
            active: Some(ap("Maison-Test", 80, Security::Psk)),
            active_uuid: Some(UUID_HOME.into()),
            access_points: Some(vec![
                ap("Maison-Test", 80, Security::Psk),
                ap("Bureau-Test", 60, Security::Psk),
                ap("Cafe-Libre", 40, Security::Open),
                ap("Labo-Test", 70, Security::Enterprise),
                ap("Vieux-Test", 50, Security::Other),
                ap("-x", 30, Security::Open),
                ap("Atelier-Test", 20, Security::Open),
            ]),
            saved: Some(vec![
                SavedWifi { uuid: UUID_HOME.into(), ssid: b"Maison-Test".to_vec() },
                SavedWifi { uuid: UUID_SAVED.into(), ssid: b"Atelier-Test".to_vec() },
            ]),
        }),
        stale: false,
    };
    for enabled in [true, false] {
        const UUID_NEW: &str = "22222222-3333-4444-8555-666666666666";
        let fresh_wifi = || {
            let mut q = fresh();
            q.set_wifi(Some(wifi_state(enabled)), t);
            q.wifi.share = Some("/fake/bin/alpheus-wifi-qr".into());
            q.selected = row::Row::Wifi;
            q
        };
        for k in keys {
            record(fresh_wifi().key(&live, k, false, t));
        }
        let mut opened = fresh_wifi();
        record(opened.key(&live, Key::Enter, false, t));
        let picks = opened.wifi.networks().len() + 1;
        for down in 0..=picks {
            for k in keys {
                let mut q = opened.clone();
                for _ in 0..down {
                    q.key(&live, Key::Down, false, t);
                }
                record(q.key(&live, k, false, t));
                record(q.key(&live, k, false, later));
            }
        }
        let n = line::lines(&live, &opened).len() as u16;
        for y in 0..n {
            for x in 0..quick::WIDTH + 2 {
                for b in [Button::Left, Button::Right, Button::Middle] {
                    let mut q = opened.clone();
                    record(q.press(&live, (x, y), b, t));
                    record(q.press(&live, (x, y), b, later));
                }
            }
        }
        // A portal: `Log in…` is a row of the detail (it runs no command itself) and opening the detail asks
        // for the connectivity check, once.
        let portal = Live { portal: PortalAsk { login: true, recheck: true }, ..live };
        let mut with_portal = fresh_wifi();
        record(with_portal.key(&portal, Key::Enter, false, t));
        for down in 0..=picks + 1 {
            for k in keys {
                let mut q = with_portal.clone();
                for _ in 0..down {
                    q.key(&portal, Key::Down, false, t);
                }
                record(q.key(&portal, k, false, t));
            }
        }
        for y in 0..line::lines(&portal, &with_portal).len() as u16 {
            for x in 0..quick::WIDTH + 2 {
                record(with_portal.clone().press(&portal, (x, y), Button::Left, t));
            }
        }
        // The password field, then a failure with the profile nmcli made: `--ask`, then the cleanup.
        let mut q = opened.clone();
        q.wifi.pick = alpheus_quick::details::wifi::pick::Pick::Network(b"Bureau-Test".to_vec());
        record(q.key(&live, Key::Enter, false, t));
        for ch in "fake-pass".chars() {
            record(q.key(&live, Key::Char(ch), false, t));
        }
        record(q.key(&live, Key::Enter, false, t));
        let mut failing = wifi_state(enabled);
        if let Some(d) = failing.device.as_mut() {
            d.saved.get_or_insert_with(Vec::new).push(SavedWifi { uuid: UUID_NEW.into(), ssid: b"Bureau-Test".to_vec() });
            d.state = 60;
        }
        record(q.set_wifi(Some(failing.clone()), t).into_action());
        if let Some(d) = failing.device.as_mut() {
            d.state = 30;
        }
        record(q.set_wifi(Some(failing), t).into_action());
        record(q.due(t + alpheus_quick::details::wifi::CONNECT_TIMEOUT).run.into_iter().next().unwrap_or(QuickAction::Nothing));
    }
    // The VPN row and its detail with one profile of each kind, active or not; every
    // key on every pick (twice), every press of every cell with every button (twice).
    let vpn_state = |active: bool| VpnState {
        profiles: vec![
            VpnProfile { uuid: UUID_VPN_1.into(), name: "VPN-Test-1".into(), kind: VpnKind::Plugin, last_used: 10, asks: false },
            VpnProfile { uuid: UUID_VPN_2.into(), name: "WG-Test".into(), kind: VpnKind::WireGuard, last_used: 20, asks: true },
        ],
        active: if active { vec![ActiveVpn { uuid: UUID_VPN_1.into(), state: 2 }] } else { Vec::new() },
    };
    for active in [false, true] {
        let fresh_vpn = || {
            let mut q = fresh();
            q.set_vpn(Some(vpn_state(active)), t);
            q.selected = row::Row::Vpn;
            q
        };
        for k in keys {
            record(fresh_vpn().key(&live, k, false, t));
        }
        let mut opened = fresh_vpn();
        record(opened.key(&live, Key::Enter, false, t));
        for down in 0..=3 {
            for k in keys {
                let mut q = opened.clone();
                for _ in 0..down {
                    q.key(&live, Key::Down, false, t);
                }
                record(q.key(&live, k, false, t));
                record(q.key(&live, k, false, later));
            }
        }
        let n = line::lines(&live, &opened).len() as u16;
        for y in 0..n {
            for x in 0..quick::WIDTH + 2 {
                for b in [Button::Left, Button::Right, Button::Middle] {
                    let mut q = opened.clone();
                    record(q.press(&live, (x, y), b, t));
                    record(q.press(&live, (x, y), b, later));
                }
            }
        }
    }
    // Space on the row with rfkill holding the adapter off unblocks it.
    let bt_off = Live { bluetooth: Some(&BtState::Off), ..live };
    let mut q = Quick::new(Focus::Top, &bt_off, sinks.clone(), Some(backlight.clone()), [Some(false), None], 40);
    q.bt.view =
        Some(BtView { adapter: Some(BtAdapter { path: "/org/bluez/hci0".into(), powered: false, blocked: true }), ..BtView::default() });
    q.selected = row::Row::Bluetooth;
    record(q.key(&bt_off, Key::Char(' '), false, t));
    // The paced paths: a second slider key inside the window waits; the
    // window's end (`due`) or the panel closing (`flush`) sends it. Each path is driven on its own.
    let line = |a: &QuickAction| match a {
        QuickAction::Run { argv, .. } => Some(argv.join(" ")),
        QuickAction::RunAndClose { argv, .. } => Some(argv.as_slice().join(" ")),
        _ => None,
    };
    let soon = t + Duration::from_millis(1);
    let (mut by_due, mut by_flush) = (Vec::new(), Vec::new());
    for row in row::shown(&live, &fresh()) {
        for k in keys {
            let mut q = fresh();
            q.selected = row;
            record(q.key(&live, k, false, t));
            record(q.key(&live, k, false, soon));
            by_flush.extend(q.clone().flush().iter().filter_map(line));
            by_due.extend(q.due(t + quick::follow::COALESCE).run.iter().filter_map(line));
            by_flush.extend(q.flush().iter().filter_map(line));
        }
    }
    for paced in [
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 74%",
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 54%",
        "brightnessctl --class=backlight --device=intel_backlight set 60%",
        "brightnessctl --class=backlight --device=intel_backlight set 40%",
    ] {
        assert!(by_due.iter().any(|c| c == paced), "{paced} never sent by due(): {by_due:?}");
        assert!(by_flush.iter().any(|c| c == paced), "{paced} never sent by flush(): {by_flush:?}");
    }
    calls.extend(by_due);
    calls.extend(by_flush);
    // Absolute levels only, 0 to 100 (`min` up); never a relative step.
    let percent = |n: &str, min: u8| {
        n.strip_suffix('%')
            .filter(|d| !d.is_empty() && d.len() <= 3 && d.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|d| d.parse::<u8>().ok())
            .is_some_and(|p| (min..=100).contains(&p))
    };
    let configured = [
        "fake-keep-awake",
        "fake-night --toggle",
        "fake-logout",
        "alpheus-lock",
        "systemctl reboot",
        "systemctl poweroff",
        "fake-more",
        "fake-vpn-more",
        "fake-mixer",
    ];
    for c in &calls {
        // one row per allowed command.
        #[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
        let ok = match c.split(' ').collect::<Vec<_>>().as_slice() {
            ["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", n] => percent(n, 0),
            ["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@" | "@DEFAULT_AUDIO_SOURCE@", "toggle"] => true,
            ["wpctl", "set-default", id] => ["99", "122"].contains(id),
            ["wpctl", "set-profile", id, idx] => *id == "61" && ["1", "3"].contains(idx),
            ["brightnessctl", "--class=backlight", "--device=intel_backlight", "set", n] => percent(n, 1), // never below 1 % (docs/decisions.md)
            ["brightnessctl", "--class=leds", "--device=fake::kbd_backlight", "set", n] => ["0", "1", "2"].contains(n), // the device's own levels
            ["powerprofilesctl", "set", p] => ["power-saver", "balanced", "performance"].contains(p),
            ["nmcli", "radio", "wifi", "on" | "off"] => true,
            ["nmcli", "device", "wifi", "rescan"] => true,
            ["nmcli", "networking", "connectivity", "check"] => true,
            ["nmcli", "connection", "up" | "down", "uuid", u] => [UUID_HOME, UUID_SAVED, UUID_VPN_1, UUID_VPN_2].contains(u),
            ["nmcli", "device", "wifi", "connect", ssid] => *ssid == "Cafe-Libre",
            ["nmcli", "--ask", "device", "wifi", "connect", ssid] => *ssid == "Bureau-Test",
            ["nmcli", "connection", "delete", "uuid", u] => *u == "22222222-3333-4444-8555-666666666666",
            ["/fake/bin/alpheus-wifi-qr", "--uuid", u] => *u == UUID_HOME,
            ["rfkill", "unblock", "bluetooth"] => true,
            ["rfkill", "block" | "unblock", "wlan", "bluetooth", "wwan"] => true, // airplane mode: by type, never an index
            _ => configured.contains(&c.as_str()),
        };
        assert!(ok, "command outside the allowlist: {c}");
        assert!(!c.to_lowercase().contains("dpms") && !c.contains("suspend") && !c.contains("hibernate"), "{c}");
    }
    assert!(!calls.iter().any(|c| c.ends_with(" -x")), "a refused SSID never reaches nmcli: {calls:?}");
    assert_eq!(whats_naming(&whats, &calls), Vec::<String>::new(), "a log line names a fixed word, never what the user's machine holds");
    let canary =
        ["wifi connect".to_string(), "wifi connect Bureau-Test".to_string(), "vpn up 00000000-0000-4000-8000-000000000001".to_string()];
    assert_eq!(whats_naming(&canary, &calls), canary[1..], "the guard sees an SSID and a UUID in a log word");
    assert!(!calls.iter().any(|c| c.contains("fake-pass")), "the password is never an argument: {calls:?}");
    for expected in [
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 69%",
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 59%",
        "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 50%",
        "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
        "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle",
        "wpctl set-default 99",
        "wpctl set-profile 61 3",
        "brightnessctl --class=backlight --device=intel_backlight set 55%",
        "brightnessctl --class=backlight --device=intel_backlight set 45%",
        "brightnessctl --class=backlight --device=intel_backlight set 50%",
        "brightnessctl --class=leds --device=fake::kbd_backlight set 2",
        "brightnessctl --class=leds --device=fake::kbd_backlight set 0",
        "powerprofilesctl set performance",
        "fake-keep-awake",
        "fake-night --toggle",
        "fake-logout",
        "alpheus-lock",
        "systemctl reboot",
        "systemctl poweroff",
        "nmcli radio wifi off",
        "nmcli radio wifi on",
        "nmcli device wifi rescan",
        "nmcli networking connectivity check",
        "nmcli connection down uuid 11111111-2222-4333-8444-555555555555",
        "nmcli connection up uuid 33333333-4444-4555-8666-777777777777",
        "nmcli device wifi connect Cafe-Libre",
        "nmcli --ask device wifi connect Bureau-Test",
        "nmcli connection delete uuid 22222222-3333-4444-8555-666666666666",
        "/fake/bin/alpheus-wifi-qr --uuid 11111111-2222-4333-8444-555555555555",
        "nmcli connection up uuid 00000000-0000-4000-8000-000000000001",
        "nmcli connection down uuid 00000000-0000-4000-8000-000000000001",
        "fake-more",
        "fake-vpn-more",
        "fake-mixer",
        "rfkill unblock bluetooth",
        "rfkill block wlan bluetooth wwan",
        "rfkill unblock wlan bluetooth wwan",
    ] {
        assert!(calls.iter().any(|c| c == expected), "{expected} never reached: {calls:?}");
    }
}
