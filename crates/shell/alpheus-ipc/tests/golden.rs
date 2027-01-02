//! The golden fixtures of the shell–center contract: every verb and every reply body has its bytes
//! in `tests/golden/`, and the two files both programs read (`displays.toml`, bar.toml's `[quick]`
//! and `[power]`) have a sample there. A center built from one tree talks to a daemon built from
//! another only while these hold.
//!
//! A change of bytes is a protocol change: it is made on purpose, then recorded again with
//! `ALPHEUS_RECORD_GOLDEN=1 cargo test -p alpheus-ipc --test golden -- --ignored record_golden`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use alpheus_common::exec::argv::Argv;
use alpheus_common::settings::keys;
use alpheus_common::settings::keys::page::Page;
use alpheus_ipc::backends::power::session_commands::SessionCommands;
use alpheus_ipc::config::power_menu::PowerConfig;
use alpheus_ipc::config::power_menu::entry::PowerEntryConfig;
use alpheus_ipc::displays::active::Active;
use alpheus_ipc::displays::geometry::align::Align;
use alpheus_ipc::displays::geometry::placement::Placement;
use alpheus_ipc::displays::geometry::relation::Relation;
use alpheus_ipc::displays::mode::Mode;
use alpheus_ipc::displays::output::Output;
use alpheus_ipc::displays::profiles::screen::ProfileScreen;
use alpheus_ipc::displays::profiles::{self, Profile};
use alpheus_ipc::displays::scale::Scale;
use alpheus_ipc::displays::step::Step;
use alpheus_ipc::displays::wire::status::Status;
use alpheus_ipc::displays::wire::trial_end::TrialEnd;
use alpheus_ipc::displays::wire::trial_state::TrialState;
use alpheus_ipc::displays::wire::{self as displays_wire, Snapshot};
use alpheus_ipc::launcher_ipc::decode::{RequestDecoder, decode_reply};
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::encode::{encode_reply, encode_request};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use alpheus_ipc::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_ipc::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_ipc::launcher_ipc::verbs::custom::{CustomHue, CustomVerb};
use alpheus_ipc::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_ipc::launcher_ipc::verbs::night_set::NightSet;
use alpheus_ipc::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow;
use alpheus_ipc::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_ipc::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_ipc::launcher_ipc::verbs::timer::TimerVerb;
use alpheus_ipc::launcher_ipc::verbs::wallpaper::WallpaperVerb;
use alpheus_ipc::wire::battery::info::BatteryInfo;
use alpheus_ipc::wire::battery::{self, BatteryBody};
use alpheus_ipc::wire::night::state::NightState;
use alpheus_ipc::wire::night::{self, NightBody};
use alpheus_ipc::wire::settings::origin::Origin;
use alpheus_ipc::wire::settings::row::Row;
use alpheus_ipc::wire::settings::{self, SettingsBody};
use alpheus_ipc::wire::shield::blocked_device::BlockedDevice;
use alpheus_ipc::wire::shield::{self, ShieldBody};

/// A fixed value of the contract.
enum Value {
    Request(Request),
    Reply(Reply),
    Snapshot(Snapshot),
    Desired(Vec<Step>),
    Battery(BatteryBody),
    Night(NightBody),
    Shield(ShieldBody),
    Settings(SettingsBody),
    Apps(Vec<String>),
}

impl Value {
    fn encode(&self) -> Vec<u8> {
        match self {
            Value::Request(r) => encode_request(r),
            Value::Reply(r) => encode_reply(r),
            Value::Snapshot(s) => displays_wire::encode_snapshot(s).into_bytes(),
            Value::Desired(s) => displays_wire::encode_desired(s).into_bytes(),
            Value::Battery(b) => battery::encode(b).into_bytes(),
            Value::Night(n) => night::encode(n).into_bytes(),
            Value::Shield(s) => shield::encode(s).into_bytes(),
            Value::Settings(s) => settings::encode(s).expect("settings body").into_bytes(),
            Value::Apps(a) => settings::encode_apps(a).expect("apps body").into_bytes(),
        }
    }

    /// `bytes` decode to this value.
    fn assert_decoded_from(&self, name: &str, bytes: &[u8]) {
        let body = || std::str::from_utf8(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        match self {
            Value::Request(r) => {
                let got = RequestDecoder::new().feed(bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
                assert_eq!(got.as_ref(), Some(r), "{name}");
            }
            Value::Reply(r) => assert_eq!(decode_reply(bytes).as_ref().ok(), Some(r), "{name}"),
            Value::Snapshot(s) => assert_eq!(displays_wire::decode_snapshot(body()).as_ref(), Ok(s), "{name}"),
            Value::Desired(s) => assert_eq!(displays_wire::decode_desired(body()).as_ref(), Ok(s), "{name}"),
            Value::Battery(b) => assert_eq!(battery::decode(body()).as_ref(), Ok(b), "{name}"),
            Value::Night(n) => assert_eq!(night::decode(body()).as_ref(), Ok(n), "{name}"),
            Value::Shield(s) => assert_eq!(shield::decode(body()).as_ref(), Ok(s), "{name}"),
            Value::Settings(s) => assert_eq!(settings::decode(body()).as_ref(), Ok(s), "{name}"),
            Value::Apps(a) => assert_eq!(settings::decode_apps(body()).as_ref(), Ok(a), "{name}"),
        }
    }
}

fn requests() -> Vec<(String, Request)> {
    let mut out: Vec<(String, Request)> = [
        ("toggle", Request::Toggle),
        ("close", Request::Close),
        ("calc", Request::Calc),
        ("windows", Request::Windows),
        ("notes", Request::Notes),
        ("notes-append", Request::NotesAppend("buy milk".into())),
        ("clipboard", Request::Clipboard),
        ("clipboard-clear", Request::ClipboardClear),
        ("tools", Request::Tools),
        ("binds", Request::Binds),
        ("kill", Request::Kill),
        ("power", Request::Power),
        ("dnd-on-for", Request::DndOn(DndEnd::For(3600))),
        ("dnd-on-until", Request::DndOn(DndEnd::Until(1_800_000_000))),
        ("clear-notifications", Request::ClearNotifications),
        ("failed-refresh", Request::FailedRefresh),
        ("outputs", Request::Outputs),
        ("outputs-try", Request::OutputsTry("DP-1 1920x1080@60 0 0 1000 0\n".into())),
        ("outputs-keep", Request::OutputsKeep),
        ("outputs-revert", Request::OutputsRevert),
        ("battery", Request::Battery),
        ("battery-full", Request::BatteryAsk(true)),
        ("battery-keep", Request::BatteryAsk(false)),
        ("night-light", Request::NightLight),
        ("shield-devices", Request::ShieldDevices),
        ("shield-allow-id", Request::ShieldAllowId(7)),
        ("portal-login", Request::PortalLogin),
        (
            "dmenu",
            Request::Dmenu {
                prompt: Some("Choose".into()),
                lines: vec!["one".into(), "two".into()],
                flags: DmenuFlags { index: true, password: true, visible: Some(5), columns: false },
            },
        ),
        (
            "dmenu-columns",
            Request::Dmenu { prompt: None, lines: vec!["a\tb".into()], flags: DmenuFlags { columns: true, ..DmenuFlags::default() } },
        ),
        ("dmenu-plain", Request::Dmenu { prompt: None, lines: vec!["one".into()], flags: DmenuFlags::default() }),
        ("center", Request::Center(CenterAsk::default())),
        ("center-preset", Request::Center(CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("errors".into())) })),
        ("center-tool", Request::Center(CenterAsk { tab: Some("settings/bar".into()), then: Some(CenterThen::Tool("audio".into())) })),
    ]
    .into_iter()
    .map(|(n, r)| (n.to_string(), r))
    .collect();
    out.extend(BarVerb::ALL.map(|v| (format!("bar-{}", v.word()), Request::Bar(v))));
    out.extend(CaptureVerb::ALL.map(|v| (format!("capture-{}", v.word()), Request::Capture(v))));
    out.extend(DndVerb::ALL.map(|v| (format!("dnd-{}", v.word()), Request::Dnd(v))));
    out.extend(NightSet::ALL.map(|v| (format!("night-light-{}", v.word()), Request::NightLightSet(v))));
    out.extend(OsdVerb::ALL.map(|v| (format!("osd-{}", v.word()), Request::Osd(v))));
    out.push(("osd-show-level".into(), Request::OsdShow(OsdShow::Level { icon: Some('B'), percent: 70 })));
    out.push(("osd-show-text".into(), Request::OsdShow(OsdShow::Text { icon: Some('W'), label: "WireGuard".into(), word: "on".into() })));
    out.push((
        "custom-set".into(),
        Request::Custom(CustomVerb::Set {
            id: "weather".into(),
            icon: Some('W'),
            text: "18C".into(),
            hue: Some(CustomHue::Cyan),
            tooltip: "Clear".into(),
            ttl: Some(1800),
        }),
    ));
    out.push(("custom-clear".into(), Request::Custom(CustomVerb::Clear { id: "weather".into() })));
    out.extend(PopupVerb::ALL.map(|v| (format!("popup-{}", v.word()), Request::Popup(v))));
    out.extend(QuickVerb::ALL.map(|v| (format!("quick-{}", v.word().unwrap_or("top")), Request::Quick(v))));
    out.extend(ShieldVerb::ALL.map(|v| (format!("shield-{}", v.word()), Request::Shield(v))));
    out.extend(WallpaperVerb::ALL.map(|v| (format!("wallpaper-{}", v.word()), Request::Wallpaper(v))));
    let timers = [
        TimerVerb::Start(1500),
        TimerVerb::Pomodoro,
        TimerVerb::Stopwatch,
        TimerVerb::Pause,
        TimerVerb::Resume,
        TimerVerb::Toggle,
        TimerVerb::Stop,
        TimerVerb::Skip,
        TimerVerb::Popup,
        TimerVerb::Shutdown(600),
        TimerVerb::ShutdownCancel,
    ];
    out.extend(timers.map(|v| (format!("timer-{}", v.word()), Request::Timer(v))));
    let key = || "height".to_string();
    let settings = [
        ("list", SettingsVerb::List),
        ("apps", SettingsVerb::Apps),
        ("check", SettingsVerb::Check { key: key(), value: "24".into() }),
        ("set", SettingsVerb::Set { key: key(), value: "24".into() }),
        ("reset", SettingsVerb::Reset(key())),
        ("reset-page", SettingsVerb::ResetPage(Page::Bar)),
        ("check-reset", SettingsVerb::CheckReset(key())),
        ("check-reset-page", SettingsVerb::CheckResetPage(Page::Launcher)),
        ("toml", SettingsVerb::Toml(Page::Appearance)),
    ];
    out.extend(settings.map(|(n, v)| (format!("settings-{n}"), Request::Settings(v))));
    out
}

fn mode(width: u32, height: u32, refresh: u32) -> Mode {
    Mode { width, height, refresh }
}

fn active() -> Active {
    Active { mode: mode(1920, 1080, 60), x: 1920, y: -40, scale: Scale(1250), transform: 1 }
}

fn snapshot(trial: TrialState) -> Snapshot {
    let on = Output {
        name: "DP-1".into(),
        description: "Maker Model 0001".into(),
        compositor_description: "Maker Model 0001 (DP-1)".into(),
        modes: vec![mode(1920, 1080, 60), mode(1280, 720, 0)],
        displaylink: true,
        active: Some(active()),
    };
    let off = Output {
        name: "HDMI-A-1".into(),
        description: "Maker Other".into(),
        compositor_description: String::new(),
        modes: Vec::new(),
        displaylink: false,
        active: None,
    };
    Snapshot { status: Status::Ready, outputs: vec![on, off], trial }
}

fn row(path: &str, origin: Origin, value: &str, file_value: Option<&str>, note: Option<&str>) -> Row {
    let key = keys::key(path).expect("a listed key");
    Row { key, origin, value: value.into(), file_value: file_value.map(Into::into), note: note.map(Into::into) }
}

/// Every reply body (C2), then every reply.
fn bodies() -> Vec<(String, Value)> {
    let full = BatteryInfo {
        limit: Some((40, 80)),
        one_shot: true,
        can_one_shot: true,
        health: Some(93),
        cycles: Some(212),
        on_mains: Some(false),
    };
    let bare = BatteryInfo { limit: None, one_shot: false, can_one_shot: false, health: None, cycles: None, on_mains: None };
    let devices = vec![
        BlockedDevice { id: 4, vid_pid: "0a1b:2c3d".into(), name: "USB stick".into() },
        BlockedDevice { id: 9, vid_pid: "ffff:0000".into(), name: String::new() },
    ];
    let rows = vec![
        row("height", Origin::Saved, "24", Some("28"), None),
        row("modules", Origin::File, "[\"clock\"]", None, Some("restarts the bar")),
    ];
    let mut out: Vec<(&str, Value)> = vec![
        ("battery-off", Value::Battery(BatteryBody::Off)),
        ("battery-full", Value::Battery(BatteryBody::On(full))),
        ("battery-bare", Value::Battery(BatteryBody::On(bare))),
        ("night-off", Value::Night(NightBody::Off)),
        ("night-auto", Value::Night(NightBody::On { state: NightState::Auto, in_use: true })),
        ("night-on-until", Value::Night(NightBody::On { state: NightState::OnUntil(7 * 60 + 5), in_use: false })),
        ("night-off-until", Value::Night(NightBody::On { state: NightState::OffUntil(23 * 60), in_use: true })),
        ("shield-off", Value::Shield(ShieldBody::Off)),
        ("shield-unknown", Value::Shield(ShieldBody::Unknown)),
        ("shield-unlisted", Value::Shield(ShieldBody::Unlisted)),
        ("shield-listed", Value::Shield(ShieldBody::Listed(devices))),
        ("settings", Value::Settings(SettingsBody { rows, shield: true })),
        ("settings-apps", Value::Apps(vec!["Mail".into(), "Chat app".into()])),
        (
            "outputs-desired",
            Value::Desired(vec![Step { output: "DP-1".into(), active: Some(active()) }, Step { output: "HDMI-A-1".into(), active: None }]),
        ),
        ("outputs-snapshot", Value::Snapshot(snapshot(TrialState::None))),
        ("outputs-snapshot-busy", Value::Snapshot(snapshot(TrialState::Busy))),
        ("outputs-snapshot-open", Value::Snapshot(snapshot(TrialState::Open { seconds_left: 12 }))),
        ("outputs-snapshot-ended", Value::Snapshot(snapshot(TrialState::Ended(TrialEnd::ChangedElsewhere)))),
    ];
    let replies = [
        ("done", Reply::Done),
        ("chosen", Reply::Chosen("two".into())),
        ("index", Reply::Index(Some(3))),
        ("index-none", Reply::Index(None)),
        ("cancelled", Reply::Cancelled),
        ("busy", Reply::Busy),
        ("error", Reply::Error("unknown request".into())),
        ("outputs", Reply::Outputs("status off\ntrial none\n".into())),
        ("shield", Reply::Shield("shield: off\n".into())),
        ("battery", Reply::Battery("off\n".into())),
        ("night-light", Reply::NightLight("off\n".into())),
        ("shield-devices", Reply::ShieldDevices("off\n".into())),
        ("settings", Reply::Settings("shield no\n".into())),
        ("restart", Reply::Restart("the module list changes".into())),
    ];
    let replies = replies.map(|(n, r)| (format!("reply-{n}"), Value::Reply(r)));
    let mut all: Vec<(String, Value)> = out.drain(..).map(|(n, v)| (format!("body-{n}"), v)).collect();
    all.extend(replies);
    all
}

fn cases() -> Vec<(String, Value)> {
    let mut all: Vec<(String, Value)> = requests().into_iter().map(|(n, r)| (format!("request-{n}"), Value::Request(r))).collect();
    all.extend(bodies());
    all
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn recorded(name: &str) -> Vec<u8> {
    let path = golden_dir().join(format!("{name}.bin"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
#[ignore = "rewrites tests/golden: run it only for a protocol change made on purpose"]
fn record_golden() {
    // `tests/ignored.sh` runs every ignored test: recording there would bless whatever changed.
    if std::env::var_os("ALPHEUS_RECORD_GOLDEN").is_none() {
        return;
    }
    std::fs::create_dir_all(golden_dir()).unwrap();
    for (name, value) in cases() {
        std::fs::write(golden_dir().join(format!("{name}.bin")), value.encode()).unwrap();
    }
}

#[test]
fn every_value_encodes_to_its_golden_bytes() {
    for (name, value) in cases() {
        assert_eq!(String::from_utf8_lossy(&value.encode()), String::from_utf8_lossy(&recorded(&name)), "{name}");
    }
}

#[test]
fn every_golden_byte_string_decodes_to_its_value() {
    for (name, value) in cases() {
        value.assert_decoded_from(&name, &recorded(&name));
    }
}

/// A verb that is gone, or a case renamed, leaves a fixture nothing reads.
#[test]
fn every_golden_file_has_its_case() {
    let wanted: BTreeSet<String> = cases().into_iter().map(|(n, _)| format!("{n}.bin")).collect();
    let found: BTreeSet<String> = std::fs::read_dir(golden_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".bin"))
        .collect();
    assert_eq!(found, wanted);
}

/// C7: a `displays.toml` written by one side reads the same on the other.
#[test]
fn the_sample_displays_toml_reads_the_same() {
    let screen = |description: &str, connector: &str, placement| ProfileScreen {
        description: description.into(),
        connector: Some(connector.into()),
        enabled: true,
        mode: Some(mode(1920, 1080, 60)),
        scale: Scale::ONE,
        transform: 0,
        placement,
    };
    let left = screen("Maker Model 0001", "DP-1", Placement::Absolute { x: 0, y: 120 });
    let right = ProfileScreen {
        scale: Scale(1500),
        transform: 1,
        ..screen(
            "Maker Other",
            "DP-2",
            Placement::Relative { relation: Relation::RightOf, reference: "Maker Model 0001".into(), align: Align::Center },
        )
    };
    let off = ProfileScreen { connector: None, enabled: false, mode: None, ..screen("Maker Off", "", Placement::Origin) };
    let (read, message) = profiles::load(&golden_dir().join("displays.toml"));
    assert_eq!(message, None);
    assert_eq!(read, [Profile { name: "desk".into(), screens: vec![left, right, off] }]);
}

/// C5: the `[quick]` and `[power]` tables of bar.toml, which the center reads too.
#[test]
fn the_sample_bar_toml_reads_the_same() {
    let argv = |words: &[&'static str]| Some(Argv::fixed(words));
    let (read, message) = SessionCommands::load(&golden_dir().join("bar.toml"));
    assert_eq!(message, None);
    assert_eq!(read.lock, argv(&["my-lock", "--now"]));
    assert_eq!(read.logout, argv(&["my-logout"]));
    assert_eq!(read.reboot, None);
    assert_eq!(read.poweroff, argv(&["systemctl", "poweroff"]), "not set: the default");
    let toggle = |t: alpheus_ipc::backends::power::keep_awake::KeepAwake| (t.toggle, t.state);
    assert_eq!(read.keep_awake.map(toggle), Some((Argv::fixed(&["awake-toggle"]), "file:/run/awake".into())));
    assert_eq!(read.night_light.map(toggle), Some((Argv::fixed(&["night-toggle"]), String::new())));
    assert!(!read.kbd_backlight);
    assert_eq!(read.kbd_backlight_dir, PathBuf::from("/leds"));
    assert!(!read.airplane);
    assert_eq!(read.rfkill_dir, PathBuf::from("/rfkill"));
    assert_eq!(read.dnd_until, (7, 30));
    let entry = PowerEntryConfig {
        name: "Firmware".into(),
        icon: Some("F".into()),
        run: Argv::fixed(&["systemctl", "reboot", "--firmware-setup"]),
        confirm: true,
        countdown: Some(5),
    };
    assert_eq!(read.power, PowerConfig { countdown: 10, builtins: false, entry: vec![entry] });
}
