//! The Wi-Fi detail's row drawing and the helpers that read an SSID (signal steps, label, refusal).
//!
//! Never: write a byte of the password, run a command, panic. Same guardrails as `mod.rs`.

use super::*;
use std::ops::Range;
use std::path::Path;

/// The four bars of a network row, from the weakest step to the strongest.
pub(in crate::details) const BARS: [char; 4] = ['▂', '▄', '▆', '█'];
/// A saved network's tag.
pub(super) const SAVED_TAG: &str = "saved";

/// The connected network's tag when the program is there: a key (`s`) or a click shares it.
pub const SHARE_TAG: &str = "share";

/// What the Tools entry runs: the program alone, no argument; `Err` (said in the box) without it.
pub fn qr_argv(program: Option<&Path>) -> Result<Option<Vec<String>>, String> {
    program.and_then(Path::to_str).map(|p| Some(vec![p.into()])).ok_or_else(|| "not installed".into())
}

/// The widest tag sets the room every row keeps for its tag.
fn tag_room() -> u16 {
    [RUNNING_TAG, FAILED_TAG, SAVED_TAG, SHARE_TAG].into_iter().map(text_width).max().unwrap_or(0)
}

/// The column a tag starts at in a grid `end` cells wide.
fn tag_start(end: u16) -> u16 {
    end.saturating_sub(tag_room() + 1)
}

/// The columns of the `share` tag in a grid `end` cells wide (`network_row` writes a tag there).
pub fn tag_columns(end: u16) -> Range<u16> {
    let start = tag_start(end);
    start..start + text_width(SHARE_TAG)
}

/// 1 to 4 steps of signal: 0–24 %, 25–49 %, 50–74 %, 75–100 %.
pub fn steps(strength: u8) -> usize {
    1 + usize::from(strength >= 25) + usize::from(strength >= 50) + usize::from(strength >= 75)
}

/// "▂▄▆█", "▂▄▆_", "▂▄__", "▂___".
pub fn bars(strength: u8) -> String {
    (0..BARS.len()).map(|i| if i < steps(strength) { BARS[i] } else { '_' }).collect()
}

/// An SSID as shown: lossy UTF-8, cleaned like any text from outside.
pub fn label(ssid: &[u8]) -> String {
    text::clean(&String::from_utf8_lossy(ssid))
}

/// An SSID the detail cannot show: zeros only (a hidden network's), or nothing left once cleaned.
pub fn hidden(ssid: &[u8]) -> bool {
    ssid.iter().all(|b| *b == 0) || label(ssid).is_empty()
}

/// "● HomeNet-5G  ▂▄▆█ 🔒 saved": ● on the connected one in the accent,
/// the SSID cut to fit, then the signal, the lock for a secured one, and the tag. The signal and
/// the lock sit in one column on every row: the tag's room is the widest tag's, one cell from the
/// end. Selected: the band across the whole row.
pub(super) fn network_row(g: &mut Grid, n: &Network, tag: &str, tag_style: Style, selected: bool) {
    let end = g.width();
    let lock = if n.security.secured() { LOCK } else { ' ' };
    let signal = bars(n.strength);
    // "▂▄▆█ 🔒 " then the tag's room.
    let width = BARS.len() as u16 + 3 + tag_room();
    let label = truncate(&n.label, end.saturating_sub(width + 2).saturating_sub(3));
    let mark = if n.connected { '●' } else { ' ' };
    text_row(g, Some(mark), &label, "", Style::NORMAL, selected);
    let pick = |s: Style| if selected { Style::SELECTED } else { s };
    let x = g.write(end.saturating_sub(width + 1), end, &signal, pick(Style::NORMAL));
    let x = g.write(x, end, " ", pick(Style::NORMAL));
    let x = g.write(x, end, &lock.to_string(), pick(Style::NORMAL));
    if !tag.is_empty() {
        g.write(x, end, " ", pick(Style::NORMAL));
        g.write(tag_start(end), end, tag, pick(tag_style));
    }
}

/// "   Password  ••••••••": one dot per character, the end kept when longer
/// than the row; `too long` in warn after a character that did not fit. Never a byte of the secret.
pub(super) fn password_row(g: &mut Grid, f: &Field, selected: bool) {
    let end = g.width();
    text_row(g, Some(' '), "Password", "", Style::NORMAL, selected);
    let pick = |s: Style| if selected { Style::SELECTED } else { s };
    if f.overflow {
        g.write(PASSWORD_AT, end.saturating_sub(1), TOO_LONG, pick(Style::WARN));
    } else {
        let dots = list::tail(&"•".repeat(f.secret.chars()), end.saturating_sub(PASSWORD_AT + 1));
        g.write(PASSWORD_AT, end.saturating_sub(1), &dots, pick(Style::NORMAL));
    }
}

impl Wifi {
    /// The tag after a network's marks: `…` during its attempt, `failed` (warn) for `FAILED_SHOWN`
    /// after, `share` on the connected network when the QR program is there, else `saved` (dimmed) or nothing. See docs/decisions.md, "A row under connection reads
    /// `…`".
    pub(in crate::details) fn tag(&self, n: &Network) -> (&'static str, Style) {
        if self.attempt.as_ref().is_some_and(|a| a.ssid == n.ssid) {
            (RUNNING_TAG, Style::MUTED)
        } else if self.failed.as_ref().is_some_and(|(s, _)| *s == n.ssid) {
            (FAILED_TAG, Style::WARN)
        } else if self.share_of(n).is_some() {
            (SHARE_TAG, Style::MUTED)
        } else if n.saved.is_some() {
            (SAVED_TAG, Style::MUTED)
        } else {
            ("", Style::NORMAL)
        }
    }

    /// One detail line into `g` (`WIDTH + 2` wide, a pad cell each side).
    pub fn draw(&self, g: &mut Grid, line: Line, nets: &[Network], selected: bool) {
        match line {
            Line::WifiHeader => text_row(g, None, "‹ Wi-Fi", "", Style::NORMAL, false),
            Line::WifiNote(note) => note_row(g, note),
            Line::PortalLogin => text_row(g, Some(' '), "Log in…", "", Style::NORMAL, selected),
            Line::WifiMore => text_row(g, Some(' '), "More…", "", Style::NORMAL, selected),
            Line::Network(i) => {
                if let Some(n) = nets.get(i) {
                    let (tag, style) = self.tag(n);
                    network_row(g, n, tag, style, selected);
                }
            }
            Line::Password => {
                if let Some(f) = &self.field {
                    password_row(g, f, selected);
                }
            }
            _ => {}
        }
    }
}
