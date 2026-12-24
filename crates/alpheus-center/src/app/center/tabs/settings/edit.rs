//! The two boxes of the Settings tab: the text box (one line for a text, a path or an entry of a
//! list: `Ctrl+U` clears, Enter saves, Esc cancels, a refusal stays under the text) and the
//! read-only view of a page's TOML (Show as TOML: Enter copies exactly what is shown, Esc closes).
//!
//! Never:
//! - check the text: the daemon does, with the words of the file's own checks; the box only keeps
//!   them in view;
//! - close on a refusal, or send while an answer is awaited.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::night::{self, Field};
use super::{SettingsOp, lists, rows, rules};
use crate::app::center::App;
use crate::run::worker::op::Op;
use crate::state::intent::action::Action;
use crate::state::overlay::Overlay;
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::class::Class;
use alpheus_common::wire::settings::quote;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

/// What the box is changing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The whole value of a text or a path.
    Value,
    /// One entry of a free list.
    Entry(usize),
    /// A new entry of a free list.
    Add,
    /// One field of the night light's group.
    Night(Field),
}

/// The text box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub key: &'static Key,
    pub text: String,
    /// The daemon's refusal, as it said it.
    pub error: Option<String>,
    pub target: Target,
    /// Sent, and not answered yet.
    pub waiting: bool,
}

/// Show as TOML: what the daemon prints for the page, and where the view is scrolled to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TomlView {
    /// None while the daemon answers.
    pub text: Option<String>,
    pub shown_at: Option<Instant>,
    pub scroll: usize,
}

/// Enter on `[ Copy ]` is ignored for this long after the text appears (an Enter typed ahead).
const COPY_GRACE: Duration = Duration::from_millis(400);

fn begin(app: &mut App, key: &'static Key, text: String, target: Target) {
    app.overlay = Overlay::SettingText(TextEdit { key, text, error: None, target, waiting: false });
}

/// Enter on a text or path row: the box opens on the value.
pub(super) fn open(app: &mut App, key: &'static Key) {
    let text = app.settings.raw(key.path).and_then(rows::unquote).unwrap_or_default();
    begin(app, key, text, Target::Value);
}

/// Enter on an entry of a free list: the box opens on it.
pub(super) fn open_entry(app: &mut App, key: &'static Key, at: usize, text: String) {
    begin(app, key, text, Target::Entry(at));
}

/// Enter on a field of the night light's group: the box opens on its value.
pub(super) fn open_night(app: &mut App, key: &'static Key, field: Field, text: String) {
    begin(app, key, text, Target::Night(field));
}

/// `Add…` under a free list: an empty box.
pub(super) fn open_new(app: &mut App, key: &'static Key) {
    begin(app, key, String::new(), Target::Add);
}

/// Enter in the box: the value goes to the daemon (checked first when it may restart it), and the
/// box stays until the answer.
fn submit(app: &mut App) {
    let Overlay::SettingText(t) = &mut app.overlay else { return };
    if t.waiting {
        return;
    }
    t.error = None;
    t.waiting = true;
    let (key, target, text) = (t.key, t.target, t.text.clone());
    let raw = app.settings.raw(key.path).unwrap_or("");
    let value = match target {
        Target::Value => quote(&text),
        Target::Entry(i) => lists::replaced(raw, i, text),
        Target::Add if key.path == rules::KEY => rules::appended(raw, &text),
        Target::Add => lists::appended(raw, text),
        Target::Night(field) => match night::edited(raw, field, &text) {
            Ok(value) => value,
            Err(words) => {
                if let Overlay::SettingText(t) = &mut app.overlay {
                    (t.error, t.waiting) = (Some(words), false);
                }
                return;
            }
        },
    };
    let op =
        if key.class == Class::MayRestart { SettingsOp::Check { key: key.path, value } } else { SettingsOp::Set { key: key.path, value } };
    app.send_op(Op::Settings(op));
}

/// A `Set`'s answer while a box is open on its key: Ok closes the box, an error stays under it.
/// True when a box took the answer.
pub(super) fn answered(app: &mut App, op: &SettingsOp, err: Option<String>) -> bool {
    let SettingsOp::Set { key, .. } = op else { return false };
    let Overlay::SettingText(t) = &mut app.overlay else { return false };
    if t.key.path != *key {
        return false;
    }
    match err {
        None => app.overlay = Overlay::None,
        Some(e) => {
            t.error = Some(e);
            t.waiting = false;
        }
    }
    true
}

/// A `Check`'s refusal while a box is open: it stays under the text. True when a box took it.
pub(super) fn refuse(app: &mut App, e: &str) -> bool {
    let Overlay::SettingText(t) = &mut app.overlay else { return false };
    t.error = Some(e.to_string());
    t.waiting = false;
    true
}

/// The page's TOML has come: the view that was waiting for it shows it.
pub(super) fn toml_arrived(app: &mut App, text: String, now: Instant) {
    if let Overlay::SettingToml(v) = &mut app.overlay {
        v.text = Some(text);
        v.shown_at = Some(now);
    }
}

impl App {
    /// The text box: typed text, Backspace, `Ctrl+U`, Enter, Esc.
    pub(crate) fn key_setting_text(&mut self, e: KeyEvent) {
        let ctrl = e.modifiers.contains(KeyModifiers::CONTROL);
        match e.code {
            KeyCode::Esc => self.overlay = Overlay::None,
            KeyCode::Enter => submit(self),
            KeyCode::Char('u') if ctrl => self.edit_text(|t| t.clear()),
            KeyCode::Backspace => self.edit_text(|t| {
                t.pop();
            }),
            KeyCode::Char(c) if !ctrl && !e.modifiers.contains(KeyModifiers::ALT) => self.edit_text(|t| t.push(c)),
            _ => {}
        }
    }

    fn edit_text(&mut self, f: impl FnOnce(&mut String)) {
        if let Overlay::SettingText(t) = &mut self.overlay
            && !t.waiting
        {
            f(&mut t.text);
            t.error = None;
        }
    }

    /// The TOML view: Esc closes, Enter copies what is shown, the arrows scroll.
    pub(crate) fn key_setting_toml(&mut self, e: KeyEvent, now: Instant) {
        let action = if e.code == KeyCode::Esc { Some(Action::Back) } else { self.keymap.lookup(&e) };
        let Overlay::SettingToml(v) = &mut self.overlay else { return };
        let lines = v.text.as_deref().map_or(0, |t| t.lines().count());
        match action {
            Some(Action::Back | Action::Quit) => self.overlay = Overlay::None,
            Some(Action::Up) => v.scroll = v.scroll.saturating_sub(1),
            Some(Action::Down) => v.scroll = (v.scroll + 1).min(lines.saturating_sub(1)),
            Some(Action::Activate) => {
                let read = v.shown_at.is_some_and(|at| now.saturating_duration_since(at) >= COPY_GRACE);
                let argv = self.config.diagnostics.copy.clone();
                if let (true, false, Some(text)) = (read, argv.is_empty(), v.text.clone()) {
                    self.send_op(Op::Copy { argv, text });
                }
            }
            _ => {}
        }
    }

    /// Delete and `x` on an entry of a free list.
    pub(crate) fn settings_delete_key(&mut self, e: KeyEvent) -> bool {
        let plain = !e.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        if plain && matches!(e.code, KeyCode::Delete | KeyCode::Char('x')) {
            return lists::delete_focused(self);
        }
        false
    }
}
