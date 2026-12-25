//! The picker of `Add a rule…`: the apps of the notification history, newest first, then `Other…`.
//! `Other…` opens the text box. The name picked is stored as the daemon listed it, in the form the
//! rule matcher compares, so the rule matches that app's next notification.
//!
//! Never:
//! - guess a name: the list is the daemon's, and what is typed under `Other…` is stored as typed;
//! - keep the history beyond the last answer, or log it.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

use super::{edit, rules};
use crate::app::center::App;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::run::worker::op::Op;
use crate::state::intent::action::Action;
use crate::state::overlay::Overlay;
use alpheus_common::settings::keys::key;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

/// The open picker: the history's apps, and the row under the cursor (the last is `Other…`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppPicker {
    pub apps: Vec<String>,
    pub at: usize,
}

impl AppPicker {
    /// The rows: each app, then `Other…`.
    pub fn labels(&self) -> Vec<String> {
        self.apps.iter().cloned().chain(std::iter::once("Other…".to_string())).collect()
    }

    /// The daemon's list came: the cursor stays where it was when it still points at a row.
    pub fn fill(&mut self, apps: Vec<String>) {
        self.apps = apps;
        self.at = self.at.min(self.apps.len());
    }
}

/// Enter on `Add a rule…`: the picker opens on the last answer and the daemon is asked again.
pub(super) fn open(app: &mut App) {
    if rules::count(app.settings.raw(rules::KEY).unwrap_or("")) >= rules::MAX {
        return;
    }
    app.overlay = Overlay::AppPicker(AppPicker { apps: app.settings.apps.clone(), at: 0 });
    app.send_op(Op::Settings(SettingsOp::Apps));
}

/// The history's apps have come.
pub(super) fn arrived(app: &mut App, apps: Vec<String>) {
    app.settings.apps.clone_from(&apps);
    if let Overlay::AppPicker(p) = &mut app.overlay {
        p.fill(apps);
    }
}

impl App {
    /// The picker: ↑/↓ move, Enter picks, Esc closes.
    pub(crate) fn key_app_picker(&mut self, e: KeyEvent) {
        let action = if e.code == KeyCode::Esc { Some(Action::Back) } else { self.keymap.lookup(&e) };
        let Overlay::AppPicker(p) = &mut self.overlay else { return };
        match action {
            Some(Action::Up) => p.at = p.at.saturating_sub(1),
            Some(Action::Down) => p.at = (p.at + 1).min(p.apps.len()),
            Some(Action::Activate) => {
                let picked = p.apps.get(p.at).cloned();
                self.overlay = Overlay::None;
                match picked {
                    Some(name) => pick(self, &name),
                    None => {
                        if let Some(k) = key(rules::KEY) {
                            edit::open_new(self, k);
                        }
                    }
                }
            }
            Some(Action::Back | Action::Quit | Action::Left) => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

/// A rule for `name`, muted until the person chooses, the cursor on it.
fn pick(app: &mut App, name: &str) {
    let Some(k) = key(rules::KEY) else { return };
    let value = rules::appended(app.settings.raw(rules::KEY).unwrap_or(""), name);
    app.settings_send(k, value);
    rules::focus_last(app);
}
