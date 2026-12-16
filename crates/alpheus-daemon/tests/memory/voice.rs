//! The voice's cost, as comparisons against the same bar of the same run (the `[auto]` precedent): a
//! bar without `[voice]`, with a `[voice]` that names no engine, with `tts` set and idle, then the
//! daemon's memory across readings and dictations with stub programs (a fed engine, a player, a
//! recorder, a recogniser, a typer) written into the test's own folder: never a real engine, player
//! or recorder. The engine's own memory and first-audio time are not the daemon's: they are in
//! docs/features/voice.md (Cost), measured on their own machine.

use super::*;
use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb, Reply, Request};
use alpheus_common::wire::voice::{VoiceBody, VoiceFrom, decode};

const TEXT: &str = "Beta text for the selection. A second sentence follows it here. And a third one ends it.";

/// The stubs' pid files and output folder.
fn out_dir(sway: &Sway) -> PathBuf {
    let dir = sway.runtime.join("voice-out");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A fed engine (a sentence per line in, `<dir>/<k>.wav` per line out), a player that lives a second,
/// and the dictation's recorder, recogniser and typer. Each long-lived stub writes its pid once (the recorder's trap first: its pid file is the signal to stop it).
fn stubs(sway: &Sway) {
    let o = out_dir(sway);
    let o = o.display();
    let engine = format!(
        "echo $$ > \"{o}/engine-$$\"\nd=$2\nk=0\nwhile IFS= read -r line; do\n printf RIFF > \"$d/$k.wav\"\n printf '%s\\n' \"$d/$k.wav\"\n k=$((k+1))\ndone"
    );
    tools_mem_script(sway, "fed-engine", &engine);
    tools_mem_script(sway, "stub-play", &format!("echo $$ > {o}/player-$$\nexec sleep 1"));
    let rec = format!("trap 'printf RIFF > \"$1\"; exit 0' INT\necho $$ > {o}/recorder-$$\nwhile :; do sleep 0.1; done");
    tools_mem_script(sway, "stub-rec", &rec);
    tools_mem_script(sway, "stub-stt", "printf 'bonjour\\nle monde'");
    tools_mem_script(sway, "stub-type", &format!("cat > {o}/typed"));
    tools_mem_script(sway, "stub-copy", &format!("cat > {o}/copied"));
}

/// `tts` alone: the data-control device, no engine until a reading.
const TTS_ONLY: &str = "[voice]\ntts = [\"fed-engine\", \"--dir\", \"{dir}\"]\n";
/// Both halves, on the stubs.
const BOTH: &str = "[voice]\ntts = [\"fed-engine\", \"--dir\", \"{dir}\"]\nplayer = [\"stub-play\", \"{file}\"]\n\
                    stt = [\"stub-stt\", \"{file}\"]\nrecord = [\"stub-rec\", \"{out}\"]\ntype = [\"stub-type\", \"-\"]\n";
/// A `[voice]` table that names no engine: both halves off.
const NO_ENGINE: &str = "[voice]\nspeed = 1.5\nmax_seconds = 30\n";

/// The page's saved settings, where the daemon reads them at start: `$XDG_STATE_HOME/alpheus/voice`
/// (the harness points it into the test's folder), private as the daemon writes it.
fn saved_state(sway: &Sway, text: &str) {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let dir = sway.runtime.join("state/alpheus");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).unwrap();
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join("voice")).unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

/// The bar of `AT_REST` plus `voice`, on a private bus with the stubs written (and the saved state,
/// when given), the daemon up.
fn voice_bar(name: &str, voice: &str, state: Option<&str>, bus: &PrivateBus) -> (Sway, Daemon) {
    let sway = Sway::start(name, 3);
    stubs(&sway);
    if let Some(text) = state {
        saved_state(&sway, text);
    }
    let bar = format!("{AT_REST}{voice}");
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(&bar),
            launcher_toml: Some("copy = [\"stub-copy\"]\n"),
            system_bus: Some(&bus.address),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-3", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, d)
}

/// What a bar costs at rest: threads once stable, loop and whole-daemon wake-ups over 5 s away from
/// the minute's turn, and the anonymous and total PSS (KB).
#[derive(Debug)]
struct Rest {
    threads: usize,
    main: u64,
    all: u64,
    anon: u64,
    pss: u64,
    engines: usize,
}

fn voice_rest(name: &str, voice: &str) -> Rest {
    voice_rest_with_state(name, voice, None)
}

fn voice_rest_with_state(name: &str, voice: &str, state: Option<&str>) -> Rest {
    let bus = PrivateBus::start(name);
    let _workstation = Workstation::serve(&bus);
    let (sway, d) = voice_bar(name, voice, state, &bus);
    if state.is_some() {
        // The measure is only worth something if the daemon read the file it was given.
        let Reply::Voice(body) = launcher(&sway, &Request::VoiceSettings) else { panic!("a voice body") };
        let Ok(VoiceBody::On(s)) = decode(&body) else { panic!("an on body: {body:?}") };
        assert!(s.speed_saved && s.speed == 150, "the saved speed was not read: {s:?}");
        assert_eq!(s.voice.map(|p| (p.index, p.from)), Some((1, VoiceFrom::Saved)), "the saved voice was not read");
    }
    let threads = wait_for_stable_threads(&d, Duration::from_secs(5));
    std::thread::sleep(Duration::from_secs(2));
    let rest = Duration::from_secs(5);
    away_from_the_minute(rest);
    let (all, main) = (d.wakeups(), d.main_thread_wakeups());
    std::thread::sleep(rest);
    let (all, main) = (d.wakeups().saturating_sub(all), d.main_thread_wakeups().saturating_sub(main));
    assert_eq!(d.threads(), threads, "a thread appeared at rest ({name})");
    let found = Rest { threads, main, all, anon: d.pss_anon_kb(), pss: d.pss_kb(), engines: pids(&out_dir(&sway), "engine-").len() };
    eprintln!("{name}: {found:?}");
    found
}

/// Anonymous memory of two daemons of the same build moves a few KB on its own (`Pss_Anon` 1,128 to
/// 1,148 KB across the `[auto]` runs); a table of nothing must stay inside it.
const ANON_NOISE_KB: u64 = 48;

/// A bar with no `[voice]`, and the same bar with a `[voice]` that names no engine, cost the same:
/// threads, wake-ups and anonymous memory. The comparison is against the bar of this very run.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn voice_off_costs_nothing() {
    require_release(cfg!(debug_assertions));
    let base = voice_rest("voice-base", "");
    let off = voice_rest("voice-off", NO_ENGINE);
    assert_eq!(off.threads, base.threads, "a thread the [voice] table started");
    assert!(off.main <= base.main, "[voice] woke the loop: {} against {} wake-ups in 5 s", off.main, base.main);
    assert!(off.all <= base.all + 1, "[voice] woke the daemon: {} against {} in 5 s", off.all, base.all);
    assert!(off.anon <= base.anon + ANON_NOISE_KB, "[voice] without an engine holds {} KB over the bar", off.anon - base.anon);
}

/// `tts` set and idle: the data-control device and the table, no thread, no timer, no wake-up and no
/// engine process until a reading; the delta over the same bar is bounded.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn voice_idle_with_tts_set() {
    require_release(cfg!(debug_assertions));
    let base = voice_rest("voice-idle-base", "");
    let idle = voice_rest("voice-idle-tts", TTS_ONLY);
    assert_eq!(idle.threads, base.threads, "a thread at rest with tts set");
    assert!(idle.main <= base.main, "tts set woke the loop: {} against {} in 5 s", idle.main, base.main);
    assert!(idle.all <= base.all + 1, "tts set woke the daemon: {} against {} in 5 s", idle.all, base.all);
    assert_eq!(idle.engines, 0, "an engine process at rest");
    let (anon, pss) = (idle.anon.saturating_sub(base.anon), idle.pss.saturating_sub(base.pss));
    eprintln!("tts set and idle over the same bar: +{anon} KB anonymous, +{pss} KB PSS");
    assert!(anon <= ANON_IDLE_KB, "tts set and idle holds {anon} KB of anonymous memory over the bar");
}

/// `tts` with the `{voice}` placeholder and a list of two voices, as the Voice page needs them.
const WITH_VOICES: &str = "[voice]\ntts = [\"fed-engine\", \"--dir\", \"{dir}\", \"--voice\", \"{voice}\"]\n\
                           voices = [{ name = \"Alpha\", value = \"voices/alpha.wav\" }, { name = \"Beta\", value = \"voices/beta.wav\" }]\n";
/// What the page saved: a speed and the second voice.
const SAVED: &str = "speed=150\nvoice=Beta\n";

/// A list of voices and a saved state, read once at start, cost nothing more at rest than `tts` alone:
/// no thread, no wake-up, no engine, and a few bytes of anonymous memory (the names and two numbers).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn voice_idle_with_voices_and_a_saved_state() {
    require_release(cfg!(debug_assertions));
    let base = voice_rest("voice-listed-base", TTS_ONLY);
    let listed = voice_rest_with_state("voice-listed", WITH_VOICES, Some(SAVED));
    assert_eq!(listed.threads, base.threads, "a thread the voices or the state started");
    assert!(listed.main <= base.main, "the voices woke the loop: {} against {} in 5 s", listed.main, base.main);
    assert!(listed.all <= base.all + 1, "the voices woke the daemon: {} against {} in 5 s", listed.all, base.all);
    assert_eq!(listed.engines, 0, "an engine process at rest");
    let (anon, pss) = (listed.anon.saturating_sub(base.anon), listed.pss.saturating_sub(base.pss));
    eprintln!("voices and a saved state over tts alone: +{anon} KB anonymous, +{pss} KB PSS");
    assert!(anon <= ANON_NOISE_KB, "the voices and the state hold {anon} KB of anonymous memory over tts alone");
}

/// First bound of what `tts` set holds at rest over the same bar, anonymous (the data-control device
/// and its few buffers).
const ANON_IDLE_KB: u64 = 128;

fn pids(out: &Path, prefix: &str) -> Vec<u32> {
    std::fs::read_dir(out).unwrap().filter_map(|e| e.ok()?.file_name().to_str()?.strip_prefix(prefix)?.parse().ok()).collect()
}

fn nothing_left(out: &Path) -> bool {
    ["engine-", "player-", "recorder-"].iter().all(|p| pids(out, p).into_iter().all(|pid| !Path::new(&format!("/proc/{pid}")).exists()))
}

/// One reading of the selection to its end (its pill gone): the highest anonymous memory seen while it ran.
fn reading(sway: &Sway, d: &Daemon) -> (u64, u64) {
    let before = d.count("voice: pill gone");
    assert_eq!(launcher(sway, &Request::Read(ReadVerb::Selection)), Reply::Done);
    let t = Instant::now();
    let mut peak = (0, 0);
    while d.count("voice: pill gone") == before {
        assert!(t.elapsed() < Duration::from_secs(20), "the reading did not end: {:?}", d.log());
        peak = (peak.0.max(d.pss_anon_kb()), peak.1.max(d.pss_kb()));
        std::thread::sleep(Duration::from_millis(20));
    }
    peak
}

/// One dictation, recorded, recognised and typed: the highest anonymous memory seen.
fn dictation(sway: &Sway, d: &Daemon, out: &Path) -> (u64, u64) {
    let _ = std::fs::remove_file(out.join("typed"));
    let recorded = pids(out, "recorder-").len();
    assert_eq!(launcher(sway, &Request::Dictate(DictateVerb::Toggle)), Reply::Done);
    let t = Instant::now();
    while pids(out, "recorder-").len() <= recorded {
        assert!(t.elapsed() < DELAY, "no recorder: {:?}", d.log());
        std::thread::sleep(Duration::from_millis(20));
    }
    // A person's pause between the two presses: a stop within milliseconds of the start is the
    // stub's race, not the daemon's cost.
    std::thread::sleep(Duration::from_millis(500));
    let peak = (d.pss_anon_kb(), d.pss_kb());
    assert_eq!(launcher(sway, &Request::Dictate(DictateVerb::Toggle)), Reply::Done);
    while !out.join("typed").exists() {
        assert!(
            t.elapsed() < Duration::from_secs(20),
            "nothing typed: {:?} {:?} {:?}",
            d.log().iter().filter(|l| l.contains("voice")).collect::<Vec<_>>(),
            std::fs::read_dir(out).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>(),
            std::fs::read_dir(sway.runtime.join("alpheus")).map(|r| r.map(|e| e.unwrap().file_name()).collect::<Vec<_>>())
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    (peak.0.max(d.pss_anon_kb()), peak.1.max(d.pss_kb()))
}

/// Anonymous memory over a bar that has read and dictated once (the first warms code and font pages
/// and the pill's pool): a leak of 30 KB per cycle fails the 6 cycles.
const ANON_LEAK_KB: u64 = 96;

/// The daemon's delta during a reading and a dictation, and back to the idle figure after (anonymous
/// memory, for the leak bound); after a reading and after a dictation nothing of the stubs is left.
#[test]
#[ignore = "headless sway and a served selection (nix develop)"]
fn voice_reading_and_dictation_delta() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("voice-delta");
    let _workstation = Workstation::serve(&bus);
    let (sway, d) = voice_bar("voice-delta", BOTH, None, &bus);
    let out = out_dir(&sway);
    let _selection = common::wl_copy(&sway, TEXT, None, false);
    std::thread::sleep(Duration::from_secs(1));
    // One warm-up cycle of each, then the idle figure.
    reading(&sway, &d);
    assert!(wait_until_gone(&out), "a stub outlives the warm-up reading");
    dictation(&sway, &d, &out);
    std::thread::sleep(Duration::from_secs(4));
    let (idle, idle_pss) = (d.pss_anon_kb(), d.pss_kb());
    let (mut read_peak, mut dict_peak) = ((0, 0), (0, 0));
    for _ in 0..5 {
        let r = reading(&sway, &d);
        read_peak = (read_peak.0.max(r.0), read_peak.1.max(r.1));
        assert!(wait_until_gone(&out), "a stub outlives the reading");
        let t = dictation(&sway, &d, &out);
        dict_peak = (dict_peak.0.max(t.0), dict_peak.1.max(t.1));
        std::thread::sleep(Duration::from_secs(4));
        assert!(wait_until_gone(&out), "a stub outlives the dictation");
    }
    let after = d.pss_anon_kb();
    eprintln!(
        "voice delta (KB, Pss_Anon / PSS): idle {idle} / {idle_pss}, reading peak {:+} / {:+}, dictation peak {:+} / {:+}, after 5 cycles {after} ({:+})",
        read_peak.0 as i64 - idle as i64,
        read_peak.1 as i64 - idle_pss as i64,
        dict_peak.0 as i64 - idle as i64,
        dict_peak.1 as i64 - idle_pss as i64,
        after as i64 - idle as i64
    );
    assert!(after <= idle + ANON_LEAK_KB, "5 readings and dictations left {} KB behind", after as i64 - idle as i64);
    assert!(!sway.runtime.join("alpheus/voice-reading").exists(), "the reading's folder is removed");
}

fn wait_until_gone(out: &Path) -> bool {
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if nothing_left(out) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}
