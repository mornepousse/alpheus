use super::*;
use crate::features::voice::KeyAct;
use crate::features::voice::pill::PillView;
use crate::features::voice::settings::Held;
use alpheus_common::exec::fake::{FakeChild, FakeExecutor};
use alpheus_common::launcher_ipc::DictateVerb;
use alpheus_common::launcher_ipc::{Reply, VoiceSet};
use std::os::unix::fs::DirBuilderExt;
use std::time::Duration;

const LINES: &str = "tts = [\"pocket-tts-lines\", \"--voice\", \"estelle\", \"--dir\", \"{dir}\"]";
const PLAYER: &str = "player = [\"play\", \"-q\", \"{file}\", \"tempo\", \"{speed}\"]";
const THREE: [&str; 3] = ["Alpha one.", "Bravo two.", "Charlie three."];

/// A private folder of the test, removed with it.
struct Tmp(PathBuf);

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Rig {
    exec: FakeExecutor,
    voice: VoiceApp,
    dir: PathBuf,
    _tmp: Tmp,
}

fn rig(name: &str, body: &str) -> Rig {
    rig_saved(name, body, None)
}

/// As `rig`, the state file holding `saved` before the feature starts.
fn rig_saved(name: &str, body: &str, saved: Option<&str>) -> Rig {
    let dir = std::env::temp_dir().join(format!("alpheus-read-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let config = alpheus_config::config::BarConfig::from_text(&format!("[voice]\n{body}\n")).unwrap().voice;
    let exec = FakeExecutor::new();
    for program in ["pocket-tts-lines", "piper-stdin", "play", "pw-record", "eng"] {
        exec.watch_ok(program, None);
    }
    let state = dir.join("state");
    if let Some(text) = saved {
        alpheus_base::state_file::save_voice(&state, text).unwrap();
    }
    Rig { exec, voice: VoiceApp::in_dirs(&config, dir.clone(), state), _tmp: Tmp(dir.clone()), dir }
}

/// The fed engine, a speed of 1.5 in the player.
fn lines(name: &str) -> Rig {
    rig(name, &format!("{LINES}\n{PLAYER}\nspeed = 1.5\nstt = [\"whisper\", \"{{file}}\"]"))
}

fn sentences() -> Vec<String> {
    THREE.iter().map(|s| s.to_string()).collect()
}

impl Rig {
    fn begin(&mut self) -> ReadOut {
        self.voice.read_begin(&self.exec, Source::Selection(Instant::now()), sentences())
    }

    fn folder(&self) -> PathBuf {
        self.dir.join("voice-reading")
    }

    fn children(&self) -> Vec<FakeChild> {
        self.exec.children()
    }

    fn engine(&self) -> FakeChild {
        self.children().remove(0)
    }

    /// The nth player started (the engine is the first child of a fed reading).
    fn player(&self, n: usize) -> FakeChild {
        self.children().into_iter().filter(|c| c.line().starts_with("play ")).nth(n).expect("a player")
    }

    fn generation(&self, who: Who) -> u64 {
        self.voice.reading.as_ref().expect("a reading").generation_of(who).expect("a child of that kind")
    }

    /// The engine answers `name` in its folder (a file that exists and holds something).
    fn answer(&mut self, name: &str) -> (PostAction, ReadOut) {
        let path = self.folder().join(name);
        std::fs::write(&path, b"RIFF").unwrap();
        self.engine().reply(path.to_str().unwrap());
        let generation = self.generation(Who::Engine);
        self.voice.read_answers(&self.exec, generation)
    }

    /// The child of `who` ended with `code`, as the loop would hear it.
    fn ended(&mut self, who: Who, child: &FakeChild, code: i32) -> (PostAction, ReadOut) {
        child.end(Some(code));
        let generation = self.generation(who);
        self.voice.read_ended(&self.exec, who, generation)
    }

    fn spawned(&self, program: &str) -> usize {
        self.exec.calls().iter().filter(|c| c.starts_with(program)).count()
    }
}

#[test]
fn one_engine_per_reading_fed_line_by_line() {
    let mut r = lines("one-engine");
    let out = r.begin();
    assert_eq!(out.watch, [Who::Engine]);
    let folder = r.folder();
    assert_eq!(r.engine().line(), format!("pocket-tts-lines --voice estelle --dir {}", folder.display()));
    assert_eq!(r.engine().sent(), [b"Alpha one.".to_vec()]);
    let (post, out) = r.answer("0.wav");
    assert_eq!(post, PostAction::Continue);
    assert_eq!(out.watch, [Who::Player]);
    assert_eq!(r.player(0).line(), format!("play -q {}/0.wav tempo 1.5", folder.display()));
    assert_eq!(r.engine().sent(), [b"Alpha one.".to_vec(), b"Bravo two.".to_vec()]);
    assert_eq!(r.spawned("pocket-tts-lines"), 1, "one engine for the whole reading");
    for call in r.exec.calls() {
        assert!(!call.contains("Alpha") && !call.contains("Bravo"), "a sentence in an argv: {call}");
    }
}

#[test]
fn the_last_answer_closes_the_input_and_the_engine_may_go() {
    let mut r = lines("last-answer");
    r.begin();
    r.answer("0.wav");
    r.answer("1.wav");
    let first = r.player(0);
    let (_, out) = r.ended(Who::Player, &first, 0);
    assert_eq!(out.watch, [Who::Player], "the held sentence plays");
    let second = r.player(1);
    assert!(!r.engine().input_closed());
    let (_, out) = r.answer("2.wav");
    assert!(!out.failed);
    assert!(r.engine().input_closed(), "the last answer closes the engine's input");
    let engine = r.engine();
    let (post, out) = r.ended(Who::Engine, &engine, 0);
    assert_eq!(post, PostAction::Remove);
    assert!(!out.failed && !out.finished, "the engine's clean end gives no notice and the players run on");
    let (_, out) = r.ended(Who::Player, &second, 0);
    assert_eq!(out.watch, [Who::Player]);
    let third = r.player(2);
    let (_, out) = r.ended(Who::Player, &third, 0);
    assert!(out.finished && !out.failed);
    assert!(r.voice.reading.is_none());
    assert!(!r.folder().exists(), "the reading's folder goes with it");
}

#[test]
fn an_engine_that_ends_early_fails_once() {
    let mut r = lines("early-end");
    r.begin();
    let engine = r.engine();
    let (post, out) = r.ended(Who::Engine, &engine, 1);
    assert_eq!(post, PostAction::Remove);
    assert!(out.failed && out.finished);
    assert!(r.voice.reading.is_none());
    assert_eq!(r.children().len(), 1, "no player started");
    assert!(!r.folder().exists());
}

#[test]
fn an_answer_outside_the_folder_fails() {
    let mut r = lines("outside");
    r.begin();
    let outside = r.dir.join("x.wav");
    std::fs::write(&outside, b"RIFF").unwrap();
    r.engine().reply(outside.to_str().unwrap());
    let generation = r.generation(Who::Engine);
    let (post, out) = r.voice.read_answers(&r.exec, generation);
    assert_eq!(post, PostAction::Remove);
    assert!(out.failed && out.finished);
    assert_eq!(r.children().len(), 1, "nothing played");
    assert!(r.engine().killed(), "the engine never outlives its reading");
}

#[test]
fn an_answer_with_nothing_awaited_fails() {
    let mut r = lines("unasked");
    r.begin();
    r.answer("0.wav");
    r.answer("1.wav");
    r.engine().reply("2.wav");
    let generation = r.generation(Who::Engine);
    let (_, out) = r.voice.read_answers(&r.exec, generation);
    assert!(out.failed, "sentence 2 was not asked for yet");
}

#[test]
fn ending_a_paused_player_resumes_then_ends_it() {
    let mut r = lines("paused-stop");
    r.begin();
    r.answer("0.wav");
    let player = r.player(0);
    r.voice.read_verb(&r.exec, ReadVerb::Pause);
    assert_eq!(player.pauses(), 1);
    let out = r.voice.read_verb(&r.exec, ReadVerb::Stop);
    assert!(out.finished && !out.failed);
    assert_eq!((player.resumes(), player.terminates()), (1, 1), "a stopped process does not act on SIGTERM");
    assert!(player.killed(), "and it is dropped");
    let engine = r.engine();
    assert_eq!(engine.terminates(), 1);
    assert!(engine.killed());
    assert!(r.voice.reading.is_none());
    assert!(!r.folder().exists(), "the WAVs and the folder are gone");
}

#[test]
fn a_failed_player_fails_the_reading_once() {
    let mut r = lines("player-fails");
    r.begin();
    r.answer("0.wav");
    let player = r.player(0);
    let (_, out) = r.ended(Who::Player, &player, 1);
    assert!(out.failed && out.finished);
    assert!(r.engine().killed());
    assert!(!r.folder().exists());
}

#[test]
fn the_read_key_again_stops_or_replaces() {
    let mut r = lines("key");
    let t = Instant::now();
    r.voice.read_begin(&r.exec, Source::Selection(t), sentences());
    assert_eq!(r.voice.key_act(None), KeyAct::Stop);
    assert_eq!(r.voice.key_act(Some(t)), KeyAct::Stop, "the same selection");
    r.voice.read_verb(&r.exec, ReadVerb::Stop);
    assert_eq!(r.engine().terminates(), 1, "stop ends the engine");
    assert_eq!(r.voice.key_act(Some(t + Duration::from_secs(1))), KeyAct::Start, "nothing reading");

    r.voice.read_begin(&r.exec, Source::Selection(t), sentences());
    let old = r.children().remove(1);
    assert_eq!(r.voice.key_act(Some(t + Duration::from_secs(1))), KeyAct::Replace);
    r.voice.read_begin(&r.exec, Source::Selection(t + Duration::from_secs(1)), sentences());
    assert_eq!(old.terminates(), 1, "the old engine is ended first");
    assert_eq!(r.spawned("pocket-tts-lines"), 3);
    assert!(r.folder().is_dir(), "a new folder for the new engine");
}

#[test]
fn speed_verbs_restart_the_player_only() {
    let mut r = lines("speed");
    r.begin();
    r.answer("0.wav");
    let first = r.player(0);
    let sent = r.engine().sent();
    let out = r.voice.read_verb(&r.exec, ReadVerb::Faster);
    assert_eq!(out.watch, [Who::Player]);
    assert_eq!(first.terminates(), 1);
    assert_eq!(r.player(1).line(), format!("play -q {}/0.wav tempo 1.75", r.folder().display()));
    assert_eq!(r.engine().sent(), sent, "the engine is not asked again");
    assert_eq!(r.spawned("pocket-tts-lines"), 1);
}

#[test]
fn per_sentence_engines_still_work() {
    let mut r = rig("per-sentence", &format!("tts = [\"piper-stdin\", \"--out\", \"{{out}}\"]\n{PLAYER}"));
    r.begin();
    let engine = r.engine();
    assert_eq!(engine.line(), format!("piper-stdin --out {}/voice-0.wav", r.dir.display()));
    assert_eq!(engine.input(), Some(b"Alpha one.".to_vec()), "the sentence on standard input");
    assert!(engine.sent().is_empty(), "no fed engine");
    std::fs::write(r.dir.join("voice-0.wav"), b"RIFF").unwrap();
    let (post, out) = r.ended(Who::Engine, &engine, 0);
    assert_eq!(post, PostAction::Remove);
    assert_eq!(out.watch, [Who::Player, Who::Engine], "the player, and the next sentence's run");
    assert_eq!(r.player(0).line(), format!("play -q {}/voice-0.wav tempo 1.0", r.dir.display()));
}

#[test]
fn a_failed_per_sentence_run_gives_one_notice() {
    let mut r = rig("per-sentence-fails", &format!("tts = [\"piper-stdin\", \"--out\", \"{{out}}\"]\n{PLAYER}"));
    r.begin();
    let engine = r.engine();
    let (_, out) = r.ended(Who::Engine, &engine, 1);
    assert!(out.failed && out.finished);
    assert!(!r.dir.join("voice-0.wav").exists(), "its file goes");
    assert_eq!(r.children().len(), 1);
}

#[test]
fn a_selection_change_during_a_reading_does_nothing() {
    let mut r = lines("selection-change");
    let t = Instant::now();
    r.voice.read_begin(&r.exec, Source::Selection(t), sentences());
    let calls = r.exec.calls();
    assert_eq!(r.voice.key_act(Some(t + Duration::from_secs(5))), KeyAct::Replace, "only the key replaces");
    assert_eq!(r.exec.calls(), calls);
    assert!(r.voice.reading.is_some());
}

#[test]
fn dropping_the_feature_ends_the_reading() {
    let mut r = lines("drop");
    r.begin();
    r.answer("0.wav");
    let (engine, player) = (r.engine(), r.player(0));
    let (voice, folder) = (r.voice, r.dir.join("voice-reading"));
    assert!(folder.is_dir());
    drop(voice);
    assert!(engine.killed() && player.killed(), "both killed and reaped");
    assert!(!folder.exists());
}

#[test]
fn the_engine_closing_its_output_ends_only_the_answers_watch() {
    let mut r = lines("closed-output");
    r.begin();
    r.engine().close_output();
    let generation = r.generation(Who::Engine);
    let (post, out) = r.voice.read_answers(&r.exec, generation);
    assert_eq!(post, PostAction::Remove);
    assert!(!out.failed && r.voice.reading.is_some(), "the pidfd tells the end");
}

#[test]
fn a_last_answer_and_the_end_in_one_wake_up_is_no_failure() {
    let mut r = lines("answer-then-end");
    r.voice.read_begin(&r.exec, Source::Selection(Instant::now()), vec!["Alpha one.".into()]);
    let path = r.folder().join("0.wav");
    std::fs::write(&path, b"RIFF").unwrap();
    r.engine().reply(path.to_str().unwrap());
    let engine = r.engine();
    let (_, out) = r.ended(Who::Engine, &engine, 0);
    assert!(!out.failed, "the answer waiting in the pipe is read before the end is judged");
    assert_eq!(out.watch, [Who::Player]);
}

#[test]
fn a_stale_end_is_dropped() {
    let mut r = lines("stale");
    r.begin();
    let (post, out) = r.voice.read_ended(&r.exec, Who::Player, 999);
    assert_eq!(post, PostAction::Remove);
    assert!(!out.failed && r.voice.reading.is_some());
    let (post, _) = r.voice.read_answers(&r.exec, 999);
    assert_eq!(post, PostAction::Remove);
}

#[test]
fn a_child_not_ended_yet_stays_watched() {
    let mut r = lines("pending");
    r.begin();
    let generation = r.generation(Who::Engine);
    let (post, _) = r.voice.read_ended(&r.exec, Who::Engine, generation);
    assert_eq!(post, PostAction::Continue);
}

#[test]
fn the_dictation_key_stops_a_reading_first() {
    let mut r = lines("dictation-stops");
    r.begin();
    r.answer("0.wav");
    let (engine, player) = (r.engine(), r.player(0));
    let out = r.voice.dictate(&r.exec, &Vec::new, DictateVerb::Toggle);
    assert!(out.read.finished, "the reading's end reaches the glue");
    assert_eq!((engine.terminates(), player.terminates()), (1, 1));
    assert!(r.voice.reading.is_none());
    assert!(r.exec.calls().iter().any(|c| c.starts_with("pw-record")), "then the recording starts");
}

#[test]
fn a_reading_shows_in_the_state_the_verbs_judge() {
    let mut r = lines("state");
    assert!(!r.voice.state().reading);
    r.begin();
    assert!(r.voice.state().reading);
    r.voice.read_verb(&r.exec, ReadVerb::Stop);
    assert!(!r.voice.state().reading);
}

#[test]
fn a_child_that_cannot_be_started_fails_the_reading() {
    let mut r = lines("no-engine");
    r.exec.watch_err("pocket-tts-lines", alpheus_common::exec::ExecError::NotFound);
    let out = r.begin();
    assert!(out.failed && out.finished);
    assert!(r.voice.reading.is_none());
    assert!(!r.folder().exists());
}

#[test]
fn a_line_the_engine_refuses_fails_the_reading() {
    let mut r = lines("refused-line");
    let long = "a".repeat(alpheus_common::exec::MAX_INPUT);
    let out = r.voice.read_begin(&r.exec, Source::Area(Instant::now()), vec![long]);
    assert!(out.failed && out.finished, "the model never hands the engine a refused line, but the glue judges the send");
}

#[test]
fn the_pill_view_follows_the_reading_then_the_note() {
    let mut r = lines("view");
    assert_eq!(r.voice.view(), None);
    r.voice.note = Some(crate::features::voice::Note::NothingToRead);
    assert_eq!(r.voice.view(), Some(PillView::Note(crate::features::voice::Note::NothingToRead)));
    r.begin();
    let Some(PillView::Reading(v)) = r.voice.view() else { panic!("a reading") };
    assert_eq!((v.at, v.of, v.waiting), (1, 3, true));
    r.voice.dictate(&r.exec, &Vec::new, DictateVerb::Toggle);
    assert_eq!(r.voice.view(), Some(PillView::Recording));
}

#[test]
fn a_reading_does_not_begin_while_a_dictation_records() {
    let mut r = lines("begin-while-recording");
    r.voice.dictate(&r.exec, &Vec::new, DictateVerb::Toggle);
    let spawned = r.children().len();
    let out = r.begin();
    assert!(!out.failed && out.watch.is_empty());
    assert!(r.voice.reading.is_none(), "the microphone would record the voice");
    assert_eq!(r.children().len(), spawned, "no engine spawned");
    assert!(!r.folder().exists());
}

#[test]
fn giving_up_ends_the_reading_even_when_the_reader_is_over() {
    let mut r = lines("give-up-over");
    r.begin();
    let (engine, folder) = (r.engine(), r.folder());
    // The reader has failed already (a panic after it): nothing is left to say, still the reading goes.
    r.voice.reading.as_mut().unwrap().reader.fail();
    let out = r.voice.read_fail(&r.exec);
    assert!(out.finished, "the glue is told it is over");
    assert!(r.voice.reading.is_none(), "dropped whatever the reader says");
    assert_eq!(engine.terminates(), 1);
    assert!(!folder.exists());
}

#[test]
fn a_fed_engine_without_an_answers_pipe_cannot_be_watched() {
    let mut r = lines("no-answers");
    r.exec.exit_fds(true);
    r.begin();
    assert!(r.voice.reading.as_ref().unwrap().watch_of(Who::Engine).is_some());
    r.engine().without_reply_fd();
    assert!(r.voice.reading.as_ref().unwrap().watch_of(Who::Engine).is_none(), "the reading fails rather than wait for answers");
}

#[test]
fn finishing_ends_the_engine_too() {
    let mut r = lines("finish-ends-engine");
    r.begin();
    let engine = r.engine();
    let mut out = ReadOut::default();
    let reading = r.voice.reading.as_mut().unwrap();
    reading.act(
        &ReadCx { exec: &r.exec, dir: &r.dir, config: &r.voice.config, generations: &r.voice.generations, speed: Speed(100), voice: None },
        Act::Finished,
        &mut out,
    );
    assert!(out.finished);
    assert_eq!(engine.terminates(), 1);
}

#[test]
fn a_child_already_gone_is_not_a_watch_failure() {
    let mut r = lines("gone-child");
    r.begin();
    let reading = r.voice.reading.as_ref().unwrap();
    assert!(reading.has(Who::Engine) && !reading.has(Who::Player));
    assert!(!reading.has(Who::Recorder));
    let mut out = ReadOut::default();
    let reading = r.voice.reading.as_mut().unwrap();
    reading.end_engine(&mut out);
    assert!(!reading.has(Who::Engine), "an engine ended in the same step has nothing to watch");
}

const VOICES: &str = "tts = [\"eng\", \"--voice\", \"{voice}\", \"--out\", \"{out}\"]\n\
    voices = [{ name = \"Alpha\", value = \"voices/alpha.wav\" }, { name = \"Beta\", value = \"voices/beta.wav\" }]\n\
    speed = 1.25";

/// The first sentence's engine run ended well: the player's line.
fn first_player(r: &mut Rig) -> String {
    r.begin();
    std::fs::write(r.dir.join("voice-0.wav"), b"RIFF").unwrap();
    let engine = r.engine();
    r.ended(Who::Engine, &engine, 0);
    r.player(0).line()
}

#[test]
fn the_next_reading_uses_the_saved_speed_and_voice() {
    let mut r = rig_saved("saved", &format!("{VOICES}\n{PLAYER}"), Some("speed=150\nvoice=Beta\n"));
    r.begin();
    assert_eq!(r.engine().line(), format!("eng --voice voices/beta.wav --out {}/voice-0.wav", r.dir.display()));
    let mut p = rig_saved("saved-player", &format!("{VOICES}\n{PLAYER}"), Some("speed=150\nvoice=Beta\n"));
    assert!(first_player(&mut p).ends_with(" tempo 1.5"), "the saved speed, not [voice] speed");
}

#[test]
fn without_a_saved_state_the_config_and_the_first_voice_rule() {
    let mut r = rig("unsaved", &format!("{VOICES}\n{PLAYER}"));
    r.begin();
    assert!(r.engine().line().starts_with("eng --voice voices/alpha.wav --out "));
    let mut r = rig("unsaved-speed", &format!("{VOICES}\n{PLAYER}"));
    assert!(first_player(&mut r).ends_with(" tempo 1.25"), "[voice] speed");
}

#[test]
fn a_stale_voice_falls_back_logs_once_and_keeps_the_file() {
    let mut r = rig_saved("stale-voice", &format!("{VOICES}\n{PLAYER}"), Some("voice=Gone\n"));
    r.begin();
    assert!(r.engine().line().starts_with("eng --voice voices/alpha.wav --out "), "the first voice");
    let text = std::fs::read(r.dir.join("state").join("voice")).unwrap();
    assert_eq!(text, b"voice=Gone\n", "the file is kept as it was");
    assert!(r.voice.held.stale);
}

#[test]
fn off_costs_nothing() {
    // A state file that would be read if anything read it, and a state folder that is a file.
    let dir = std::env::temp_dir().join(format!("alpheus-read-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let _tmp = Tmp(dir.clone());
    let state = dir.join("state");
    alpheus_base::state_file::save_voice(&state, "speed=150\nvoice=Beta\n").unwrap();
    let off = alpheus_config::config::BarConfig::from_text("").unwrap().voice;
    let v = VoiceApp::in_dirs(&off, dir.clone(), state.clone());
    assert_eq!(v.held, Held::default(), "read aloud off: the file is not read");
    let not_a_dir = dir.join("file");
    std::fs::write(&not_a_dir, "x").unwrap();
    let v = VoiceApp::in_dirs(&off, dir.clone(), not_a_dir);
    assert_eq!(v.held, Held::default());
    assert_eq!(crate::features::voice::settings::body(&v.config, &v.held, None), alpheus_common::wire::voice::VoiceBody::Off);
    let on = alpheus_config::config::BarConfig::from_text(&format!("[voice]\n{VOICES}\n")).unwrap().voice;
    assert_eq!(VoiceApp::in_dirs(&on, dir.clone(), state).held.speed, Some(Speed(150)), "on: the file is read");
}

/// A reading of the per-sentence engine whose player takes `{speed}`, stepped by the pill.
fn stepped(name: &str) -> Rig {
    let mut r = rig(name, &format!("{VOICES}\n{PLAYER}"));
    r.begin();
    r
}

fn step(r: &mut Rig, verb: ReadVerb) -> ReadOut {
    let out = r.voice.read_verb(&r.exec, verb);
    assert!(out.save.is_none(), "a step saves nothing");
    out
}

/// The reading ends by its stop key; the file's text.
fn end(r: &mut Rig) -> Option<String> {
    let out = r.voice.read_verb(&r.exec, ReadVerb::Stop);
    assert!(out.finished);
    std::fs::read_to_string(r.dir.join("state").join("voice")).ok()
}

#[test]
fn a_stepped_speed_is_saved_once_at_the_end() {
    let mut r = stepped("stepped");
    std::fs::write(r.dir.join("voice-0.wav"), b"RIFF").unwrap();
    let engine = r.engine();
    r.ended(Who::Engine, &engine, 0);
    step(&mut r, ReadVerb::Faster);
    step(&mut r, ReadVerb::Faster);
    assert!(!r.dir.join("state").join("voice").exists(), "nothing is written while the reading goes");
    assert_eq!(end(&mut r).as_deref(), Some("speed=175\n"), "1.25 and two steps");
    // A reading with no step writes nothing; steps back to the start neither.
    let mut quiet = stepped("quiet");
    assert_eq!(end(&mut quiet), None);
    let mut back = stepped("back");
    step(&mut back, ReadVerb::Faster);
    step(&mut back, ReadVerb::Slower);
    assert_eq!(end(&mut back), None, "the start speed again");
}

#[test]
fn a_reset_during_a_reading_is_not_undone_by_its_end() {
    let mut r = stepped("reset-during");
    step(&mut r, ReadVerb::Faster);
    assert_eq!(r.voice.set(&VoiceSet::Reset), Reply::Done);
    assert_eq!(end(&mut r), None, "the file stays absent: the step before the reset is not saved");
    let mut again = stepped("reset-then-step");
    step(&mut again, ReadVerb::Faster);
    again.voice.set(&VoiceSet::Reset);
    step(&mut again, ReadVerb::Faster);
    assert_eq!(end(&mut again).as_deref(), Some("speed=175\n"), "a step after the reset is saved");
}

#[test]
fn a_speed_set_from_the_page_during_a_reading_is_not_overwritten_by_its_end() {
    let mut r = stepped("set-during");
    step(&mut r, ReadVerb::Faster);
    assert_eq!(r.voice.set(&VoiceSet::Speed(100)), Reply::Done);
    assert_eq!(end(&mut r).as_deref(), Some("speed=100\n"), "the last explicit choice wins");
    // A voice chosen meanwhile leaves the pill's step to be saved.
    let mut v = stepped("voice-during");
    step(&mut v, ReadVerb::Faster);
    v.voice.set(&VoiceSet::Voice("Beta".into()));
    assert!(end(&mut v).is_some_and(|t| t.contains("speed=150")), "only a speed change rebases");
}

#[test]
fn a_saved_speed_off_the_fives_is_rounded() {
    let mut r = rig("odd", &format!("tts = [\"eng\", \"{{out}}\"]\n{PLAYER}\nspeed = 1.33"));
    r.begin();
    step(&mut r, ReadVerb::Faster);
    assert_eq!(end(&mut r).as_deref(), Some("speed=160\n"), "1.58 is kept as 1.6: the file takes multiples of 5");
}

#[test]
fn the_sample_reads_like_a_selection() {
    let name = "sample";
    let lexicon = std::env::temp_dir().join(format!("alpheus-read-{name}-{}", std::process::id())).join("lexicon.txt");
    let body = format!("{VOICES}\n{PLAYER}\nlexicon = \"{}\"", lexicon.display());
    let mut r = rig_saved(name, &body, Some("speed=150\nvoice=Beta\n"));
    std::fs::write(&lexicon, "alpheus = alfeus\n").unwrap();
    // A reading is going: the sample replaces it.
    r.begin();
    let old = r.engine();
    let text = r.voice.config.sample.clone();
    let sentences = r.voice.prepared(text);
    r.voice.read_begin(&r.exec, Source::Sample(Instant::now()), sentences);
    assert!(old.killed() || old.terminates() > 0, "the reading in progress is stopped first");
    let engine = r.children().into_iter().last().expect("the sample's engine");
    assert_eq!(engine.input(), Some(b"This is how alfeus reads to you.".to_vec()), "through the lexicon, on standard input");
    assert!(engine.line().contains("voices/beta.wav"), "the saved voice: {}", engine.line());
    for call in r.exec.calls() {
        assert!(!call.contains("alfeus") && !call.contains("reads to you"), "the sentence in an argv: {call}");
    }
    std::fs::write(r.dir.join("voice-0.wav"), b"RIFF").unwrap();
    r.ended(Who::Engine, &engine, 0);
    assert!(r.player(0).line().ends_with(" tempo 1.5"), "the saved speed");
}
