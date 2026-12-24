//! What the keys and the clicks do on the Appearance tab: move the cursor, step a row, apply a click.

use crate::app::center::App;
use crate::app::center::tabs::appearance::STYLES;
use crate::app::center::tabs::appearance::focus::Focus;
use crate::state::intent::action::Action;
use alpheus_common::theme::settings::mode_setting::ModeSetting;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use std::time::Instant;

impl App {
    /// A key of the Appearance tab. false: not ours, the generic handling goes on (Esc, 1–7, help…).
    pub(crate) fn appearance_action(&mut self, a: Action, now: Instant) -> bool {
        let last = self.appearance.entries.len().saturating_sub(1);
        let ap = &mut self.appearance;
        // Up and Down walk the list then the rows, Down past the last theme reaching them; Tab
        // changes tab, as everywhere.
        let focus = ap.focus;
        match a {
            // Walking past the list chose no theme: the cursor goes back to the one in effect, so
            // the preview shows it and Enter on a row applies that row only.
            Action::Down if focus == Focus::List && ap.cursor == last => {
                ap.focus = Focus::Mode;
                ap.cursor = ap.applied.unwrap_or(ap.cursor);
                ap.refresh_preview();
            }
            Action::Up if focus != Focus::List => self.appearance_focus(false),
            Action::Down if focus != Focus::List => self.appearance_focus(true),
            Action::PageUp | Action::PageDown | Action::Home | Action::End if focus != Focus::List => {}
            Action::Up => self.appearance_move(-1),
            Action::Down => self.appearance_move(1),
            Action::PageUp => self.appearance_move(-5),
            Action::PageDown => self.appearance_move(5),
            Action::Home => self.appearance_move(-(last as i32)),
            Action::End => self.appearance_move(last as i32),
            Action::Left | Action::Decrease if focus == Focus::Mode => self.appearance_step(-1),
            Action::Right | Action::Increase if focus == Focus::Mode => self.appearance_step(1),
            Action::Left | Action::Decrease if focus == Focus::Colors => self.appearance_step_colors(-1),
            Action::Right | Action::Increase if focus == Focus::Colors => self.appearance_step_colors(1),
            Action::Left | Action::Decrease if focus == Focus::Style => self.appearance_step_style(-1),
            Action::Right | Action::Increase if focus == Focus::Style => self.appearance_step_style(1),
            Action::Left | Action::Decrease if focus == Focus::Opacity => self.appearance_step_opacity(-1),
            Action::Right | Action::Increase if focus == Focus::Opacity => self.appearance_step_opacity(1),
            Action::Left | Action::Right | Action::Decrease | Action::Increase => {}
            Action::Activate if focus == Focus::Toml => self.appearance_show_toml(),
            Action::Activate => self.appearance_apply(now),
            Action::UnitRestart => self.appearance_reset(),
            _ => return false,
        }
        true
    }

    /// Moves the cursor: the preview only, nothing is written.
    fn appearance_move(&mut self, delta: i32) {
        let a = &mut self.appearance;
        a.cursor = (a.cursor as i32 + delta).clamp(0, a.entries.len().saturating_sub(1) as i32) as usize;
        a.refresh_preview();
    }

    fn appearance_step(&mut self, delta: i32) {
        let a = &mut self.appearance;
        let i = ModeSetting::ALL.iter().position(|m| *m == a.mode).unwrap_or(0) as i32;
        a.mode = ModeSetting::ALL[(i + delta).clamp(0, ModeSetting::ALL.len() as i32 - 1) as usize];
        a.refresh_preview();
    }

    fn appearance_step_colors(&mut self, delta: i32) {
        let a = &mut self.appearance;
        let i = ModuleColors::ALL.iter().position(|m| *m == a.module_colors).unwrap_or(0) as i32;
        a.module_colors = ModuleColors::ALL[(i + delta).clamp(0, ModuleColors::ALL.len() as i32 - 1) as usize];
        a.refresh_preview();
    }

    /// The preview's roles do not depend on the style: nothing to refresh, the next draw shows it.
    fn appearance_step_style(&mut self, delta: i32) {
        let a = &mut self.appearance;
        let i = STYLES.iter().position(|s| *s == a.style).unwrap_or(0) as i32;
        a.style = STYLES[(i + delta).clamp(0, STYLES.len() as i32 - 1) as usize];
    }

    /// A click on a theme: selects it; a click on the row already under the cursor applies it.
    pub(crate) fn appearance_click_theme(&mut self, i: usize, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::List;
        if i >= a.entries.len() {
            return;
        }
        if a.cursor == i {
            self.appearance_apply(now);
        } else {
            a.cursor = i;
            a.refresh_preview();
        }
    }

    /// A click on a mode applies it at once.
    pub(crate) fn appearance_click_mode(&mut self, m: ModeSetting, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::Mode;
        a.mode = m;
        a.refresh_preview();
        self.appearance_apply(now);
    }

    /// A click on a module-colours value applies it at once.
    pub(crate) fn appearance_click_colors(&mut self, m: ModuleColors, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::Colors;
        a.module_colors = m;
        a.refresh_preview();
        self.appearance_apply(now);
    }

    /// A click on a style applies it at once.
    pub(crate) fn appearance_click_style(&mut self, s: BarStyle, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::Style;
        a.style = s;
        self.appearance_apply(now);
    }
}
