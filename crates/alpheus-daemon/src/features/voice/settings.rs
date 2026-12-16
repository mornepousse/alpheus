//! What the control center's Voice page chose, as the state file keeps it: the saved speed and
//! voice, parsed, printed and ranked against `[voice]`.
//!
//! Never: read a file, log, or panic. The bytes come from `state_file`, the lines are said by
//! `app`; this file is pure text and numbers. A voice is kept by name between the read and
//! `Held::from`, which turns it into an index; no string is kept after that.
//!
//! See: docs/features/voice.md.

use super::{Feed, Speed, SpeedAt, VoiceConfig};
use alpheus_common::launcher_ipc::VoiceSet;
use alpheus_common::wire::voice::{FeedKind, SpeedPlace, VoiceBody, VoiceFrom, VoicePick, VoiceSettings, name_ok, speed_ok};
use std::path::Path;

/// What the state file says: each value only when its line was well formed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    pub speed: Option<Speed>,
    pub voice: Option<String>,
}

/// The state file's lines: `speed=150`, `voice=Alpha`. An unknown key, a line without `=`, a speed
/// outside 50..=300 or not a multiple of 5, a name that is not one or not UTF-8: that value unset.
pub fn parse(bytes: &[u8]) -> Saved {
    let mut saved = Saved::default();
    for line in bytes.split(|b| *b == b'\n') {
        let Some(at) = line.iter().position(|b| *b == b'=') else { continue };
        let (key, value) = (&line[..at], &line[at + 1..]);
        let Ok(value) = std::str::from_utf8(value) else { continue };
        match key {
            b"speed" => saved.speed = value.parse::<u16>().ok().filter(|n| speed_ok(*n)).map(Speed),
            b"voice" => saved.voice = name_ok(value).then(|| value.to_string()),
            _ => {}
        }
    }
    saved
}

/// The file's text for what is held: a line per value that is set.
pub fn print(speed: Option<Speed>, voice: Option<&str>) -> String {
    let mut text = String::new();
    if let Some(s) = speed {
        text.push_str(&format!("speed={}\n", s.0));
    }
    if let Some(v) = voice {
        text.push_str(&format!("voice={v}\n"));
    }
    text
}

/// What is held for the next reading: the saved speed, the saved voice as an index of `voices`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub speed: Option<Speed>,
    pub voice: Option<u8>,
    /// A voice was saved that `voices` no longer offers: the first is used, the file is kept.
    pub stale: bool,
}

impl Held {
    /// `saved` ranked against `config`: a name offered is its index, one not offered is `stale`.
    pub fn from(saved: &Saved, config: &VoiceConfig) -> Held {
        let found = saved.voice.as_deref().and_then(|name| config.voices.iter().position(|v| v.name == name));
        Held {
            speed: saved.speed,
            voice: found.and_then(|i| u8::try_from(i).ok()),
            stale: saved.voice.is_some() && found.is_none() && !config.voices.is_empty(),
        }
    }

    /// The speed in effect: the saved one, else `[voice] speed`.
    pub fn speed(&self, config: &VoiceConfig) -> Speed {
        self.speed.unwrap_or(config.speed)
    }

    /// The voice in effect: the saved one, else the first; none without `voices`.
    pub fn voice(&self, config: &VoiceConfig) -> Option<u8> {
        (!config.voices.is_empty()).then(|| self.voice.unwrap_or(0))
    }
}

/// What a `voice-set` asks of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The value held already: nothing to write.
    Nothing,
    /// The held values are to be written.
    Write,
    /// The file is to go.
    Remove,
}

/// `to` applied to `held`, or the refusal's exact words. Pure: the caller writes what `Change` says.
pub fn set(held: &mut Held, config: &VoiceConfig, to: &VoiceSet) -> Result<Change, &'static str> {
    if !config.reads() {
        return Err("read aloud is off: [voice] tts is not set");
    }
    match to {
        VoiceSet::Speed(_) if config.speed_at() == SpeedAt::Nowhere => {
            Err("the reading speed is fixed: no {speed} in [voice] tts or player")
        }
        VoiceSet::Speed(n) if !speed_ok(*n) => Err("speed 50 to 300 by 5"),
        VoiceSet::Speed(n) => Ok(change(held, |h| h.speed = Some(Speed(*n)), |h| h.speed == Some(Speed(*n)))),
        VoiceSet::Voice(name) => {
            let index = config.voices.iter().position(|v| v.name == *name).and_then(|i| u8::try_from(i).ok()).ok_or("no such voice")?;
            Ok(change(held, |h| h.voice = Some(index), |h| h.voice == Some(index)))
        }
        VoiceSet::Reset => {
            *held = Held::default();
            Ok(Change::Remove)
        }
    }
}

/// `apply` on `held` unless `already` says it holds the value; a write forgets a stale voice (the
/// file no longer names it).
fn change(held: &mut Held, apply: impl FnOnce(&mut Held), already: impl FnOnce(&Held) -> bool) -> Change {
    if already(held) {
        return Change::Nothing;
    }
    apply(held);
    held.stale = false;
    Change::Write
}

/// A speed the pill reached, as the file keeps it: to the nearest 5 (a configured 1.33 steps to
/// 1.58), within 50 to 300.
pub fn saveable(speed: Speed) -> Speed {
    Speed(((speed.0 + 2) / 5 * 5).clamp(50, 300))
}

/// What `voice-settings` answers. A speed from `[voice] speed` is shown to the nearest 5, as the
/// page steps by 5; the engine still gets the configured one.
pub fn body(config: &VoiceConfig, held: &Held, lexicon: Option<&Path>) -> VoiceBody {
    if !config.reads() {
        return VoiceBody::Off;
    }
    let voice = (!config.voices.is_empty()).then_some(match (held.voice, held.stale) {
        (Some(index), _) => VoicePick { index, from: VoiceFrom::Saved },
        (None, true) => VoicePick { index: 0, from: VoiceFrom::Stale },
        (None, false) => VoicePick { index: 0, from: VoiceFrom::Config },
    });
    VoiceBody::On(VoiceSettings {
        feed: if config.feed() == Feed::Lines { FeedKind::Lines } else { FeedKind::Run },
        speed: saveable(held.speed(config)).0,
        speed_saved: held.speed.is_some(),
        speed_at: match config.speed_at() {
            SpeedAt::Engine => SpeedPlace::Engine,
            SpeedAt::Player => SpeedPlace::Player,
            SpeedAt::Nowhere => SpeedPlace::Nowhere,
        },
        voice,
        lexicon: lexicon.map(|p| p.to_string_lossy().into_owned()),
        voices: config.voices.iter().map(|v| v.name.clone()).collect(),
    })
}

#[cfg(test)]
mod tests;
