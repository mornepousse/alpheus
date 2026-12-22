use super::*;
use crate::features::voice::settings::Held;
use alpheus_base::state_file;
use alpheus_common::wire::voice::VoiceBody;
use std::os::unix::fs::MetadataExt;

const VOICES: &str = "tts = [\"eng\", \"--voice\", \"{voice}\", \"--out\", \"{out}\", \"--speed\", \"{speed}\"]\n\
    voices = [{ name = \"Alpha\", value = \"voices/alpha.wav\" }, { name = \"Beta\", value = \"voices/beta.wav\" }]\nspeed = 1.25";

/// A feature built over a folder of its own (removed with the test), and the voice file's path.
struct Rig {
    voice: VoiceApp,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn rig(name: &str, body: &str) -> Rig {
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(format!("alpheus-voice-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let config = alpheus_config::config::BarConfig::from_text(&format!("[voice]\n{body}\n")).unwrap().voice;
    Rig { voice: VoiceApp::in_dirs(&config, dir.clone(), dir.join("state")), dir }
}

impl Rig {
    fn file(&self) -> PathBuf {
        self.dir.join("state").join("voice")
    }

    fn text(&self) -> Option<String> {
        std::fs::read_to_string(self.file()).ok()
    }

    /// The file's inode: a write puts a new file in place, so it changes at each one.
    fn inode(&self) -> Option<u64> {
        std::fs::metadata(self.file()).ok().map(|m| m.ino())
    }
}

fn err(text: &str) -> Reply {
    Reply::Error(text.into())
}

#[test]
fn set_writes_only_on_change() {
    let mut r = rig("on-change", VOICES);
    assert_eq!(r.voice.set(&VoiceSet::Speed(150)), Reply::Done);
    let first = r.inode().expect("written");
    assert_eq!(r.voice.set(&VoiceSet::Speed(150)), Reply::Done);
    assert_eq!(r.inode(), Some(first), "the same speed again: no write");
    assert_eq!(r.voice.set(&VoiceSet::Voice("Alpha".into())), Reply::Done);
    let second = r.inode().expect("written");
    assert_ne!(second, first, "a new voice: written");
    assert_eq!(r.text().as_deref(), Some("speed=150\nvoice=Alpha\n"));
    assert_eq!(r.voice.set(&VoiceSet::Voice("Alpha".into())), Reply::Done);
    assert_eq!(r.inode(), Some(second), "the voice held again: no write");
    assert_eq!(r.voice.set(&VoiceSet::Speed(175)), Reply::Done);
    assert_eq!(r.text().as_deref(), Some("speed=175\nvoice=Alpha\n"));
}

#[test]
fn set_refuses_with_fixed_words() {
    let fixed = "tts = [\"e\", \"{out}\"]";
    let cases: &[(&str, &str, VoiceSet, &str)] = &[
        ("fixed", fixed, VoiceSet::Speed(150), "the reading speed is fixed: no {speed} in [voice] tts or player"),
        ("range", VOICES, VoiceSet::Speed(152), "speed 50 to 300 by 5"),
        ("low", VOICES, VoiceSet::Speed(45), "speed 50 to 300 by 5"),
        ("high", VOICES, VoiceSet::Speed(305), "speed 50 to 300 by 5"),
        ("unknown", VOICES, VoiceSet::Voice("Gamma".into()), "no such voice"),
        ("no-voices", "tts = [\"e\", \"{out}\", \"{speed}\"]", VoiceSet::Voice("Alpha".into()), "no such voice"),
        ("off", "", VoiceSet::Voice("Alpha".into()), "read aloud is off: [voice] tts is not set"),
        ("off-speed", "", VoiceSet::Speed(150), "read aloud is off: [voice] tts is not set"),
    ];
    for (name, body, to, want) in cases {
        let mut r = rig(name, body);
        assert_eq!(r.voice.set(to), err(want), "{name}");
        assert!(r.text().is_none(), "{name}: a refused change writes nothing");
        assert_eq!(r.voice.held, Held::default(), "{name}");
    }
}

#[test]
fn reset_removes_the_file_and_restores_the_config() {
    let mut r = rig("reset", VOICES);
    r.voice.set(&VoiceSet::Speed(200));
    r.voice.set(&VoiceSet::Voice("Beta".into()));
    assert!(r.file().exists());
    assert_eq!(r.voice.set(&VoiceSet::Reset), Reply::Done);
    assert!(!r.file().exists());
    assert_eq!(r.voice.held, Held::default());
    let Reply::Voice(text) = r.voice.settings_reply() else { panic!("a settings body") };
    assert!(text.contains("speed 125 config\n") && text.contains("voice 0 config\n"), "{text}");
    assert_eq!(r.voice.set(&VoiceSet::Reset), Reply::Done, "nothing to remove is not an error");
}

#[test]
fn reset_clears_a_stale_voice_too() {
    let mut r = rig("reset-stale", VOICES);
    state_file::save_voice(&r.dir.join("state"), "voice=Gone\n").unwrap();
    r.voice = VoiceApp::in_dirs(&r.voice.config.clone(), r.dir.clone(), r.dir.join("state"));
    assert!(r.voice.held.stale);
    r.voice.set(&VoiceSet::Reset);
    assert!(!r.file().exists() && !r.voice.held.stale);
}

#[test]
fn the_settings_say_what_is_held() {
    let mut r = rig("settings", VOICES);
    r.voice.set(&VoiceSet::Speed(200));
    let Reply::Voice(text) = r.voice.settings_reply() else { panic!("a settings body") };
    let VoiceBody::On(s) = wire::voice::decode(&text).unwrap() else { panic!("on") };
    assert_eq!((s.speed, s.speed_saved), (200, true));
    assert_eq!(s.voices, ["Alpha", "Beta"]);
    let off = rig("settings-off", "");
    assert_eq!(off.voice.settings_reply(), Reply::Voice("reads no\n".into()));
}

#[test]
fn a_failed_save_is_a_refusal_free_no_op_on_the_held_state() {
    // The state folder is a file: the write fails, the choice still holds for this run.
    let mut r = rig("unwritable", VOICES);
    std::fs::write(r.dir.join("state"), "x").unwrap();
    assert_eq!(r.voice.set(&VoiceSet::Speed(150)), Reply::Done);
    assert_eq!(r.voice.held.speed, Some(Speed(150)));
}
