//! The socket goldens (harness §3.1): every `Request` verb sent, as `alpheus-launch` encodes it,
//! to a daemon in the isolated harness, and the reply's wire bytes compared with
//! `crates/alpheus-daemon/tests/goldens/data/socket/<Verb>.txt`. Two scenarios: `bare` (no bar.toml: the
//! default modules) and `on` (a shorter list, the displays and shield left off: their
//! refusals). Each opening
//! verb is followed by `close`, and the closed launcher's `close` is a case of its own.
//! `ALPHEUS_GOLDEN=record ALPHEUS_ORCHESTRATOR=1` writes the files instead; a recording runs each
//! scenario twice and writes no file for a verb whose replies differ between the two runs.
//! `cargo test -p alpheus-daemon --test socket_goldens -- --ignored --test-threads=1`.

mod common;
#[path = "goldens/io.rs"]
mod io;

use alpheus_common::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_common::launcher_ipc::encode::encode_request;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::socket::socket_path;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
use alpheus_common::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_common::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_common::launcher_ipc::verbs::timer::TimerVerb;
use alpheus_common::launcher_ipc::verbs::wallpaper::WallpaperVerb;
use common::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(10);
/// A reply not there by then is recorded as `<no reply>`: the dmenu-like verbs wait for a person.
const REPLY_WAIT: Duration = Duration::from_secs(5);
/// Between two requests: past the launcher's toggle debounce.
const GAP: Duration = Duration::from_millis(400);

/// The bar of the `on` scenario: the modules every verb can reach without a bus, the OSD on a
/// fake backlight (never /sys).
fn on_bar(backlight: &std::path::Path) -> String {
    format!(
        "modules = [\"launcher\", \"workspaces\", \"window\", \"volume\", \"network\", \"bluetooth\", \"battery\", \
         \"timer\", \"quick\", \"osd\", \"notifications\", \"clock\", \"power\"]\n[osd]\nbacklight_dir = {:?}\n",
        backlight.display().to_string()
    )
}

/// The verbs and their requests, in the order they are sent. `Timer(Shutdown)` and
/// `Settings(Set)` are never sent: the first schedules a power-off, the second restarts the bar.
fn cases() -> Vec<(&'static str, Request)> {
    let mut out = vec![
        ("Close", Request::Close),
        ("Toggle", Request::Toggle),
        ("Close", Request::Close),
        ("Calc", Request::Calc),
        ("Windows", Request::Windows),
        ("Notes", Request::Notes),
        ("Clipboard", Request::Clipboard),
        ("ClipboardClear", Request::ClipboardClear),
        ("Tools", Request::Tools),
        ("Binds", Request::Binds),
        ("Kill", Request::Kill),
        ("Power", Request::Power),
        ("Dnd", Request::Dnd(DndVerb::On)),
        ("Dnd", Request::Dnd(DndVerb::Toggle)),
        ("Dnd", Request::Dnd(DndVerb::Off)),
        ("DndOn", Request::DndOn(DndEnd::For(600))),
        ("DndOn", Request::DndOn(DndEnd::Until(4_102_444_800))),
        ("Dnd", Request::Dnd(DndVerb::Off)),
        ("ClearNotifications", Request::ClearNotifications),
        ("FailedRefresh", Request::FailedRefresh),
        ("Osd", Request::Osd(OsdVerb::Brightness)),
        ("Quick", Request::Quick(QuickVerb::Top)),
        ("Quick", Request::Quick(QuickVerb::Sound)),
        ("Popup", Request::Popup(PopupVerb::Clock)),
        ("Popup", Request::Popup(PopupVerb::Media)),
        ("Timer", Request::Timer(TimerVerb::Start(1500))),
        ("Timer", Request::Timer(TimerVerb::Pause)),
        ("Timer", Request::Timer(TimerVerb::Stop)),
        ("Outputs", Request::Outputs),
        ("OutputsTry", Request::OutputsTry("not a desired state".into())),
        ("OutputsKeep", Request::OutputsKeep),
        ("OutputsRevert", Request::OutputsRevert),
    ];
    out.extend(later_cases());
    out
}

fn later_cases() -> Vec<(&'static str, Request)> {
    vec![
        ("Shield", Request::Shield(ShieldVerb::Status)),
        ("Shield", Request::Shield(ShieldVerb::On)),
        ("ShieldDevices", Request::ShieldDevices),
        ("ShieldAllowId", Request::ShieldAllowId(1)),
        ("Wallpaper", Request::Wallpaper(WallpaperVerb::Next)),
        ("Center", Request::Center(CenterAsk::default())),
        ("Battery", Request::Battery),
        ("BatteryAsk", Request::BatteryAsk(true)),
        ("NightLight", Request::NightLight),
        ("NightLightSet", Request::NightLightSet(NightSet::Off)),
        ("PortalLogin", Request::PortalLogin),
        ("Settings", Request::Settings(SettingsVerb::List)),
        ("Settings", Request::Settings(SettingsVerb::Check { key: "bar.no_such_key".into(), value: "1".into() })),
        ("Capture", Request::Capture(CaptureVerb::Area)),
    ]
}

/// One request's wire exchange: the reply's bytes until the daemon closes, or `<no reply>`.
fn wire(sway: &Sway, request: &Request) -> Vec<u8> {
    let mut stream = UnixStream::connect(socket_path(&sway.runtime)).expect("the launcher socket");
    stream.set_read_timeout(Some(REPLY_WAIT)).unwrap();
    stream.write_all(&encode_request(request)).unwrap();
    let mut reply = Vec::new();
    match stream.read_to_end(&mut reply) {
        Ok(_) => reply,
        Err(_) => b"<no reply>".to_vec(),
    }
}

/// The verbs that open something: each is followed by an unrecorded `close`.
fn opens(request: &Request) -> bool {
    !matches!(request, Request::Close | Request::Toggle)
}

/// One scenario's lines per verb: `> request` then `< reply`, under a `# scenario` header.
fn run(scenario: &str, d: &Daemon, sway: &Sway) -> BTreeMap<&'static str, String> {
    let mut out: BTreeMap<&'static str, String> = BTreeMap::new();
    let pid = d.pid();
    for (verb, request) in cases() {
        let reply = wire(sway, &request);
        let (ask, answer) = (io::normalise(&encode_request(&request), &sway.runtime, pid), io::normalise(&reply, &sway.runtime, pid));
        let text = out.entry(verb).or_default();
        let _ = write!(text, "# {scenario}\n> {ask}\n< {}\n", io::sized_len(&answer));
        std::thread::sleep(GAP);
        if opens(&request) {
            wire(sway, &Request::Close);
            std::thread::sleep(GAP);
        }
    }
    let (name, golden) = dmenu(scenario, sway, pid);
    out.insert(name, golden);
    out
}

/// Dmenu waits for a person: the first request is answered `cancelled` by a `close`, the second,
/// sent while the first is open, `busy`.
fn dmenu(scenario: &str, sway: &Sway, pid: u32) -> (&'static str, String) {
    let request = Request::Dmenu { prompt: Some("pick".into()), lines: vec!["one".into(), "two".into()], flags: DmenuFlags::default() };
    let (runtime, ask) = (sway.runtime.clone(), request.clone());
    let first = std::thread::spawn(move || {
        let mut stream = UnixStream::connect(socket_path(&runtime)).unwrap();
        stream.set_read_timeout(Some(DELAY)).unwrap();
        stream.write_all(&encode_request(&ask)).unwrap();
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).map_or_else(|_| b"<no reply>".to_vec(), |_| reply)
    });
    std::thread::sleep(Duration::from_secs(1));
    let busy = wire(sway, &request);
    wire(sway, &Request::Close);
    let cancelled = first.join().unwrap();
    let ask = io::normalise(&encode_request(&request), &sway.runtime, pid);
    let line = |r: &[u8]| io::normalise(r, &sway.runtime, pid);
    ("Dmenu", format!("# {scenario}\n> {ask}\n< {}\n# {scenario}, while one is open\n> {ask}\n< {}\n", line(&cancelled), line(&busy)))
}

/// The launcher.toml of both scenarios: the kill list reads an empty folder, never the machine's
/// /proc; the control center's terminal and focus are fakes that exit at once.
fn launcher_toml(sway: &Sway) -> String {
    let proc_dir = sway.runtime.join("kill-proc");
    std::fs::create_dir_all(&proc_dir).unwrap();
    let fake = fake_program(sway, "fake-terminal");
    wait_until_executable(&fake);
    format!(
        "proc_dir = {:?}\nterminal = [{:?}, \"-e\"]\nfocus = [{:?}, \"{{window}}\"]\n",
        proc_dir.display().to_string(),
        fake.display().to_string(),
        fake.display().to_string()
    )
}

/// One scenario on a fresh sway and daemon.
fn scenario(name: &str, bar_toml: Option<&str>) -> BTreeMap<&'static str, String> {
    let sway = Sway::start(&format!("golden-{name}"), 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let toml = launcher_toml(&sway);
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml, launcher_toml: Some(&toml), ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    let mut out = run(name, &d, &sway);
    let exits = exit_codes(&sway);
    out.insert("exit-codes", exits);
    out
}

/// Both scenarios, one text per verb.
fn all() -> BTreeMap<&'static str, String> {
    let backlight = drive::fake_backlight("golden-backlight");
    let mut out = scenario("bare", None);
    for (verb, text) in scenario("on", Some(&on_bar(&backlight.0))) {
        out.entry(verb).or_default().push_str(&text);
    }
    out
}

/// The exit code of `alpheus-demon` (harness §3.1) started a second time on the same runtime
/// directory: the first one's lock answers. Only that case: the daemon reads no argument, so
/// `--version` or an unknown flag would start a daemon like any other. The runtime is the
/// harness's own, under the temporary folder, and the child runs in its own process group,
/// killed whole if it is still running past `DELAY`.
fn exit_codes(sway: &Sway) -> String {
    assert!(sway.runtime.starts_with(std::env::temp_dir()), "the harness's runtime is under the temporary folder");
    let mut command = std::process::Command::new(daemon_binary());
    command
        .env_clear()
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("HOME", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
        .env("HYPRLAND_INSTANCE_SIGNATURE", SIGNATURE)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null());
    let mut child = GroupChild::spawn(&mut command);
    format!("# second instance\n< exit {}\n", wait_or_kill(&mut child))
}

/// The exit code within `DELAY`; past it `running` is noted, and dropping the child kills its
/// whole group (ours, `process_group(0)`) and reaps it.
fn wait_or_kill(child: &mut GroupChild) -> String {
    let t = std::time::Instant::now();
    while t.elapsed() < DELAY {
        if let Some(s) = child.try_wait().unwrap() {
            return s.code().map_or_else(|| "signal".into(), |c| c.to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    "running".into()
}

#[test]
#[ignore = "headless sway (nix develop); pc-simu"]
fn every_verb_answers_as_its_golden() {
    let got = all();
    if io::recording() {
        let again = all();
        for (verb, text) in &got {
            let name = format!("socket/{verb}.txt");
            if again.get(verb) == Some(text) {
                io::record_or_compare(&name, text);
            } else {
                eprintln!("not deterministic, not recorded: {verb}\n{}", io::diff(verb, text, &again[verb]).unwrap_or_default());
            }
        }
        return;
    }
    let mut faults = Vec::new();
    for entry in std::fs::read_dir(io::golden_dir().join("socket")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        let verb = name.trim_end_matches(".txt");
        let text = got.get(verb).map_or("<verb not sent>\n", String::as_str);
        faults.extend(io::record_or_compare(&format!("socket/{name}"), text));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_normalisation_and_the_diff_bite() {
    let runtime = std::path::Path::new("/tmp/x-42");
    assert_eq!(io::normalise(b"settings 9\nat /tmp/x-42/a\n", runtime, 42), "settings 9\\nat <tmp>/a\\n");
    assert_eq!(io::normalise(b"pid 42, not 420", std::path::Path::new("/nowhere"), 42), "pid <pid>, not 420");
    assert_eq!(io::sized_len("settings 21\\nat <tmp>/a"), "settings <len>\\nat <tmp>/a");
    assert_eq!(io::sized_len("settings 3\\nabc"), "settings 3\\nabc");
    assert!(io::diff("x", "a\nb\n", "a\nb\n").is_none());
    assert!(io::diff("x", "a\nb\n", "a\nc\n").unwrap().contains("line 2"));
}
