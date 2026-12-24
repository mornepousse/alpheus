//! What the Settings tab does to reset a row or a page, and to show a page as TOML.

use crate::app::center::App;
use crate::app::center::tabs::settings::edit::toml_view::TomlView;
use crate::app::center::tabs::settings::reset_target::ResetTarget;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::backends::settings::verdict::Verdict;
use crate::run::worker::op::Op;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::class::Class;
use alpheus_common::wire::settings::origin::Origin;

impl App {
    /// The key the focused item belongs to.
    pub(super) fn focused_key(&self) -> Option<&'static Key> {
        match self.focused()? {
            Item::Setting(SettingItem::Row(p) | SettingItem::Entry(p, _) | SettingItem::Add(p)) => alpheus_common::settings::keys::key(p),
            _ => None,
        }
    }

    /// Whether the focused row has a value saved here (the hint offers `r Reset` only then).
    pub fn settings_focus_saved(&self) -> bool {
        self.tab == crate::state::tab::Tab::Settings
            && self
                .focused_key()
                .is_some_and(|k| self.settings.row(k.path).is_some_and(|r| matches!(r.origin, Origin::Saved | Origin::Stale)))
    }

    /// `r` on a row: its saved value goes. Nothing is sent for a row with none.
    pub(in crate::app) fn settings_reset(&mut self) {
        let Some(key) = self.focused_key() else { return };
        if self.settings.row(key.path).is_some_and(|r| matches!(r.origin, Origin::Saved | Origin::Stale)) {
            // Only a key that may restart the daemon is asked about first.
            let op = if key.class == Class::MayRestart { SettingsOp::CheckReset(key.path) } else { SettingsOp::Reset(key.path) };
            self.send_op(Op::Settings(op));
        }
    }

    /// Show as TOML: the overlay opens at once, the daemon's lines fill it.
    pub(super) fn settings_show_toml(&mut self) {
        if !self.settings.saved_on_page() {
            return;
        }
        let page = self.settings.page;
        self.overlay = Overlay::SettingToml(TomlView::default());
        self.send_op(Op::Settings(SettingsOp::Toml(page)));
    }

    /// What Yes on the box of a restart or of a page reset sends.
    pub(in crate::app) fn settings_confirmed(&mut self, ask: Asked) {
        match ask {
            Asked::Setting { key, value, .. } => {
                self.settings.restarting = true;
                self.send_op(Op::Settings(SettingsOp::Set { key, value }));
            }
            Asked::ResetPage(page) => self.send_op(Op::Settings(SettingsOp::ResetPage(page))),
            Asked::Reset { target, .. } => {
                self.settings.restarting = true;
                self.send_op(Op::Settings(match target {
                    ResetTarget::Key(key) => SettingsOp::Reset(key),
                    ResetTarget::Page(page) => SettingsOp::ResetPage(page),
                }));
            }
            _ => {}
        }
    }

    /// The daemon's verdict on a reset: a key's goes on, a page's is asked (as always), and a
    /// restart is asked in its own words, whichever it is.
    pub(super) fn reset_verdict(&mut self, target: ResetTarget, v: Verdict) {
        let action = match (v, target) {
            (Verdict::Restarts(reason), target) => Asked::Reset { target, reason },
            (Verdict::Applies, ResetTarget::Page(page)) => Asked::ResetPage(page),
            (Verdict::Applies, ResetTarget::Key(key)) => return self.send_op(Op::Settings(SettingsOp::Reset(key))),
        };
        self.overlay = Overlay::Confirm(Confirm { action, yes_focused: false });
    }
}
