//! The Voice tab's items: a reading speed, a voice among `[voice] voices`, a sample, the
//! pronunciation file and a reset, all asked of the daemon (`voice-settings`, `voice-set`,
//! `read sample`). The values of the voices never reach this side: the page holds names.
//!
//! The tab reads when it is shown and after each change, never on a period (`TabSpec::refresh` is
//! `None`). Off, with no daemon or with an older one, it has no item and says why.
//!
//! Never:
//! - run a tool or an engine: the worker asks the daemon;
//! - draw anything: `ui/voice/mod.rs` does;
//! - log or keep a voice's argument (only names).
//!
//! See: docs/features/control-center.md (Voice), docs/features/voice.md.

use super::action::Tab;
use super::foreground::{Foreground, editor_argv};
use super::worker::Op;
use super::{App, Item, Loadable};
use alpheus_common::launcher_ipc::VoiceSet;
use alpheus_common::wire::voice::{SPEED_MAX, SPEED_MIN, SpeedPlace, VoiceBody, VoiceFrom, VoicePick, VoiceSettings};
use std::ffi::OsString;
use std::path::Path;
use std::time::Instant;

/// One step of the speed, in the engine's unit (a quarter of the normal speed).
const STEP: u16 = 25;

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

/// The same, to change what the page shows while a change is on its way.
fn settings_mut(app: &mut App) -> Option<&mut VoiceSettings> {
    match &mut app.data.voice {
        Loadable::Ready(VoiceBody::On(s)) => Some(s),
        _ => None,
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

/// `-`/`+` (or ←/→) on the speed: one step, shown at once and saved by the daemon. The step stops at
/// `SPEED_MIN` and `SPEED_MAX`; at an edge nothing is sent.
pub(super) fn adjust(app: &mut App, up: bool) {
    let Some(s) = settings_mut(app) else { return };
    if s.speed_at == SpeedPlace::Nowhere {
        return;
    }
    let to = if up { s.speed.saturating_add(STEP) } else { s.speed.saturating_sub(STEP) }.clamp(SPEED_MIN, SPEED_MAX);
    if to == s.speed {
        return;
    }
    s.speed = to;
    s.speed_saved = true;
    app.send_op(Op::VoiceSet(VoiceSet::Speed(to)));
}

/// ←/→ on the chooser: moves it one voice, stopping at both ends. Nothing is sent until Enter.
pub(super) fn choose(app: &mut App, right: bool) {
    let Some(at) = shown(app) else { return };
    let last = settings(app).map_or(0, |s| s.voices.len().saturating_sub(1));
    let to = if right { (at + 1).min(last) } else { at.saturating_sub(1) };
    app.voice.cursor = Some(to);
}

/// Enter on a row. The sample and the reset go to the daemon; the voice under the chooser is saved
/// by name (the one already saved is left alone, a stale or configured one is overwritten); the
/// lexicon opens in `$VISUAL`, else `$EDITOR`, in the window (`env` reads them), and without either
/// the status line says so.
pub(super) fn activate(app: &mut App, item: &VoiceItem, env: &dyn Fn(&str) -> Option<OsString>, now: Instant) {
    match item {
        VoiceItem::Speed => {}
        VoiceItem::Choice => save_choice(app),
        VoiceItem::Try => app.send_op(Op::VoiceSample),
        VoiceItem::Reset => app.send_op(Op::VoiceSet(VoiceSet::Reset)),
        VoiceItem::Edit => edit(app, env, now),
    }
}

fn save_choice(app: &mut App) {
    let Some(at) = shown(app) else { return };
    let moved = moved(app);
    let Some(s) = settings_mut(app) else { return };
    if !moved && s.voice.is_some_and(|p| p.from == VoiceFrom::Saved) {
        return;
    }
    let Some(name) = s.voices.get(at).cloned() else { return };
    s.voice = Some(VoicePick { index: at as u8, from: VoiceFrom::Saved });
    app.voice.cursor = None;
    app.send_op(Op::VoiceSet(VoiceSet::Voice(name)));
}

fn edit(app: &mut App, env: &dyn Fn(&str) -> Option<OsString>, now: Instant) {
    let Some(path) = settings(app).and_then(|s| s.lexicon.clone()) else { return };
    match editor_argv(env("VISUAL").as_deref(), env("EDITOR").as_deref(), Path::new(&path)) {
        Ok(argv) => app.queue_foreground(Foreground { argv, intro: None, tab: Tab::Voice }),
        Err(msg) => {
            app.status.error = Some(msg.to_string());
            app.toast(msg.to_string(), true, now);
        }
    }
}

#[cfg(test)]
mod tests;
