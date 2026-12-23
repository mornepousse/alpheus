//! The socket goldens (harness §3.1): every `Request` verb sent, as `alpheus-launch` encodes it,
//! to a daemon in the isolated harness, and the reply's wire bytes compared with
//! `crates/alpheus-arch/golden/socket/<Verb>.txt`. Two scenarios: `bare` (no bar.toml: the
//! default modules) and `on` (a shorter list, the displays, shield and voice left off: their
//! refusals). Each opening
//! verb is followed by `close`, and the closed launcher's `close` is a case of its own.
//! `ALPHEUS_GOLDEN=record ALPHEUS_ORCHESTRATOR=1` writes the files instead; a recording runs each
//! scenario twice and writes no file for a verb whose replies differ between the two runs.
//! `cargo test -p alpheus-daemon --test socket_goldens -- --ignored --test-threads=1`.

mod common;
#[path = "goldens/io.rs"]
mod io;

use alpheus_common::launcher_ipc::{
    CaptureVerb, CenterAsk, DictateVerb, DmenuFlags, DndEnd, DndVerb, NightSet, OsdVerb, PopupVerb, QuickVerb, ReadVerb, Request,
    SettingsVerb, ShieldVerb, TimerVerb, VoiceSet, WallpaperVerb, encode_request, socket_path,
};
use common::*;
use std::collections::BTreeMap;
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
        ("Read", Request::Read(ReadVerb::Stop)),
        ("Dictate", Request::Dictate(DictateVerb::Cancel)),
        ("Center", Request::Center(CenterAsk::default())),
        ("Battery", Request::Battery),
        ("BatteryAsk", Request::BatteryAsk(true)),
        ("NightLight", Request::NightLight),
        ("NightLightSet", Request::NightLightSet(NightSet::Off)),
        ("VoiceSettings", Request::VoiceSettings),
        ("VoiceSet", Request::VoiceSet(VoiceSet::Speed(1))),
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
        text.push_str(&format!("# {scenario}\n> {ask}\n< {}\n", io::sized_len(&answer)));
        std::thread::sleep(GAP);
        if opens(&request) {
            wire(sway, &Request::Close);
            std::thread::sleep(GAP);
        }
    }
    out.extend(dmenu(scenario, sway, pid));
    out
}

/// Dmenu waits for a person: the first request is answered `cancelled` by a `close`, the second,
/// sent while the first is open, `busy`.
fn dmenu(scenario: &str, sway: &Sway, pid: u32) -> Option<(&'static str, String)> {
    let request = Request::Dmenu { prompt: Some("pick".into()), lines: vec!["one".into(), "two".into()], flags: DmenuFlags::default() };
    let (runtime, ask) = (sway.runtime.clone(), request.clone());
    let first = std::thread::spawn(move || {
        let mut stream = UnixStream::connect(socket_path(&runtime)).unwrap();
        stream.set_read_timeout(Some(DELAY)).unwrap();
        stream.write_all(&encode_request(&ask)).unwrap();
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).map(|_| reply).unwrap_or_else(|_| b"<no reply>".to_vec())
    });
    std::thread::sleep(Duration::from_secs(1));
    let busy = wire(sway, &request);
    wire(sway, &Request::Close);
    let cancelled = first.join().unwrap();
    let ask = io::normalise(&encode_request(&request), &sway.runtime, pid);
    let line = |r: &[u8]| io::normalise(r, &sway.runtime, pid);
    Some(("Dmenu", format!("# {scenario}\n> {ask}\n< {}\n# {scenario}, while one is open\n> {ask}\n< {}\n", line(&cancelled), line(&busy))))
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

/// The exit codes of `alpheus-demon` (harness §3.1): a second instance on the same runtime
/// directory, then `--version` and an unknown argument on a runtime directory of their own (the
/// first one's lock held would answer for them), each in the harness's cleared environment.
fn exit_codes(sway: &Sway) -> String {
    let mut out = String::new();
    let own = sway.runtime.join("exit-runtime");
    std::fs::create_dir_all(&own).unwrap();
    for (label, runtime, args) in [
        ("second instance", &sway.runtime, &[][..]),
        ("--version", &own, &["--version"][..]),
        ("bad argument", &own, &["--no-such-flag"][..]),
    ] {
        let mut child = std::process::Command::new(daemon_binary())
            .env_clear()
            .env("XDG_RUNTIME_DIR", runtime)
            .env("HOME", &sway.runtime)
            .env("WAYLAND_DISPLAY", &sway.wayland)
            .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
            .env("HYPRLAND_INSTANCE_SIGNATURE", SIGNATURE)
            .args(args)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let code = wait_or_kill(&mut child);
        out.push_str(&format!("# {label}\n< exit {code}\n"));
    }
    out
}

/// The exit code within `DELAY`; past it the child, ours, is killed by its pid and `running` noted.
fn wait_or_kill(child: &mut std::process::Child) -> String {
    let t = std::time::Instant::now();
    while t.elapsed() < DELAY {
        if let Some(s) = child.try_wait().unwrap() {
            return s.code().map_or("signal".into(), |c| c.to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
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
        let text = got.get(verb).map(String::as_str).unwrap_or("<verb not sent>\n");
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
