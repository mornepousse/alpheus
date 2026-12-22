//! What a player says about the track it plays, decoded from MPRIS `Metadata`: bounded and cleaned
//! at the door (every text through `text::clean`, a blank one absent, at most `MAX_ARTISTS` artists).
//! Plain wire data: no decision about what the bar shows.

use crate::session_bus::codec::Value;
use alpheus_base::text::clean;
use alpheus_base::width::char_width;

/// `xesam:artist` entries kept.
pub const MAX_ARTISTS: usize = 8;
/// The fastest playback rate believed; a faster one is clamped to it.
pub const MAX_RATE: f64 = 16.0;

/// What a player says about the track it plays. Every text is cleaned and capped, and a blank one
/// is `None` (or left out of `artists`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Track {
    pub title: Option<String>,
    pub artists: Vec<String>,
    pub url: Option<String>,
    /// None when unknown: absent, 0, negative or of an unexpected type (a stream).
    pub length_us: Option<u64>,
    pub id: Option<String>,
}

impl Track {
    /// An MPRIS `Metadata` map: `xesam:artist` as `as` or `s`,
    /// `mpris:length` as any integer or a float; every string cleaned and capped (`text::clean`), a
    /// blank one absent; unknown keys and unexpected types ignored (never an error).
    pub fn from_metadata(entries: &[(String, Value)]) -> Track {
        let mut t = Track::default();
        for (key, value) in entries {
            match key.as_str() {
                "xesam:title" => t.title = text(value),
                "xesam:artist" => t.artists = artists(value),
                "xesam:url" => t.url = text(value),
                "mpris:length" => t.length_us = length(value),
                "mpris:trackid" => t.id = text(value),
                _ => {}
            }
        }
        t
    }

    /// The artists joined with ", " (the popup's second row); "" with none.
    pub fn artist_line(&self) -> String {
        self.artists.join(", ")
    }
}

/// A string from a player, cleaned and capped, its blanks trimmed; None when nothing is left that
/// takes a cell (combining marks or zero-width characters alone draw nothing).
pub(crate) fn clean_text(s: &str) -> Option<String> {
    let cleaned = clean(s);
    let trimmed = cleaned.trim();
    if trimmed.chars().any(|c| char_width(c) > 0) { Some(trimmed.to_string()) } else { None }
}

/// A string value, cleaned; None for a value of another type or a blank one.
fn text(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => clean_text(s),
        _ => None,
    }
}

/// The artists of `xesam:artist`: one string, or a list of at most `MAX_ARTISTS` non-blank ones.
fn artists(v: &Value) -> Vec<String> {
    match v {
        Value::Str(s) => clean_text(s).into_iter().collect(),
        Value::StrList(list) => list.iter().filter_map(|s| clean_text(s)).take(MAX_ARTISTS).collect(),
        _ => Vec::new(),
    }
}

/// `mpris:length` in µs: any integer type (`Int`) or a float; negative, 0, NaN or anything else
/// is unknown.
fn length(v: &Value) -> Option<u64> {
    let us = match *v {
        Value::Int(i) => match u64::try_from(i) {
            Ok(us) => us,
            // A negative length.
            Err(_) => return None,
        },
        // `as u64` stops at the largest value for a float too big, and a float with decimals loses them.
        Value::Float(f) if f.is_finite() && f >= 0.0 => f as u64,
        _ => return None,
    };
    if us > 0 { Some(us) } else { None }
}

/// `Rate`, clamped to 0.0..=MAX_RATE; NaN, infinite or not a number: None (the old rate stays).
pub(super) fn rate(v: &Value) -> Option<f64> {
    let r = match *v {
        Value::Float(f) => f,
        Value::Int(i) => i as f64,
        _ => return None,
    };
    if r.is_finite() { Some(r.clamp(0.0, MAX_RATE)) } else { None }
}
