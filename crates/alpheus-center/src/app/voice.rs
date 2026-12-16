//! The Voice tab's items: a reading speed, a voice among `[voice] voices`, a sample, the
//! pronunciation file and a reset, all asked of the daemon (`voice-settings`, `voice-set`,
//! `read sample`). The values of the voices never reach this side: the page holds names.
//!
//! The tab reads when it is shown and after each change, never on a period (`TabSpec::refresh` is
//! `None`). Off, with no daemon or with an older one, it has no item and says why.
//!
//! Never:
//! - run a tool or an engine: the worker asks the daemon;
//! - draw anything: `ui/voice.rs` does;
//! - log or keep a voice's argument (only names).
//!
//! See: docs/features/control-center.md (Voice), docs/features/voice.md.

use super::{App, Item, Loadable};
use alpheus_common::wire::voice::{SpeedPlace, VoiceBody, VoiceSettings};

/// A focusable row of the Voice tab, in drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceItem {
    /// The default speed (`-`/`+`, ←/→).
    Speed,
    /// The voice chooser (←/→ moves, Enter saves).
    Choice,
    /// Reads the sample.
    Try,
    /// Opens the pronunciation file in the editor.
    Edit,
    /// Back to the configuration's speed and first voice.
    Reset,
}

/// What the tab remembers between two reads: the voice the chooser stands on, when the person has
/// moved it. `None` follows the voice in effect.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VoiceTab {
    pub cursor: Option<usize>,
}

/// The settings of a reading that is on.
fn settings(app: &App) -> Option<&VoiceSettings> {
    match app.data.voice.ready()? {
        VoiceBody::On(s) => Some(s),
        VoiceBody::Off => None,
    }
}

/// The index of the voice the chooser shows: where the person moved it, else the voice in effect.
pub fn shown(app: &App) -> Option<usize> {
    let s = settings(app)?;
    let last = s.voices.len().checked_sub(1)?;
    let at = app.voice.cursor.or(s.voice.map(|p| usize::from(p.index)));
    Some(at.unwrap_or(0).min(last))
}

/// Whether the chooser stands on a voice other than the one in effect (Enter would change it).
pub fn moved(app: &App) -> bool {
    app.voice.cursor.is_some_and(|c| settings(app).and_then(|s| s.voice).is_none_or(|p| usize::from(p.index) != c))
}

/// The items of the tab: none while off, loading or failed; the speed unless it is fixed; the
/// chooser when the configuration lists voices; the sample and the reset always; the lexicon only
/// when it is set.
pub(super) fn items(data: &Loadable<VoiceBody>) -> Vec<Item> {
    let Some(VoiceBody::On(s)) = data.ready() else {
        return Vec::new();
    };
    let mut v = Vec::with_capacity(5);
    if s.speed_at != SpeedPlace::Nowhere {
        v.push(VoiceItem::Speed);
    }
    if !s.voices.is_empty() {
        v.push(VoiceItem::Choice);
    }
    v.push(VoiceItem::Try);
    if s.lexicon.is_some() {
        v.push(VoiceItem::Edit);
    }
    v.push(VoiceItem::Reset);
    v.into_iter().map(Item::Voice).collect()
}

#[cfg(test)]
mod tests;
