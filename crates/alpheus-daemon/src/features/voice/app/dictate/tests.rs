use super::*;
use crate::features::voice::dictation::STOP_LIMIT;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::{ExecError, MAX_INPUT};
use std::os::unix::fs::DirBuilderExt;

const STT: &str = "[voice]\nstt = [\"whisper\", \"-f\", \"{file}\"]\n";

struct Rig {
    exec: FakeExecutor,
    dir: PathBuf,
    config: VoiceConfig,
    dictator: Dictator,
    copy: Vec<String>,
}

fn rig(name: &str, config: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!("alpheus-dictate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let config = alpheus_config::config::BarConfig::from_text(config).unwrap().voice;
    let exec = FakeExecutor::new();
    exec.watch_ok("pw-record", Some(Some(0)));
    for p in ["whisper", "wtype", "wl-copy"] {
        exec.watch_ok(p, None);
    }
    let dictator = Dictator::new(&config);
    Rig { exec, dir, config, dictator, copy: vec!["wl-copy".into()] }
}

impl Rig {
    fn with<R>(&mut self, f: impl FnOnce(&mut Dictator, &Cx) -> R) -> R {
        let copy = self.copy.clone();
        let source = move || copy.clone();
        let cx = Cx { exec: &self.exec, dir: &self.dir, config: &self.config, copy_source: &source, copy: OnceCell::new() };
        f(&mut self.dictator, &cx)
    }

    fn toggle(&mut self) -> Out {
        self.with(|d, cx| d.verb(cx, DictateVerb::Toggle, &mut || {}))
    }

    /// The running child ended with `code`; what the loop would then answer.
    fn end(&mut self, code: Option<i32>) -> Ready {
        let run = self.dictator.running_child().unwrap();
        let (who, generation) = (run.who, run.generation);
        self.exec.children().last().unwrap().end(code);
        self.with(|d, cx| d.child_ready(cx, who, generation))
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(&self.dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// A dictation recorded, stopped, its recogniser started.
    fn transcribing(&mut self) {
        self.toggle();
        self.toggle();
        std::fs::write(self.dir.join(DICTATION_WAV), b"RIFF").unwrap();
        self.end(Some(0));
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn out_of(ready: Ready) -> Out {
    match ready {
        Ready::Ended(out) => out,
        Ready::Pending => panic!("pending"),
        Ready::Stale => panic!("stale"),
    }
}

#[test]
fn dictate_records_then_transcribes_then_types() {
    let mut r = rig("flow", STT);
    let out = r.toggle();
    assert!(out.started);
    let wav = r.dir.join(DICTATION_WAV);
    assert_eq!(r.exec.calls(), [format!("pw-record --rate 16000 --channels 1 {}", wav.display())]);
    r.toggle();
    assert_eq!(r.exec.children()[0].interrupts(), 1, "the second key stops the recorder");
    std::fs::write(&wav, b"RIFF....").unwrap();
    let out = out_of(r.end(Some(0)));
    assert!(out.started);
    let txt = r.dir.join(DICTATION_TXT);
    assert_eq!(r.exec.calls()[1], format!("whisper -f {}", wav.display()));
    assert_eq!(r.exec.children()[1].stdout(), Some(txt.clone()));
    std::fs::write(&txt, "bonjour\nle monde").unwrap();
    out_of(r.end(Some(0)));
    assert_eq!(r.exec.calls()[2], "wtype -");
    assert_eq!(r.exec.children()[2].input(), Some(b"bonjour le monde".to_vec()));
    assert_eq!(r.files(), Vec::<String>::new(), "both files gone before the text is typed");
    let out = out_of(r.end(Some(0)));
    assert!(!out.failed && out.note.is_none());
    assert!(!r.dictator.running());
    assert!(r.exec.calls().iter().all(|c| !c.contains("bonjour")), "no text in any argv");
}

#[test]
fn the_files_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let mut r = rig("mode", STT);
    r.toggle();
    let mode = std::fs::metadata(r.dir.join(DICTATION_WAV)).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn the_cap_timer_stops_the_recording() {
    let mut r = rig("cap", STT);
    assert_eq!(r.dictator.cap(), None);
    let before = Instant::now();
    r.toggle();
    let at = r.dictator.cap().expect("armed while recording");
    assert!(at >= before + std::time::Duration::from_secs(60) && at <= Instant::now() + std::time::Duration::from_secs(60));
    let out = r.with(|d, cx| d.cap_reached(cx));
    assert!(!out.failed);
    assert_eq!(r.exec.children()[0].interrupts(), 1, "the cap stops as the key does");
    assert_eq!(r.dictator.cap(), None, "absent once stopping");
}

#[test]
fn a_failed_type_is_copied() {
    let mut r = rig("copy", STT);
    r.transcribing();
    std::fs::write(r.dir.join(DICTATION_TXT), "bonjour").unwrap();
    out_of(r.end(Some(0)));
    let out = out_of(r.end(Some(1)));
    assert!(out.started, "the copy command started");
    assert_eq!(r.exec.calls()[3], "wl-copy");
    assert_eq!(r.exec.children()[3].input(), Some(b"bonjour".to_vec()));
    let out = out_of(r.end(Some(0)));
    assert_eq!(out.note, Some(Note::CopiedPasteIt));
    assert_eq!(r.files(), Vec::<String>::new());
    // A typer that cannot start goes the same way.
    let mut r = rig("copy2", STT);
    r.exec.watch_err("wtype", ExecError::NotFound);
    r.transcribing();
    std::fs::write(r.dir.join(DICTATION_TXT), "bonjour").unwrap();
    let out = out_of(r.end(Some(0)));
    assert!(out.started);
    assert_eq!(r.exec.calls().last().unwrap(), "wl-copy");
    assert!(r.exec.calls().iter().all(|c| !c.contains("bonjour")));
}

#[test]
fn a_text_over_a_page_is_copied_through_the_file() {
    let mut r = rig("big", STT);
    r.transcribing();
    let long = "mot ".repeat(MAX_INPUT / 3);
    std::fs::write(r.dir.join(DICTATION_TXT), &long).unwrap();
    out_of(r.end(Some(0)));
    let child = r.exec.children().pop().unwrap();
    assert_eq!(child.line(), "wl-copy");
    assert_eq!(child.input().map(|i| i.len()), Some(long.trim().len()));
    assert_eq!(r.files(), [DICTATION_TXT], "the file the command reads, until it ends");
    let out = out_of(r.end(Some(0)));
    assert_eq!(out.note, Some(Note::CopiedPasteIt));
    assert_eq!(r.files(), Vec::<String>::new());
}

#[test]
fn an_empty_copy_command_says_so() {
    let mut r = rig("nocopy", STT);
    r.copy = Vec::new();
    r.transcribing();
    std::fs::write(r.dir.join(DICTATION_TXT), "bonjour").unwrap();
    out_of(r.end(Some(0)));
    let out = out_of(r.end(Some(1)));
    assert_eq!(out.note, Some(Note::NothingToCopyWith));
    assert!(!out.failed && !out.started);
    assert_eq!(r.exec.children().len(), 3, "no copy started");
    assert_eq!(r.files(), Vec::<String>::new());
    assert!(!r.dictator.running());
}

#[test]
fn a_recorder_that_cannot_start_fails() {
    let mut r = rig("norec", STT);
    r.exec.watch_err("pw-record", ExecError::NotFound);
    let out = r.toggle();
    assert!(out.failed && !out.started);
    assert_eq!(r.files(), Vec::<String>::new());
    assert!(!r.dictator.running());
}

#[test]
fn nothing_heard_removes_the_files() {
    let mut r = rig("quiet", STT);
    r.transcribing();
    std::fs::write(r.dir.join(DICTATION_TXT), " \n").unwrap();
    let out = out_of(r.end(Some(0)));
    assert_eq!(out.note, Some(Note::NothingHeard));
    assert_eq!(r.files(), Vec::<String>::new());
}

#[test]
fn a_cancel_ends_the_child_and_the_files() {
    let mut r = rig("cancel", STT);
    r.toggle();
    let out = r.with(|d, cx| d.verb(cx, DictateVerb::Cancel, &mut || {}));
    assert!(!out.failed);
    assert!(r.exec.children()[0].killed(), "the recorder is dropped: killed and reaped");
    assert_eq!(r.files(), Vec::<String>::new());
    assert!(!r.dictator.running());
}

#[test]
fn dictation_stops_a_reading_first() {
    let mut r = rig("first", STT);
    let mut at = None;
    let calls = r.exec.calls().len();
    let mut stop = || at = Some(calls);
    r.with(|d, cx| d.verb(cx, DictateVerb::Toggle, &mut stop));
    assert_eq!(at, Some(0), "stopped before the recorder started");
    assert_eq!(r.exec.calls().len(), 1);
    // The second key (to stop recording) does not stop a reading again.
    let mut again = false;
    r.with(|d, cx| d.verb(cx, DictateVerb::Toggle, &mut || again = true));
    assert!(!again);
}

#[test]
fn a_stale_end_is_ignored() {
    let mut r = rig("stale", STT);
    r.toggle();
    let generation = r.dictator.running_child().unwrap().generation;
    let ready = r.with(|d, cx| d.child_ready(cx, Who::Recorder, generation + 1));
    assert!(matches!(ready, Ready::Stale));
    let ready = r.with(|d, cx| d.child_ready(cx, Who::Recorder, generation));
    assert!(matches!(ready, Ready::Pending), "still running");
}

#[test]
fn giving_up_wipes_the_transcript() {
    let mut r = rig("giveup", STT);
    r.toggle();
    r.dictator.text = Some("a transcript".into());
    let out = r.with(|d, cx| d.give_up(cx));
    assert!(out.failed);
    assert!(r.dictator.text.is_none(), "the text is not kept");
}

/// What the panic branches of the timer and the pidfd callback rely on: a step that died in
/// Stopping leaves the dictation idle again, its deadline gone.
#[test]
fn giving_up_from_stopping_leaves_the_dictation_idle() {
    let mut r = rig("giveupstop", STT);
    r.exec.watch_ok("pw-record", None);
    r.toggle();
    r.toggle();
    assert_eq!(r.dictator.model.phase(), Phase::Stopping);
    r.with(|d, cx| d.give_up(cx));
    assert_eq!(r.dictator.model.phase(), Phase::Idle);
    assert_eq!(r.dictator.stop_by(), None, "no deadline left");
}

#[test]
fn the_stop_limit_ends_a_recorder_that_does_not_exit() {
    let mut r = rig("limit", STT);
    r.exec.watch_ok("pw-record", None);
    assert_eq!(r.dictator.stop_by(), None);
    r.toggle();
    assert_eq!(r.dictator.stop_by(), None, "recording: only the cap");
    let before = Instant::now();
    r.toggle();
    let at = r.dictator.stop_by().expect("armed once stopping");
    assert!(at >= before + STOP_LIMIT && at <= Instant::now() + STOP_LIMIT);
    std::fs::write(r.dir.join(DICTATION_WAV), b"RIFF").unwrap();
    let out = r.with(|d, cx| d.stop_limit_reached(cx));
    assert!(out.started && !out.failed, "the recogniser started");
    assert!(r.exec.children()[0].killed(), "the recorder is dropped: killed and reaped");
    assert_eq!(r.exec.children().len(), 2, "the recogniser");
    assert_eq!(r.dictator.running_child().unwrap().who, Who::Recogniser);
    assert_eq!(r.dictator.stop_by(), None, "disarmed");
}

#[test]
fn a_recorder_that_ended_in_time_leaves_no_stop_deadline() {
    let mut r = rig("inlimit", STT);
    r.toggle();
    r.toggle();
    std::fs::write(r.dir.join(DICTATION_WAV), b"RIFF").unwrap();
    r.end(Some(0));
    assert_eq!(r.dictator.stop_by(), None);
    let out = r.with(|d, cx| d.stop_limit_reached(cx));
    assert!(!out.started && !out.failed, "a late timer does nothing");
}

#[test]
fn a_stuck_recorder_that_wrote_nothing_fails_at_the_limit() {
    let mut r = rig("empty", STT);
    r.toggle();
    r.toggle();
    let out = r.with(|d, cx| d.stop_limit_reached(cx));
    assert!(out.failed);
    assert_eq!(r.files(), Vec::<String>::new());
}
