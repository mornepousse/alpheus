//! The mouse: a click, a drag or a wheel turn, looked up in the regions recorded when the screen
//! was last drawn.
//!
//! `ui::render::render` returns a `HitMap` (rectangles with a `Target` each); `on_mouse` finds the one
//! under the pointer and calls the same `App` methods the keys call, so a click and a key do the
//! same thing. A press on a slider also starts a drag that `set_slider` follows until the button
//! goes up. The keyboard equivalent is `keys.rs`.
//!
//! Never:
//! - draw or know a layout: the regions come in as an argument;
//! - read the clock: `on_mouse` takes `now` from its caller.
//!
//! See: docs/features/control-center.md.

use crate::app::center::tabs::displays::PanelField;
use crate::app::center::{App, STEP};
use crate::state::intent::command::Command;
use crate::state::item::Item;
use crate::state::overlay::Overlay;
use crate::state::tab::Tab;
use crate::ui::hit::{Target, slider_pick};
use crate::ui::hit_map::HitMap;
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::time::Instant;

impl App {
    /// Handles one mouse event over the regions of the last drawn screen (`hits`). Only the left
    /// button acts, with the wheel; anything else is ignored.
    pub fn on_mouse(&mut self, e: MouseEvent, hits: &HitMap, now: Instant) {
        self.focused = true; // as for a key
        let hit = hits.at(e.column, e.row);
        match e.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(hit, e.column, now),
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some((id, bar)) = self.dragging {
                    self.set_slider(id, slider_pick(bar, e.column));
                }
            }
            MouseEventKind::Up(MouseButton::Left) => self.dragging = None,
            MouseEventKind::ScrollUp => self.wheel(hit, 1),
            MouseEventKind::ScrollDown => self.wheel(hit, -1),
            _ => {}
        }
    }

    /// A left press at column `x` on `hit`. With an overlay open the press belongs to it and
    /// nothing below it is reached.
    fn click(&mut self, hit: Option<(Rect, Target)>, x: u16, now: Instant) {
        if self.overlay != Overlay::None {
            self.click_overlay(hit.map(|(_, t)| t), now);
            return;
        }
        let Some((rect, target)) = hit else { return };
        match target {
            Target::Tab(t) => self.go_tab(t, now),
            Target::Item(i) => self.click_item(i, now),
            Target::Slider { item } => {
                self.focus = item;
                if let Some(Item::Slider(id)) = self.focused() {
                    self.dragging = Some((id, rect));
                    self.set_slider(id, slider_pick(rect, x));
                }
            }
            Target::ProfileOption(j) => self.click_profile_option(j, now),
            Target::DisplayProfile(j) => {
                if let Some(i) = self.items().iter().position(|it| *it == Item::DisplayProfiles) {
                    self.focus = i;
                }
                self.displays.profile_sel = j;
                self.profile_bar_activate(now);
            }
            Target::ReportCopy => self.report_copy_click(),
            Target::SettingsPage(p) => self.go_settings_page(p),
            Target::AppearanceTheme(i) => self.appearance_click_theme(i, now),
            Target::AppearanceMode(m) => self.appearance_click_mode(m, now),
            Target::AppearanceColors(m) => self.appearance_click_colors(m, now),
            Target::AppearanceStyle(s) => self.appearance_click_style(s, now),
            Target::OutputToggle(i) => {
                self.focus = i;
                if let Some(Item::Output(name)) = self.focused() {
                    self.toggle_output(&name, now);
                }
            }
            _ => {}
        }
    }

    /// A click while an overlay is open: what it hit in the overlay, or outside it.
    fn click_overlay(&mut self, target: Option<Target>, now: Instant) {
        match target {
            Some(Target::ConfirmYes) => self.dialog_answer(true, now),
            Some(Target::ConfirmNo) => self.dialog_answer(false, now),
            Some(Target::PaletteEntry(i)) => self.palette_run(Some(i), now),
            Some(Target::DndChoice(i)) => self.dnd_pick(i, now),
            Some(Target::PanelField(f)) => self.panel_focus(f),
            Some(Target::PanelStep { field, dir }) => {
                self.panel_focus(field);
                self.panel_step(dir);
            }
            Some(Target::PanelCancel) => self.overlay = Overlay::None,
            Some(Target::PanelApply) => self.panel_apply(now),
            Some(Target::Overlay) => {}
            // Outside the overlay: closes help, the palette, the panel
            // or an entry; a confirmation and "Keep these settings?"
            // require an explicit choice.
            _ => {
                if !matches!(self.overlay, Overlay::Confirm(_) | Overlay::UnitConfirm { .. } | Overlay::Keep(_)) {
                    self.overlay = Overlay::None;
                }
            }
        }
    }

    /// A press on the power profile's option `j`: the row takes the focus, and the profile is set
    /// unless it is the one already active.
    fn click_profile_option(&mut self, j: usize, now: Instant) {
        if let Some(i) = self.items().iter().position(|it| *it == Item::Profile) {
            self.focus = i;
        }
        let mut choice = None;
        if let Some(p) = self.data.profiles.ready()
            && let Some(name) = p.available.get(j)
            && *name != p.active
        {
            choice = Some(name.clone());
        }
        if let Some(name) = choice {
            self.run_command(Command::SetProfile(name), now);
        }
    }

    /// A press on item `i`: the Diag tab's own rows first, else the item takes the focus and acts.
    fn click_item(&mut self, i: usize, now: Instant) {
        if self.tab == Tab::Diagnostics && self.diag_click(i) {
            return;
        }
        self.focus = i;
        self.click_activate(now);
    }

    /// Yes/no of a dialog, depending on the open overlay.
    fn dialog_answer(&mut self, yes: bool, now: Instant) {
        match self.overlay {
            Overlay::Confirm(_) | Overlay::UnitConfirm { .. } => self.close_confirm(yes),
            Overlay::Keep(_) => self.keep_answer(yes),
            Overlay::SaveProfile(_) => self.save_answer(yes, now),
            _ => {}
        }
    }

    /// A press on a field of an output's settings panel puts the focus on it.
    fn panel_focus(&mut self, f: PanelField) {
        if let Overlay::Panel(p) = &mut self.overlay {
            p.field = f;
        }
    }

    /// A wheel turn: `dir` is 1 for up, -1 for down. On the palette it moves the cursor; with any
    /// other overlay open it does nothing; on the Diag tab the journal view or a report view (boot,
    /// bug report) takes it first when it is open; on a slider it adjusts it; elsewhere it moves
    /// the focus.
    fn wheel(&mut self, hit: Option<(Rect, Target)>, dir: i32) {
        if matches!(self.overlay, Overlay::Palette(_)) {
            let count = self.palette_matches().len();
            if let Overlay::Palette(p) = &mut self.overlay {
                p.selected = if dir > 0 { p.selected.saturating_sub(1) } else { (p.selected + 1).min(count.saturating_sub(1)) };
            }
            return;
        }
        if self.overlay != Overlay::None {
            return;
        }
        if self.tab == Tab::Diagnostics && (self.journal_wheel(dir) || self.report_views_wheel(dir)) {
            return;
        }
        match hit.map(|(_, t)| t) {
            Some(Target::Slider { item }) => {
                self.focus = item;
                if let Some(Item::Slider(id)) = self.focused() {
                    self.nudge_slider(id, dir * STEP);
                }
            }
            _ => self.move_focus(-dir), // wheel down = focus moves down
        }
    }
}
