//! Read aloud and dictation on the disposable sway, with stub programs written into the test's
//! temporary folder: never a real TTS, player, recorder, recogniser, `wtype` or `wl-copy` against a
//! session. The fed engine follows the line protocol (a sentence in, a WAV path out); every stub
//! writes its pid into `<runtime>/voice-out/` once, so a test can tell that nothing of it is left.
//! The selection is served by the harness `wl_copy` on THIS sway only.

use super::*;
use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb, VoiceSet};

const TEXT: &str = "Beta text for the selection. A second sentence follows it here. And a third one ends it.";

/// The stubs' output folder.
fn out_dir(sway: &Sway) -> PathBuf {
    let dir = sway.runtime.join("voice-out");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A fed engine that reads a sentence a line at a time and answers `<dir>/<k>.wav`; `after` runs per
/// line after the answer (`:` for nothing).
fn fed_engine(sway: &Sway, after: &str, answer: &str) {
    let o = out_dir(sway);
    let body = format!(
        "O={o}\necho $$ > \"$O/engine-$$\"\nprintf '%s\\n' \"$*\" > \"$O/argv-engine\"\nd=$2\nk=0\n\
         while IFS= read -r line; do\n printf '%s' \"$line\" > \"$O/said-$k\"\n printf 'RIFF' > \"$d/$k.wav\"\n {answer}\n {after}\n k=$((k+1))\ndone",
        o = o.display()
    );
    tools_script(sway, "fed-engine", &body);
}

/// The ordinary answer: the WAV just written.
const ANSWER: &str = "printf '%s\\n' \"$d/$k.wav\"";

/// A player that lives `secs` seconds (the pid file is its own: `exec`).
fn player(sway: &Sway, secs: &str) {
    tools_script(sway, "stub-play", &format!("echo $$ > {}/player-$$\nexec sleep {secs}", out_dir(sway).display()));
}

/// Recorder, recogniser and typer.
fn dictation_stubs(sway: &Sway, typer_exit: i32) {
    let o = out_dir(sway);
    tools_script(
        sway,
        "stub-rec",
        &format!("echo $$ > {o}/recorder-$$\ntrap 'printf RIFF > \"$1\"; exit 0' INT\nwhile :; do sleep 0.1; done", o = o.display()),
    );
    tools_script(sway, "stub-stt", "printf 'bonjour\\nle monde'");
    tools_script(sway, "stub-type", &format!("cat > {o}/typed\nexit {typer_exit}", o = o.display()));
    tools_script(sway, "stub-copy", &format!("cat > {o}/copied", o = o.display()));
}

const VOICE: &str = "[voice]\ntts = [\"fed-engine\", \"--dir\", \"{dir}\"]\nplayer = [\"stub-play\", \"{file}\"]\n\
                     stt = [\"stub-stt\", \"{file}\"]\nrecord = [\"stub-rec\", \"{out}\"]\ntype = [\"stub-type\", \"-\"]\n";

/// The daemon with `[voice]` and the stubs `prepare` writes.
fn voice_daemon(name: &str, bar_toml: &str, prepare: impl FnOnce(&Sway)) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    prepare(&sway);
    let d = voice_session(&sway, bar_toml);
    (sway, d)
}

/// A daemon on `sway` with `[voice]` as `bar_toml` says (a restart starts another one).
fn voice_session(sway: &Sway, bar_toml: &str) -> Daemon {
    let d = start_daemon_with(
        sway,
        &DaemonOptions {
            backend: Backend::Sway,
            bar_toml: Some(bar_toml),
            launcher_toml: Some("copy = [\"stub-copy\"]\n"),
            ..DaemonOptions::default()
        },
    );
    ready(&d);
    d
}

fn pids(sway: &Sway, prefix: &str) -> Vec<u32> {
    let mut found: Vec<u32> = std::fs::read_dir(out_dir(sway))
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_prefix(prefix)?.parse().ok())
        .collect();
    found.sort_unstable();
    found
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

fn nothing_left(sway: &Sway) -> bool {
    ["engine-", "player-", "recorder-"].iter().all(|p| pids(sway, p).into_iter().all(|pid| !alive(pid)))
}

fn folder(sway: &Sway) -> PathBuf {
    sway.runtime.join("alpheus/voice-reading")
}

/// The daemon's open descriptors (its own pid, held by the harness).
fn fds(d: &Daemon) -> usize {
    std::fs::read_dir(format!("/proc/{}/fd", d.pid())).unwrap().count()
}

fn said(sway: &Sway, k: usize) -> Option<String> {
    std::fs::read_to_string(out_dir(sway).join(format!("said-{k}"))).ok()
}

fn read(sway: &Sway, verb: ReadVerb) -> Reply {
    launcher(sway, &Request::Read(verb))
}

/// The selection served and seen by the daemon.
fn select(sway: &Sway, text: &str) -> common::WlCopyChild {
    clip_copy(sway, text, false)
}

/// Whole sentences feed one engine, line by line, and everything it held goes with the reading.
#[test]
#[ignore = "headless sway (nix develop)"]
fn read_selection_feeds_one_engine_line_by_line() {
    // Only the clock: no D-Bus source, so no reconnect backoff on the loop (its rounds land together
    // at 1, 3, 7, 15, 31 s, and two 5 s windows compared would hold one more of them by chance).
    let (sway, d) = voice_daemon("voice-fed", &format!("modules = [\"clock\"]\n{VOICE}"), |s| {
        fed_engine(s, ":", ANSWER);
        player(s, "0.3");
    });
    let _sel = select(&sway, TEXT);
    let idle = wakeups_over_5_s(&d);
    assert_eq!(idle, 0, "the loop at rest before the reading: {:?}", d.log());
    let rest = fds(&d);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| said(&sway, 2).is_some()), "{:?}", d.log());
    assert!(fds(&d) > rest, "the reading's sources are on the loop while it runs");
    assert!(wait_until(|| d.count("voice: pill gone") == 1), "{:?}", d.log());
    assert_eq!(
        (said(&sway, 0).as_deref(), said(&sway, 1).as_deref()),
        (Some("Beta text for the selection."), Some("A second sentence follows it here."))
    );
    assert_eq!(pids(&sway, "engine-").len(), 1, "one engine for the whole reading");
    let argv = std::fs::read_to_string(out_dir(&sway).join("argv-engine")).unwrap();
    assert!(!argv.contains("Beta"), "no sentence in an argv: {argv}");
    assert!(d.count("voice: pill shown") >= 1 && d.count("voice: reading failed") == 0, "{:?}", d.log());
    assert!(wait_until(|| nothing_left(&sway)), "no child left");
    assert!(!folder(&sway).exists(), "the reading's folder is removed");
    assert!(wait_until(|| fds(&d) == rest), "the sources are back to zero: {} vs {rest}", fds(&d));
    let after = wakeups_over_5_s(&d);
    assert_eq!(after, 0, "the loop woke {after} times after the reading: {:?}", d.log());
}

/// The last answer and the engine's exit in one wake-up are no failure.
#[test]
#[ignore = "headless sway (nix develop)"]
fn the_last_answer_and_the_exit_together_are_no_failure() {
    let (sway, d) = voice_daemon("voice-last", VOICE, |s| {
        fed_engine(s, "[ $k -eq 2 ] && exit 0", ANSWER);
        player(s, "0.2");
    });
    let _sel = select(&sway, TEXT);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| d.count("voice: pill gone") == 1), "{:?}", d.log());
    assert_eq!(d.count("voice: reading failed"), 0, "{:?}", d.log());
    assert!(wait_until(|| nothing_left(&sway)) && !folder(&sway).exists());
}

/// Stop, the read key again and the read key over a newer selection end the old engine and player.
#[test]
#[ignore = "headless sway (nix develop)"]
fn stop_and_the_read_key_end_both_children_and_remove_the_folder() {
    let (sway, d) = voice_daemon("voice-stop", VOICE, |s| {
        fed_engine(s, ":", ANSWER);
        player(s, "30");
    });
    let _sel = select(&sway, TEXT);
    let rest = fds(&d);
    let start = |n: usize| {
        assert!(wait_until(|| pids(&sway, "player-").len() == n), "{:?}", d.log());
    };
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    start(1);
    assert_eq!(read(&sway, ReadVerb::Stop), Reply::Done);
    assert!(wait_until(|| nothing_left(&sway) && !folder(&sway).exists()), "stop: {:?}", d.log());
    assert!(wait_until(|| fds(&d) == rest), "a stop leaves no watch on the loop: {} vs {rest}", fds(&d));
    // The key again, on the same selection: starts, then stops.
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    start(2);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| nothing_left(&sway) && !folder(&sway).exists()), "the key again: {:?}", d.log());
    // A newer selection replaces: the old engine is reaped, a new one runs.
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    start(3);
    let first = pids(&sway, "engine-");
    let _newer = select(&sway, "A newer selection arrives. It has two sentences.");
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| pids(&sway, "engine-").len() == first.len() + 1), "{:?}", d.log());
    assert!(first.iter().all(|p| !alive(*p)), "the old engine is gone");
    assert_eq!(read(&sway, ReadVerb::Stop), Reply::Done);
    assert!(wait_until(|| nothing_left(&sway) && !folder(&sway).exists()));
    assert_eq!(d.count("voice: reading failed"), 0, "{:?}", d.log());
}

/// A paused player is woken, then ended.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_paused_player_is_resumed_then_reaped() {
    let (sway, d) = voice_daemon("voice-pause", VOICE, |s| {
        fed_engine(s, ":", ANSWER);
        player(s, "30");
    });
    let _sel = select(&sway, TEXT);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| pids(&sway, "player-").len() == 1), "{:?}", d.log());
    assert_eq!(read(&sway, ReadVerb::Pause), Reply::Done);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(read(&sway, ReadVerb::Stop), Reply::Done);
    assert!(wait_until(|| nothing_left(&sway) && !folder(&sway).exists()), "{:?}", d.log());
}

/// After a hostile engine's reading: one failure, nothing played, nothing left.
fn failed_once(sway: &Sway, d: &Daemon) {
    let _sel = select(sway, TEXT);
    assert_eq!(read(sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| d.count("voice: reading failed") == 1), "{:?}", d.log());
    assert!(wait_until(|| nothing_left(sway) && !folder(sway).exists()), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("voice: reading failed"), 1, "failed once");
    assert!(pids(sway, "player-").is_empty(), "nothing was played");
}

/// An engine that dies before it answers.
#[test]
#[ignore = "headless sway (nix develop)"]
fn an_engine_that_dies_fails_the_reading_once() {
    let (sway, d) = voice_daemon("voice-bad-dies", VOICE, |s| {
        fed_engine(s, ":", "exit 3");
        player(s, "30");
    });
    failed_once(&sway, &d);
}

/// An answer outside the engine's folder.
#[test]
#[ignore = "headless sway (nix develop)"]
fn an_answer_outside_the_folder_fails_the_reading_once() {
    let (sway, d) = voice_daemon("voice-bad-outside", VOICE, |s| {
        fed_engine(s, ":", "printf '/tmp/not-in-the-folder.wav\\n'");
        player(s, "30");
    });
    failed_once(&sway, &d);
}

/// An answer that is a link.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_symlink_answer_fails_the_reading_once() {
    let (sway, d) = voice_daemon("voice-bad-symlink", VOICE, |s| {
        fed_engine(s, ":", "rm -f \"$d/$k.wav\"; ln -s /etc/hostname \"$d/$k.wav\"; printf '%s\\n' \"$d/$k.wav\"");
        player(s, "30");
    });
    failed_once(&sway, &d);
}

/// A line over 4 KiB.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_line_over_4_kib_fails_the_reading_once() {
    let (sway, d) = voice_daemon("voice-bad-long", VOICE, |s| {
        fed_engine(s, ":", &format!("printf '%s\\n' {}", "x".repeat(5000)));
        player(s, "30");
    });
    failed_once(&sway, &d);
}

/// A line that is not UTF-8.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_non_utf8_line_fails_the_reading_once() {
    let (sway, d) = voice_daemon("voice-bad-non-utf8", VOICE, |s| {
        fed_engine(s, ":", "printf '\\377\\376\\n'");
        player(s, "30");
    });
    failed_once(&sway, &d);
}

/// The daemon's exit during a reading reaps the children and removes the folder.
#[test]
#[ignore = "headless sway (nix develop)"]
fn the_daemon_s_exit_during_a_reading_leaves_nothing() {
    let (sway, mut d) = voice_daemon("voice-exit", VOICE, |s| {
        fed_engine(s, ":", ANSWER);
        player(s, "30");
    });
    let _sel = select(&sway, TEXT);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| pids(&sway, "player-").len() == 1), "{:?}", d.log());
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_millis(3000)), Some(0), "{:?}", d.log());
    assert!(wait_until(|| nothing_left(&sway) && !folder(&sway).exists()));
}

/// An engine that runs once per sentence (`{out}`), the sentence on its standard input.
#[test]
#[ignore = "headless sway (nix develop)"]
fn read_with_a_per_sentence_engine() {
    let toml = VOICE.replace("[\"fed-engine\", \"--dir\", \"{dir}\"]", "[\"stub-say\", \"{out}\"]");
    let (sway, d) = voice_daemon("voice-per-sentence", &toml, |s| {
        let o = out_dir(s);
        tools_script(
            s,
            "stub-say",
            &format!("n=$(ls {o}/said-* 2>/dev/null | wc -l)\ncat > {o}/said-$n\nprintf RIFF > \"$1\"", o = o.display()),
        );
        player(s, "0.2");
    });
    let _sel = select(&sway, TEXT);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| d.count("voice: pill gone") == 1), "{:?}", d.log());
    assert_eq!(said(&sway, 0).as_deref(), Some("Beta text for the selection."));
    assert_eq!(d.count("voice: reading failed"), 0, "{:?}", d.log());
    let leftovers: Vec<_> = std::fs::read_dir(sway.runtime.join("alpheus"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("voice-"))
        .collect();
    assert!(leftovers.is_empty(), "no voice-* file left: {leftovers:?}");
}

/// The transcript typed, or copied when typing fails: `file` holds it, the private files are gone.
fn dictated(sway: &Sway, d: &Daemon, file: &str) {
    assert_eq!(launcher(sway, &Request::Dictate(DictateVerb::Toggle)), Reply::Done);
    assert!(wait_until(|| pids(sway, "recorder-").len() == 1), "{:?}", d.log());
    assert_eq!(launcher(sway, &Request::Dictate(DictateVerb::Toggle)), Reply::Done);
    let path = out_dir(sway).join(file);
    assert!(wait_until(|| std::fs::read_to_string(&path).is_ok_and(|t| t.trim() == "bonjour le monde")), "{:?}", d.log());
    assert!(wait_until(|| nothing_left(sway)));
    assert!(wait_until(|| !sway.runtime.join("alpheus/dictation.wav").exists() && !sway.runtime.join("alpheus/dictation.txt").exists()));
}

/// Dictation: the transcript is typed through standard input.
#[test]
#[ignore = "headless sway (nix develop)"]
fn dictate_types_the_transcript_through_stdin() {
    let (sway, d) = voice_daemon("voice-dictate-types", VOICE, |s| dictation_stubs(s, 0));
    dictated(&sway, &d, "typed");
}

/// Dictation: the transcript is copied when typing fails.
#[test]
#[ignore = "headless sway (nix develop)"]
fn dictate_copies_when_typing_fails() {
    let (sway, d) = voice_daemon("voice-dictate-copies", VOICE, |s| dictation_stubs(s, 1));
    dictated(&sway, &d, "copied");
}

/// A click on the pill's stop button ends the reading as `--read stop` does.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_click_on_the_pill_s_stop_button_ends_the_reading() {
    let (sway, d) = voice_daemon("voice-click-stop", VOICE, |s| {
        fed_engine(s, ":", ANSWER);
        player(s, "30");
    });
    let _sel = select(&sway, TEXT);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| pids(&sway, "player-").len() == 1 && d.count("voice: pill shown") == 1), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    // The pill is centred, about 96 px above the bottom edge (the OSD's margin and height and 8)
    // and 40 px tall; Stop is its last button, at its right end. Scan the row from the right:
    // the first press on a button is Stop's (a press on a blank cell does nothing).
    let (cx, y) = (OUTPUT_SIZE.0 / 2, OUTPUT_SIZE.1 - 116);
    let mut x = cx + 130;
    while d.count("voice: pill gone") == 0 && x > cx {
        sway.click(x, y, "button1");
        x -= 10;
        thread::sleep(Duration::from_millis(100));
    }
    assert!(wait_until(|| d.count("voice: pill gone") == 1), "{:?}", d.log());
    assert!(wait_until(|| nothing_left(&sway) && !folder(&sway).exists()), "{:?}", d.log());
    assert_eq!(d.count("voice: reading failed"), 0);
}

/// The dictation key ends a reading before the recorder starts; a text that arrives while recording
/// starts no reading.
#[test]
#[ignore = "headless sway (nix develop)"]
fn dictation_and_reading_never_overlap() {
    let (sway, d) = voice_daemon("voice-overlap", VOICE, |s| {
        fed_engine(s, ":", ANSWER);
        player(s, "30");
        dictation_stubs(s, 0);
    });
    let _sel = select(&sway, TEXT);
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Done);
    assert!(wait_until(|| pids(&sway, "player-").len() == 1), "{:?}", d.log());
    let engine = pids(&sway, "engine-");
    assert_eq!(launcher(&sway, &Request::Dictate(DictateVerb::Toggle)), Reply::Done);
    assert!(wait_until(|| pids(&sway, "recorder-").len() == 1), "{:?}", d.log());
    assert!(engine.iter().all(|p| !alive(*p)) && !folder(&sway).exists(), "the reading ended first");
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Error("dictation is running".into()));
    assert_eq!(pids(&sway, "engine-"), engine, "no second engine while recording");
    assert_eq!(launcher(&sway, &Request::Dictate(DictateVerb::Cancel)), Reply::Done);
    assert!(wait_until(|| nothing_left(&sway)), "{:?}", d.log());
}

/// With no `[voice]` the verbs are refused with their words.
#[test]
#[ignore = "headless sway (nix develop)"]
fn read_and_dictate_off_exit_2() {
    let (sway, _d) = voice_daemon("voice-off", "", |_| {});
    assert_eq!(read(&sway, ReadVerb::Selection), Reply::Error("read aloud is off: [voice] tts is not set".into()));
    assert_eq!(launcher(&sway, &Request::Dictate(DictateVerb::Toggle)), Reply::Error("dictation is off: [voice] stt is not set".into()));
}

/// A per-sentence engine and a player that record their argv, `{voice}` and `{speed}` in them.
const VOICES: &str = "[voice]\ntts = [\"stub-say\", \"--voice\", \"{voice}\", \"{out}\"]\nplayer = [\"stub-play\", \"{file}\", \"{speed}\"]\n\
                      voices = [{ name = \"Alpha\", value = \"voices/alpha.wav\" }, { name = \"Beta\", value = \"voices/beta.wav\" }]\n\
                      sample = \"A sample sentence.\"\n";

fn recording_stubs(sway: &Sway) {
    let o = out_dir(sway);
    tools_script(
        sway,
        "stub-say",
        &format!("printf '%s\\n' \"$*\" >> {o}/argv-say\ncat > /dev/null\nprintf RIFF > \"$3\"", o = o.display()),
    );
    tools_script(sway, "stub-play", &format!("printf '%s\\n' \"$*\" >> {o}/argv-play\nexit 0", o = o.display()));
}

fn recorded(sway: &Sway, file: &str) -> String {
    std::fs::read_to_string(out_dir(sway).join(file)).unwrap_or_default()
}

fn state_file(sway: &Sway) -> PathBuf {
    sway.runtime.join("state/alpheus/voice")
}

/// `voice-set` then `read sample`: the next reading uses the saved voice and speed, which the file keeps.
#[test]
#[ignore = "headless sway (nix develop)"]
fn voice_settings_saved_and_used_by_the_next_reading() {
    let (sway, d) = voice_daemon("voice-saved", VOICES, recording_stubs);
    assert_eq!(launcher(&sway, &Request::VoiceSet(VoiceSet::Speed(150))), Reply::Done);
    assert_eq!(launcher(&sway, &Request::VoiceSet(VoiceSet::Voice("Beta".into()))), Reply::Done);
    assert_eq!(read(&sway, ReadVerb::Sample), Reply::Done);
    assert!(wait_until(|| recorded(&sway, "argv-play").contains("1.5")), "{:?}", d.log());
    assert!(recorded(&sway, "argv-say").contains("--voice voices/beta.wav"), "{}", recorded(&sway, "argv-say"));
    assert_eq!(std::fs::read_to_string(state_file(&sway)).unwrap(), "speed=150\nvoice=Beta\n");
    let Reply::Voice(body) = launcher(&sway, &Request::VoiceSettings) else { panic!("a voice body") };
    assert!(body.contains("speed 150 saved") && body.contains("voice 1 saved"), "{body}");
    assert!(!body.contains("voices/"), "a value never crosses the socket: {body}");
}

/// After a restart the saved voice is used again.
#[test]
#[ignore = "headless sway (nix develop)"]
fn voice_sample_reads_with_the_saved_voice() {
    let (sway, d) = voice_daemon("voice-restart", VOICES, recording_stubs);
    assert_eq!(launcher(&sway, &Request::VoiceSet(VoiceSet::Voice("Beta".into()))), Reply::Done);
    drop(d);
    let d = voice_session(&sway, VOICES);
    assert_eq!(read(&sway, ReadVerb::Sample), Reply::Done);
    assert!(wait_until(|| recorded(&sway, "argv-say").contains("voices/beta.wav")), "{:?}", d.log());
}

/// A saved voice the configuration no longer offers: the first voice is used, the file is kept.
#[test]
#[ignore = "headless sway (nix develop)"]
fn voice_stale_voice_falls_back_and_is_kept() {
    let (sway, d) = voice_daemon("voice-stale", VOICES, |s| {
        recording_stubs(s);
        let dir = s.runtime.join("state/alpheus");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o700)).unwrap();
        std::fs::write(dir.join("voice"), "voice=Gone\n").unwrap();
    });
    assert_eq!(read(&sway, ReadVerb::Sample), Reply::Done);
    assert!(wait_until(|| recorded(&sway, "argv-say").contains("voices/alpha.wav")), "{:?}", d.log());
    assert_eq!(std::fs::read_to_string(state_file(&sway)).unwrap(), "voice=Gone\n", "kept as it was");
    assert_eq!(d.count("voice: saved voice not offered"), 1, "{:?}", d.log());
    let Reply::Voice(body) = launcher(&sway, &Request::VoiceSettings) else { panic!("a voice body") };
    assert!(body.contains("voice 0 stale"), "{body}");
}
