//! `[voice]`, with its checks: the engines' argv templates, the starting speed, the lexicon, the cap.

use crate::config::check_placeholders;
use alpheus_common::launcher_ipc::MAX_VOICE_NAME;
use alpheus_common::wire::voice::{MAX_VOICES, name_ok};
use serde::{Deserialize, Deserializer};
use std::ffi::OsStr;

/// A speed in hundredths (`150` is ×1.5), 50 to 300 once checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed(pub u16);

impl Speed {
    /// One step of ±0.25, clamped to 0.5..=3.0.
    pub fn step(self, faster: bool) -> Speed {
        let n = if faster { self.0.saturating_add(25) } else { self.0.saturating_sub(25) };
        Speed(n.clamp(50, 300))
    }

    /// The decimal written for `{speed}`: `1.5`, `1.25`, `1.0`.
    pub fn text(self) -> String {
        let (whole, hundredths) = (self.0 / 100, self.0 % 100);
        match hundredths {
            0 => format!("{whole}.0"),
            h if h % 10 == 0 => format!("{whole}.{}", h / 10),
            h => format!("{whole}.{h:02}"),
        }
    }
}

/// Read as a float; bounds are `VoiceConfig::checked`'s, so a wrong value names its key.
impl<'de> Deserialize<'de> for Speed {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Speed, D::Error> {
        let f = f64::deserialize(d)?;
        Ok(Speed((f * 100.0).round().clamp(0.0, f64::from(u16::MAX)) as u16))
    }
}

/// Where `{speed}` is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedAt {
    Engine,
    Player,
    Nowhere,
}

/// How the engine is run: one run per sentence (`{out}`), or one engine per reading fed a sentence
/// a line at a time (`{dir}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    PerSentence,
    Lines,
}

/// The longest `value` of a `[voice] voices` entry, in bytes.
const MAX_VOICE_VALUE: usize = 4096;
/// The longest `[voice] sample`, in bytes.
const MAX_SAMPLE: usize = 512;

/// One voice the engine offers: the name the page shows and the value `{voice}` is replaced by.
/// The value never leaves the daemon (not on the socket, not in a log).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceEntry {
    pub name: String,
    pub value: String,
}

/// The value of `{voice}`, whole: built only by `VoiceConfig::voice_arg` from an entry, so no text of a
/// reading, a request or a state file can reach an argv through it (`tests/guardrails_voice.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceArg(String);

impl VoiceArg {
    pub(crate) fn as_os(&self) -> &OsStr {
        OsStr::new(&self.0)
    }

    #[cfg(test)]
    pub(crate) fn for_test(value: &str) -> VoiceArg {
        VoiceArg(value.to_string())
    }
}

/// `[voice]`: both halves are off while their engine's argv is absent (`docs/configuration.md`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceConfig {
    /// Exactly one of `{out}` (a run per sentence, the sentence on standard input) and `{dir}` (one
    /// engine per reading: a sentence per line on its input, a WAV path per line on its output),
    /// once; `{speed}` at most once, never with `{dir}`; empty: no read aloud.
    pub tts: Vec<String>,
    /// `{file}` once, `{speed}` at most once; `{speed}` in `tts` or here, never both.
    pub player: Vec<String>,
    /// The starting speed, 0.5 to 3.0.
    pub speed: Speed,
    /// Absolute or `~/…`; empty: no lexicon.
    pub lexicon: String,
    /// `{file}` once; its standard output is the text; empty: no dictation.
    pub stt: Vec<String>,
    /// `{out}` once; stopped by SIGINT to its group.
    pub record: Vec<String>,
    /// No placeholder; the text on standard input; empty: always copy.
    #[serde(rename = "type")]
    pub typer: Vec<String>,
    /// A recording is stopped there, 5 to 300.
    pub max_seconds: u32,
    /// The voices the engine offers, at most 32; `{voice}` goes once in `tts`. Empty: the engine runs
    /// as written and the control center shows no Voice row.
    pub voices: Vec<VoiceEntry>,
    /// The sentence `alpheus-launch --read sample` reads, 1 to 512 bytes.
    pub sample: String,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect();
        VoiceConfig {
            tts: Vec::new(),
            player: argv(&["pw-play", "{file}"]),
            speed: Speed(100),
            lexicon: String::new(),
            stt: Vec::new(),
            record: argv(&["pw-record", "--rate", "16000", "--channels", "1", "{out}"]),
            typer: argv(&["wtype", "-"]),
            max_seconds: 60,
            voices: Vec::new(),
            sample: "This is how alpheus reads to you.".into(),
        }
    }
}

impl VoiceConfig {
    /// Read aloud is on.
    pub fn reads(&self) -> bool {
        !self.tts.is_empty()
    }

    /// Dictation is on.
    pub fn dictates(&self) -> bool {
        !self.stt.is_empty()
    }

    /// How the engine is run: `Lines` when `tts` holds `{dir}`.
    pub fn feed(&self) -> Feed {
        if self.tts.iter().any(|a| a == "{dir}") { Feed::Lines } else { Feed::PerSentence }
    }

    /// Where `{speed}` is written, if anywhere.
    pub fn speed_at(&self) -> SpeedAt {
        let has = |c: &[String]| c.iter().any(|a| a == "{speed}");
        if has(&self.tts) {
            SpeedAt::Engine
        } else if has(&self.player) {
            SpeedAt::Player
        } else {
            SpeedAt::Nowhere
        }
    }

    /// The `{voice}` argument of voice `index`, if there is one.
    pub fn voice_arg(&self, index: u8) -> Option<VoiceArg> {
        self.voices.get(usize::from(index)).map(|v| VoiceArg(v.value.clone()))
    }

    /// The hard errors of the voice list and the sample; each names its key, never a value.
    fn check_voices(&self) -> Result<(), String> {
        let in_tts = self.tts.iter().any(|a| a == "{voice}");
        match (in_tts, self.voices.is_empty()) {
            (true, true) => return Err("voice.voices: \"{voice}\" in voice.tts needs voices".into()),
            (false, false) => return Err("voice.voices: set without \"{voice}\" in voice.tts".into()),
            _ => {}
        }
        if self.voices.len() > MAX_VOICES {
            return Err(format!("voice.voices: at most {MAX_VOICES}"));
        }
        for (i, v) in self.voices.iter().enumerate() {
            if !name_ok(&v.name) {
                return Err(format!("voice.voices: a name must be 1 to {MAX_VOICE_NAME} bytes, no control character"));
            }
            if v.value.is_empty() || v.value.len() > MAX_VOICE_VALUE || v.value.contains('\0') {
                return Err(format!("voice.voices: a value must be 1 to {MAX_VOICE_VALUE} bytes, no NUL"));
            }
            if self.voices[..i].iter().any(|w| w.name == v.name) {
                return Err("voice.voices: a name is given twice".into());
            }
        }
        if self.sample.is_empty() || self.sample.len() > MAX_SAMPLE || self.sample.contains('\0') {
            return Err(format!("voice.sample: 1 to {MAX_SAMPLE} bytes, no NUL"));
        }
        Ok(())
    }

    /// The hard errors of the table; each names its key, never a value.
    pub fn checked(self) -> Result<VoiceConfig, String> {
        let commands = [
            ("voice.tts", &self.tts),
            ("voice.player", &self.player),
            ("voice.stt", &self.stt),
            ("voice.record", &self.record),
            ("voice.type", &self.typer),
        ];
        for (key, command) in commands {
            if command.first().is_some_and(|p| p.trim().is_empty()) {
                return Err(format!("{key}: the program is blank"));
            }
            if command.iter().any(|a| a.contains('\0')) {
                return Err(format!("{key}: an argument holds a NUL"));
            }
        }
        for (key, command, on, why) in
            [("voice.player", &self.player, self.reads(), "read aloud"), ("voice.record", &self.record, self.dictates(), "dictation")]
        {
            if on && command.is_empty() {
                return Err(format!("{key}: must not be empty while {why} is on"));
            }
        }
        let rules = [
            ("voice.tts", &self.tts, [("{out}", 0, 1), ("{dir}", 0, 1), ("{file}", 0, 0), ("{speed}", 0, 1), ("{voice}", 0, 1)]),
            ("voice.player", &self.player, [("{file}", 1, 1), ("{out}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 1), ("{voice}", 0, 0)]),
            ("voice.stt", &self.stt, [("{file}", 1, 1), ("{out}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 0), ("{voice}", 0, 0)]),
            ("voice.record", &self.record, [("{out}", 1, 1), ("{file}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 0), ("{voice}", 0, 0)]),
            ("voice.type", &self.typer, [("{file}", 0, 0), ("{out}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 0), ("{voice}", 0, 0)]),
        ];
        for (key, command, placeholders) in rules {
            check_placeholders(key, command, &placeholders)?;
        }
        let count = |c: &[String], p: &str| c.iter().filter(|a| *a == p).count();
        if self.reads() && count(&self.tts, "{out}") + count(&self.tts, "{dir}") != 1 {
            return Err("voice.tts: \"{out}\" or \"{dir}\" must be there, exactly once".into());
        }
        let has = |c: &[String]| c.iter().any(|a| a == "{speed}");
        if self.feed() == Feed::Lines && has(&self.tts) {
            return Err("voice.tts: \"{speed}\" goes in voice.player when tts takes \"{dir}\"".into());
        }
        if has(&self.tts) && has(&self.player) {
            return Err("voice.tts and voice.player: \"{speed}\" in one of them only".into());
        }
        if !(50..=300).contains(&self.speed.0) {
            return Err("voice.speed: 0.5 to 3.0".into());
        }
        if !(5..=300).contains(&self.max_seconds) {
            return Err("voice.max_seconds: 5 to 300".into());
        }
        let l = &self.lexicon;
        if !l.is_empty() && (!(l.starts_with('/') || l.starts_with("~/")) || l.contains('\0')) {
            return Err("voice.lexicon: must be an absolute path (\"/…\" or \"~/…\")".into());
        }
        self.check_voices()?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests;
