//! `[voice]`, with its checks: the engines' argv templates, the starting speed, the lexicon, the cap.

use super::{Feed, Speed, SpeedAt};
use crate::config::check_placeholders;
use serde::Deserialize;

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
            ("voice.tts", &self.tts, [("{out}", 0, 1), ("{dir}", 0, 1), ("{file}", 0, 0), ("{speed}", 0, 1)]),
            ("voice.player", &self.player, [("{file}", 1, 1), ("{out}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 1)]),
            ("voice.stt", &self.stt, [("{file}", 1, 1), ("{out}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 0)]),
            ("voice.record", &self.record, [("{out}", 1, 1), ("{file}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 0)]),
            ("voice.type", &self.typer, [("{file}", 0, 0), ("{out}", 0, 0), ("{dir}", 0, 0), ("{speed}", 0, 0)]),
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
        Ok(self)
    }
}

#[cfg(test)]
mod tests;
