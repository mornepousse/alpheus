//! The `voice` reply's body. Text: `reads no` and nothing else, or `reads yes`, `feed lines|run`,
//! `speed <n> saved|config`, `speed-at engine|player|nowhere`, `voice <i> saved|config|stale`
//! (absent with no voices), `lexicon <path>` (absent when unset) and, last, `voices <n>` then the
//! `n` names, one a line. The engine's values (`[voice] voices`' `value`) never cross.

use super::{Fields, Lines, MAX_LINE, number, word};
use crate::launcher_ipc::MAX_VOICE_NAME;

/// The most voices a configuration offers, and a body names.
pub const MAX_VOICES: usize = 32;
pub const SPEED_MIN: u16 = 50;
pub const SPEED_MAX: u16 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedKind {
    /// The engine takes a line at a time.
    Lines,
    /// The engine takes the whole text and runs once.
    Run,
}

/// Where the speed is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedPlace {
    Engine,
    Player,
    /// Fixed: neither speed counts.
    Nowhere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceFrom {
    /// The page's saved choice.
    Saved,
    /// The configuration's first voice.
    Config,
    /// The saved voice is no longer offered: the first is used.
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoicePick {
    pub index: u8,
    pub from: VoiceFrom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceSettings {
    pub feed: FeedKind,
    pub speed: u16,
    /// The speed is the page's saved one (else `[voice] speed`).
    pub speed_saved: bool,
    pub speed_at: SpeedPlace,
    pub voice: Option<VoicePick>,
    /// The pronunciation file, when `[voice] lexicon` is set.
    pub lexicon: Option<String>,
    pub voices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceBody {
    /// `[voice] tts` is unset.
    Off,
    On(VoiceSettings),
}

const KEYS: [&str; 7] = ["reads", "feed", "speed", "speed-at", "voice", "lexicon", "voices"];

/// A voice name: 1 to `MAX_VOICE_NAME` bytes, no control character (so it cannot add a line or a
/// field to a body).
pub fn name_ok(name: &str) -> bool {
    (1..=MAX_VOICE_NAME).contains(&name.len()) && !name.chars().any(char::is_control)
}

/// A speed in the engine's unit: 50 to 300, a multiple of 5.
pub fn speed_ok(speed: u16) -> bool {
    (SPEED_MIN..=SPEED_MAX).contains(&speed) && speed.is_multiple_of(5)
}

/// Refuses a body that `decode` would refuse: a bad name, speed, index or lexicon.
pub fn encode(x: &VoiceBody) -> Result<String, String> {
    let VoiceBody::On(v) = x else { return Ok("reads no\n".into()) };
    check(v)?;
    let mut out = format!("reads yes\nfeed {}\n", word(v.feed == FeedKind::Lines, "lines", "run"));
    out.push_str(&format!("speed {} {}\n", v.speed, word(v.speed_saved, "saved", "config")));
    let at = match v.speed_at {
        SpeedPlace::Engine => "engine",
        SpeedPlace::Player => "player",
        SpeedPlace::Nowhere => "nowhere",
    };
    out.push_str(&format!("speed-at {at}\n"));
    if let Some(p) = v.voice {
        let from = match p.from {
            VoiceFrom::Saved => "saved",
            VoiceFrom::Config => "config",
            VoiceFrom::Stale => "stale",
        };
        out.push_str(&format!("voice {} {from}\n", p.index));
    }
    if let Some(path) = &v.lexicon {
        out.push_str(&format!("lexicon {path}\n"));
    }
    out.push_str(&format!("voices {}\n", v.voices.len()));
    for name in &v.voices {
        out.push_str(name);
        out.push('\n');
    }
    Ok(out)
}

fn check(v: &VoiceSettings) -> Result<(), String> {
    if !speed_ok(v.speed) {
        return Err("speed out of range".into());
    }
    if v.voices.len() > MAX_VOICES || !v.voices.iter().all(|n| name_ok(n)) {
        return Err("bad voice names".into());
    }
    match v.voice {
        Some(p) if usize::from(p.index) >= v.voices.len() => return Err("voice index out of range".into()),
        None if !v.voices.is_empty() => return Err("a voice is missing".into()),
        _ => {}
    }
    if v.lexicon.as_ref().is_some_and(|p| p.is_empty() || p.len() > MAX_LINE - 16 || p.chars().any(char::is_control)) {
        return Err("bad lexicon path".into());
    }
    Ok(())
}

pub fn decode(body: &str) -> Result<VoiceBody, String> {
    let mut fields = Fields::new(Lines::new(body)?, &KEYS);
    match fields.field()? {
        Some((0, "no")) => return fields.lines.end().map(|()| VoiceBody::Off),
        Some((0, "yes")) => {}
        _ => return Err("reads comes first, yes or no".into()),
    }
    let (mut feed, mut speed, mut speed_at, mut voice, mut lexicon, mut voices) = (None, None, None, None, None, None);
    while let Some((at, v)) = fields.field()? {
        match at {
            1 => feed = Some(feed_kind(v)?),
            2 => speed = Some(speed_field(v)?),
            3 => speed_at = Some(speed_place(v)?),
            4 => voice = Some(pick(v)?),
            5 => lexicon = Some(v.to_string()),
            6 => {
                // The names are the last lines: nothing follows them.
                let n = number(v, MAX_VOICES as u32)? as usize;
                let mut names = Vec::with_capacity(n);
                for _ in 0..n {
                    names.push(fields.lines.need("a voice name")?.to_string());
                }
                fields.lines.end()?;
                voices = Some(names);
            }
            _ => return Err("reads twice".into()),
        }
    }
    let (Some(feed), Some((speed, speed_saved)), Some(speed_at), Some(voices)) = (feed, speed, speed_at, voices) else {
        return Err("a voice field is missing".into());
    };
    let settings = VoiceSettings { feed, speed, speed_saved, speed_at, voice, lexicon, voices };
    check(&settings)?;
    Ok(VoiceBody::On(settings))
}

fn feed_kind(v: &str) -> Result<FeedKind, String> {
    match v {
        "lines" => Ok(FeedKind::Lines),
        "run" => Ok(FeedKind::Run),
        _ => Err("unknown feed".into()),
    }
}

fn speed_field(v: &str) -> Result<(u16, bool), String> {
    let (n, from) = v.split_once(' ').ok_or("speed needs its origin")?;
    let saved = match from {
        "saved" => true,
        "config" => false,
        _ => return Err("unknown speed origin".into()),
    };
    Ok((number(n, u32::from(SPEED_MAX))? as u16, saved))
}

fn speed_place(v: &str) -> Result<SpeedPlace, String> {
    match v {
        "engine" => Ok(SpeedPlace::Engine),
        "player" => Ok(SpeedPlace::Player),
        "nowhere" => Ok(SpeedPlace::Nowhere),
        _ => Err("unknown speed place".into()),
    }
}

fn pick(v: &str) -> Result<VoicePick, String> {
    let (i, from) = v.split_once(' ').ok_or("voice needs its origin")?;
    let from = match from {
        "saved" => VoiceFrom::Saved,
        "config" => VoiceFrom::Config,
        "stale" => VoiceFrom::Stale,
        _ => return Err("unknown voice origin".into()),
    };
    Ok(VoicePick { index: number(i, MAX_VOICES as u32)? as u8, from })
}

#[cfg(test)]
mod tests;
