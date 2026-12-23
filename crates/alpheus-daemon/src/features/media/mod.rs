//! The media module's model: the MPRIS players, which one is active, and what the bar and the popup show.
//!
//! Bounded, so that a hostile player cannot grow memory: at most 16 players, strings cleaned and cut
//! at 256 characters, at most 8 artists.
//!
//! Never:
//! - name D-Bus: `session_bus/codec/mod.rs` turns what a player sends into this file's `Value`;
//! - read the clock: the caller passes `now` as an `Instant`, so a test can choose any time;
//! - start a thread or a process, or write anything: the module never writes a player's volume,
//!   never seeks, and never raises or launches a player.
//!
//! See: docs/features/media.md, and docs/decisions.md
//! ("The active media player is the pinned one, else the best status", "One connection owning two
//! MPRIS names keeps the first", "The media popup computes the position, and reads it only while
//! open", "A player is labelled by its identity, else by its name", "A paused player's module is
//! fully dim", "Media titles are cut by display width, never inside a cluster").

use alpheus_bar::grid::char_width;
use std::time::Instant;
use unicode_normalization::UnicodeNormalization;

pub use alpheus_session_bus::session_bus::codec::Value;
use alpheus_session_bus::session_bus::mpris::players::track::clean_text;
pub use alpheus_session_bus::session_bus::mpris::players::track::{MAX_ARTISTS, MAX_RATE, Track};
pub use alpheus_session_bus::session_bus::mpris::players::{
    Applied, Caps, MAX_PLAYERS, MPRIS_PREFIX, Need, Player, Players, PositionSync, Status,
};
pub use alpheus_vocab::vocab::{Control, MediaView};

/// Zero-width joiner: it glues the characters on either side of it into one emoji, so a cut may
/// never fall next to it.
const ZWJ: char = '\u{200d}';

/// The bar's view of the active player; None when there is none (the module takes no cell).
pub fn view(players: &Players, title_max: u16) -> Option<MediaView> {
    // `?` after a call that gives None ends the function with None: no active player, no view.
    let p = players.active()?;
    let title = display_title(&p.track, p.identity.as_deref(), &p.bus_name);
    Some(MediaView { playing: p.status == Status::Playing, title: truncate_title(&title, title_max) })
}

/// The title, else the last path segment of the url (percent-decoded), else the player's name.
pub fn display_title(track: &Track, identity: Option<&str>, bus_name: &str) -> String {
    if let Some(title) = &track.title {
        return title.clone();
    }
    if let Some(url) = track.url.as_deref()
        && let Some(tail) = url_tail(url)
    {
        return tail;
    }
    player_name(identity, bus_name)
}

/// A player's label (the popup's list, the title's last fallback): its `Identity`, else the first
/// label after the MPRIS prefix ("vlc" for org.mpris.MediaPlayer2.vlc.instance4242). See
/// docs/decisions.md, "A player is labelled by its identity, else by its name".
pub fn player_name(identity: Option<&str>, bus_name: &str) -> String {
    if let Some(name) = identity
        && !name.is_empty()
    {
        return name.to_string();
    }
    let own = match bus_name.strip_prefix(MPRIS_PREFIX) {
        Some(rest) => rest,
        None => bus_name,
    };
    // `split('.')` always gives a first part (the whole text when it holds no dot).
    match own.split('.').next() {
        Some(first) => first.to_string(),
        None => own.to_string(),
    }
}

/// `s` cut to `max` cells, ending with "…" when cut: by display width (as `Grid::write` counts it),
/// never inside a cluster (a combining mark, a variation selector or a skin tone after its base, a
/// ZWJ sequence, a flag's two regional indicators). The text is first put in NFC form (composed
/// characters), as `Grid::write` does. The cut counts width the way the grid does and splits no
/// cluster; see
/// docs/decisions.md, "Media titles are cut by display width, never inside a cluster".
pub fn truncate_title(s: &str, max: u16) -> String {
    let chars: Vec<char> = s.nfc().collect();
    // Display width of a run of characters; `saturating_add` stops at the largest `u16` instead of
    // wrapping round.
    let width = |cs: &[char]| cs.iter().map(|c| char_width(*c)).fold(0u16, u16::saturating_add);
    if width(&chars) <= max {
        return chars.into_iter().collect();
    }
    // One cell is kept for the `…`; with `max` 0 there is no room for anything.
    let Some(budget) = max.checked_sub(1) else { return String::new() };
    let mut out = String::new();
    let mut used = 0u16;
    for cluster in clusters(&chars) {
        let w = width(cluster);
        if used.saturating_add(w) > budget {
            break;
        }
        out.extend(cluster);
        used += w;
    }
    out.push('…');
    out
}

/// `chars` in clusters: a char joins the one before it when it takes no cell (combining marks,
/// variation selectors, ZWJ, tags), is a skin tone modifier, follows a ZWJ, or is the second
/// regional indicator of a flag.
fn clusters(chars: &[char]) -> Vec<&[char]> {
    let mut out = Vec::new();
    // `start`: where the cluster being read begins. `regional`: how many regional indicators it holds.
    let (mut start, mut regional) = (0, 0usize);
    let mut prev: Option<char> = None;
    for (i, &c) in chars.iter().enumerate() {
        let joins = prev == Some(ZWJ) || extends(c) || (is_regional(c) && regional == 1);
        if i > 0 && !joins {
            if let Some(cluster) = chars.get(start..i) {
                out.push(cluster);
            }
            start = i;
            regional = 0;
        }
        if is_regional(c) {
            regional += 1;
        }
        prev = Some(c);
    }
    // The last cluster (none for an empty text).
    if let Some(cluster) = chars.get(start..)
        && !cluster.is_empty()
    {
        out.push(cluster);
    }
    out
}

/// Whether `c` joins the character before it into one cluster: it takes no cell, or it is a skin
/// tone modifier (U+1F3FB to U+1F3FF).
fn extends(c: char) -> bool {
    char_width(c) == 0 || matches!(c, '\u{1f3fb}'..='\u{1f3ff}')
}

/// Whether `c` is a regional indicator letter: two of them in a row make a flag.
fn is_regional(c: char) -> bool {
    matches!(c, '\u{1f1e6}'..='\u{1f1ff}')
}

/// Where the track is now: the last position read, plus the time since × Rate
/// while Playing, clamped to [0, length]. None when the position or the length is unknown. MPRIS
/// does not signal the position, so it is computed; see docs/decisions.md, "The media popup
/// computes the position, and reads it only while open".
pub fn position_now(p: &Player, now: Instant) -> Option<u64> {
    let (Some(sync), Some(length)) = (p.position, p.track.length_us) else { return None };
    let advanced = if p.status == Status::Playing {
        // Saturating: f64 → u64 clamps, and a NaN (never stored: `rate` refuses it) is 0.
        // `saturating_duration_since` is zero when `now` is before the sync (a clock behind it).
        (now.saturating_duration_since(sync.at).as_secs_f64() * 1e6 * p.rate) as u64
    } else {
        0
    };
    Some(sync.us.saturating_add(advanced).min(length))
}

/// "m:ss", "h:mm:ss" from one hour. Microseconds in, whole seconds shown (rounded down).
pub fn clock(us: u64) -> String {
    let s = us / 1_000_000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    // `{m:02}` pads to two digits.
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The last path segment of a url, its query and fragment dropped, percent-decoded and cleaned;
/// None when nothing is left. Only the path counts, never the scheme nor the host ("file:///",
/// "https://host/" have none).
fn url_tail(url: &str) -> Option<String> {
    // Everything from the first `?` or `#` on is dropped (`split` always gives a first part).
    let url = match url.split(['?', '#']).next() {
        Some(before) => before,
        None => url,
    };
    let path = match url.split_once("://") {
        // After the scheme, the path starts at the first `/` (none: the url has no path).
        Some((_, rest)) => match rest.find('/') {
            Some(i) => &rest[i..],
            None => "",
        },
        None => url,
    };
    // The last segment, ignoring slashes at the end; `?` gives None if there were none.
    let tail = path.trim_end_matches('/').rsplit('/').next()?;
    clean_text(&percent_decode(tail))
}

/// `%XX` escapes decoded (invalid UTF-8 replaced); a lone or malformed `%` stays as it is.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        match (b, hex_digit_at(bytes, i + 1), hex_digit_at(bytes, i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            _ => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The value of the hexadecimal digit at `bytes[at]`; None past the end or for another character.
fn hex_digit_at(bytes: &[u8], at: usize) -> Option<u32> {
    match bytes.get(at) {
        Some(byte) => char::from(*byte).to_digit(16),
        None => None,
    }
}

pub mod app;
mod media_app;
pub mod popup;

pub(crate) use media_app::MediaApp;
pub use popup::{MediaAction, MediaPopup};

#[cfg(test)]
mod tests;
