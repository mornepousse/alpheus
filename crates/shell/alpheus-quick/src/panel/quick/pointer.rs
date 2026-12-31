//! The quick panel's pointer: a hover, a press on a line or a row, and the wheel.
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use super::*;

impl Quick {
    /// The pointer at `cell` (as for `press`): the row of the main list under it is selected; a
    /// detail's lines, a separator or nothing change nothing. It never runs or opens anything, and
    /// moving to another row cancels a pending question, as an arrow does.
    pub fn hover(&mut self, live: &Live, cell: (u16, u16)) -> QuickAction {
        self.fit(live);
        let all = lines(live, self);
        let top = self.top.min(all.len().saturating_sub(self.visible()));
        let Some(Line::Row(r)) = all.get(top + usize::from(cell.1)).copied() else { return QuickAction::Nothing };
        // Another row than the counting one cancels the countdown, as in the ⏻ menu.
        let cancelled = r != Row::Session && self.cancel_counting();
        if r == self.selected {
            return if cancelled { QuickAction::Redraw } else { QuickAction::Nothing };
        }
        self.confirm = None;
        moved(&mut self.selected, r)
    }

    /// What a press on `line` does: the detail views take their own lines, the rows are `press_row`.
    pub(super) fn press_line(&mut self, live: &Live, line: Line, cell: (u16, u16), b: Button, now: Instant) -> QuickAction {
        match (line, b) {
            (Line::Header, Button::Left) => {
                self.detail = false;
                self.top = 0;
                QuickAction::Redraw
            }
            (Line::Sink(i), Button::Left) => {
                self.sink = self.sinks.get(i).map(|s| s.id);
                self.choose_sink(i)
            }
            (l @ (Line::WifiHeader | Line::Network(_) | Line::WifiNote(_) | Line::PortalLogin | Line::WifiMore | Line::Password), _) => {
                let a = self.wifi.press(live.config, l, cell.0, b, now);
                if !self.wifi.open {
                    self.back_on(Row::Wifi);
                }
                a
            }
            (l @ (Line::BtHeader | Line::BtDevice(_) | Line::BtNearby | Line::BtNote(_) | Line::BtCode), _) => {
                let a = self.bt.press(l, b, &mut self.confirm, now);
                if !self.bt.open {
                    self.back_on(Row::Bluetooth);
                }
                a
            }
            (l @ (Line::VpnHeader | Line::VpnProfile(_) | Line::VpnMore), _) => {
                let a = self.vpn.press(live.config, l, b, now);
                if !self.vpn.open {
                    self.back_on(Row::Vpn);
                }
                a
            }
            (l @ (Line::ShieldHeader | Line::ShieldDevice(_) | Line::ShieldNote(_)), _) => {
                let a = match live.shield {
                    Some(v) => self.shield.press(&v, l, b, now),
                    None => QuickAction::Nothing,
                };
                if !self.shield.open {
                    self.back_on(Row::Shield);
                }
                a
            }
            (l @ (Line::DndHeader | Line::DndChoice(_)), _) => {
                let a = self.dnd.press(live, l, b);
                if !self.dnd.open {
                    self.back_on(Row::Dnd);
                }
                a
            }
            (l @ (Line::BatteryHeader | Line::BatteryPower | Line::BatteryHealth | Line::BatteryLimit | Line::BatteryButton), _) => {
                let a = self.battery.press(live, l, b);
                if !self.battery.open {
                    self.back_on(Row::Battery);
                }
                a
            }
            (Line::Row(r), _) => self.press_row(live, r, cell, b, now),
            _ => QuickAction::Nothing,
        }
    }

    /// A press on one of the rows of the main list.
    fn press_row(&mut self, live: &Live, r: Row, cell: (u16, u16), b: Button, now: Instant) -> QuickAction {
        match (r, b) {
            (Row::Battery, Button::Left) => {
                self.selected = Row::Battery;
                self.open_battery(live)
            }
            (Row::Dnd, Button::Left) => {
                self.selected = Row::Dnd;
                // The switch's drawn cells open the detail; the rest of the row toggles.
                let width = text_width(&dnd_switch(live).0);
                if cell.0 >= WIDTH + 2 - 1 - width { self.open_dnd(live) } else { QuickAction::ToggleDnd }
            }
            (Row::Volume, Button::Right) => {
                self.selected = Row::Volume;
                run(&["wpctl", "set-mute", SINK, "toggle"], "mute")
            }
            (Row::Volume, Button::Left) => {
                self.selected = Row::Volume;
                match bar_value(cell.0) {
                    Some(n) => self.volume(live, Level::Set(n), now),
                    None => self.open_outputs(),
                }
            }
            (Row::Brightness, Button::Left) => {
                self.selected = Row::Brightness;
                match bar_value(cell.0) {
                    Some(n) => self.brightness(Level::Set(n), now),
                    None => QuickAction::Nothing,
                }
            }
            (Row::KbdBacklight, Button::Left) => {
                self.selected = Row::KbdBacklight;
                match bar_value(cell.0) {
                    Some(p) => self.kbd_to(|k| k.nearest(p), now),
                    None => QuickAction::Nothing,
                }
            }
            (Row::Session, Button::Left) => self.press_session(live, cell.0, now),
            // A left click on any other row is Enter.
            (r, Button::Left) => {
                self.selected = r;
                self.act(live, Key::Enter, now)
            }
            _ => QuickAction::Nothing,
        }
    }

    /// A left press on the session row: the button under it; while the question shows, anywhere on
    /// the row is the second activation.
    fn press_session(&mut self, live: &Live, col: u16, now: Instant) -> QuickAction {
        self.selected = Row::Session;
        if let Some((Question::Session(s), _)) = self.confirm {
            return self.activate(live, s, now);
        }
        let drawn = self.buttons(live);
        let hit = session_cells(WIDTH + 2, drawn.len()).iter().position(|(at, w)| col >= *at && col < at + w).map(|i| drawn[i]);
        let Some(s) = hit else { return QuickAction::Nothing };
        self.button = s;
        self.activate(live, s, now)
    }

    /// The wheel, `steps` notches (negative: up), at most 10: over a slider, one move
    /// of `steps × step` percent (up: louder, brighter); elsewhere the window moves when the lines
    /// do not fit.
    pub fn scroll(&mut self, live: &Live, cell: Option<(u16, u16)>, steps: i32, now: Instant) -> QuickAction {
        let notches = steps.unsigned_abs().min(10) as u8;
        if notches == 0 {
            return QuickAction::Nothing;
        }
        self.fit(live);
        let all = lines(live, self);
        let visible = self.visible();
        let top = self.top.min(all.len().saturating_sub(visible));
        let line = cell.and_then(|c| all.get(top + usize::from(c.1))).copied();
        // Saturating, then clamped to a level: no further cap needed.
        let amount = live.config.step.saturating_mul(notches);
        let up = steps < 0;
        let to = if up { Level::Up(amount) } else { Level::Down(amount) };
        match line {
            Some(Line::Row(Row::Volume)) => self.volume(live, to, now),
            Some(Line::Row(Row::Brightness)) => self.brightness(to, now),
            // One step per notch, in the device's levels.
            Some(Line::Row(Row::KbdBacklight)) => {
                let step = live.config.step;
                self.kbd_to(|k| (0..notches).fold(k.level, |l, _| kbd_backlight::step(l, k.max, up, step)), now)
            }
            _ if all.len() > visible => {
                let last_top = all.len() - visible;
                let to = if up { top.saturating_sub(usize::from(notches)) } else { (top + usize::from(notches)).min(last_top) };
                if to == top {
                    QuickAction::Nothing
                } else {
                    self.top = to;
                    QuickAction::Redraw
                }
            }
            _ => QuickAction::Nothing,
        }
    }
}
