//! Voice: read aloud and dictation (`docs/configuration.md`). Both halves are switched on by the
//! presence of their engine's argv in `[voice]` and cost nothing while it is absent.

mod app;
mod argv;
mod config;
mod dictation;
mod files;
mod lexicon;
mod pill;
mod reader;
#[allow(dead_code)] // `print` and `body` are used by the next commit
mod settings;
mod split;
pub(crate) mod surface;

use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb};
pub(crate) use app::{Source, VoiceApp, read_text, request};
pub use config::{VoiceArg, VoiceConfig, VoiceEntry};
pub use files::remove_stale;
pub use lexicon::{Lexicon, LexiconError, load as load_lexicon};
use serde::{Deserialize, Deserializer};
pub use split::{MAX_PIECE, cut, sentences};
use std::time::{Duration, Instant};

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

/// What the read key does: start a reading, replace the one going with a newer selection, or stop it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAct {
    Start,
    Replace,
    Stop,
}

/// The read key: `reading_since` is the moment of the text the reading in progress came from (None:
/// no reading), `newest_selection` the newest selection held. A selection newer than the source
/// replaces the reading; else the key stops it.
pub fn on_read_key(reading_since: Option<Instant>, newest_selection: Option<Instant>) -> KeyAct {
    match (reading_since, newest_selection) {
        (None, _) => KeyAct::Start,
        (Some(since), Some(newest)) if newest > since => KeyAct::Replace,
        _ => KeyAct::Stop,
    }
}

/// What the pill says for a moment, in fixed words (never a text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    NothingToRead,
    NothingHeard,
    CopiedPasteIt,
    NothingToCopyWith,
}

impl Note {
    pub fn text(self) -> &'static str {
        match self {
            Note::NothingToRead => "nothing to read",
            Note::NothingHeard => "nothing heard",
            Note::CopiedPasteIt => "copied, paste it",
            Note::NothingToCopyWith => "nothing to copy with",
        }
    }

    /// How long the note stays.
    pub fn lasts(self) -> Duration {
        match self {
            Note::NothingToRead | Note::NothingHeard => Duration::from_secs(2),
            Note::CopiedPasteIt | Note::NothingToCopyWith => Duration::from_secs(3),
        }
    }
}

/// What a request asks, either half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Read(ReadVerb),
    Dictate(DictateVerb),
}

/// What decides whether a verb is accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub reads: bool,
    pub dictates: bool,
    /// A reading is in progress (a sentence awaited, playing or paused).
    pub reading: bool,
    /// Recording or transcribing (not the typing or the copy that follows).
    pub dictating: bool,
    pub speed_at: SpeedAt,
}

/// Whether `verb` is accepted in `s`, else the refusal's exact words (exit 2 for the client).
pub fn verdict(verb: Verb, s: &State) -> Result<(), &'static str> {
    match verb {
        Verb::Read(_) if !s.reads => Err("read aloud is off: [voice] tts is not set"),
        // The microphone would record the voice.
        Verb::Read(ReadVerb::Selection | ReadVerb::Area) if s.dictating => Err("dictation is running"),
        Verb::Read(ReadVerb::Selection | ReadVerb::Area) => Ok(()),
        Verb::Read(_) if !s.reading => Err("nothing is being read"),
        Verb::Read(ReadVerb::Faster | ReadVerb::Slower) if s.speed_at == SpeedAt::Nowhere => {
            Err("the reading speed is fixed: no {speed} in [voice] tts or player")
        }
        Verb::Dictate(_) if !s.dictates => Err("dictation is off: [voice] stt is not set"),
        Verb::Read(_) | Verb::Dictate(_) => Ok(()),
    }
}

/// The sentences of `text` ready for the engine: split, the lexicon applied, and any sentence that
/// outgrew the executor's one page (less its newline) cut again.
pub fn prepare(text: &str, lexicon: Option<&Lexicon>) -> Vec<String> {
    let page = alpheus_common::exec::MAX_INPUT - 1;
    sentences(text)
        .into_iter()
        .map(|s| lexicon.map_or(s.clone(), |l| l.apply(&s)))
        .flat_map(|s| if s.len() > page { cut(&s, MAX_PIECE) } else { vec![s] })
        .collect()
}

#[cfg(test)]
mod tests;
