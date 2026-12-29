//! The quick panel's keys and the session countdown.
//!
//! It says what a key or a press does to the selection and the rows' state.
//!
//! Never: what `mod.rs` never does (a command, a thread, a clock, a panic).

use super::*;
use alpheus_common::exec::argv::words;
use std::time::Duration;

impl Quick {
    /// A key. `repeat`: the keyboard's auto-repeat, which only ↑ ↓ ← → (and Ctrl+P,
    /// Ctrl+N) follow, and Backspace in the password field: a held Space or Enter acts once. See
    /// docs/decisions.md, "Only the arrow keys repeat in the quick panel".
    pub fn key(&mut self, live: &Live, k: Key, repeat: bool, now: Instant) -> QuickAction {
        let erasing = k == Key::Backspace && self.wifi.field.is_some();
        if repeat && !erasing && !matches!(k, Key::Up | Key::Down | Key::Left | Key::Right | Key::CtrlP | Key::CtrlN) {
            return QuickAction::Nothing;
        }
        // A held key never answers a code question: pressed before it arrived, it would reject it.
        if repeat && matches!(self.bt.code, Some(Code::Question { .. })) {
            return QuickAction::Nothing;
        }
        self.fit(live);
        if let Some(done) = self.counting_key(k) {
            return done;
        }
        let cancelled = !self.second_activation(k) && self.confirm.take().is_some();
        let action = if self.bt.open {
            let a = self.bt.key(k, &mut self.confirm, now);
            if !self.bt.open {
                self.back_on(Row::Bluetooth);
            }
            a
        } else if self.vpn.open {
            let a = self.vpn.key(live.config, k, now);
            if !self.vpn.open {
                self.back_on(Row::Vpn);
            }
            a
        } else if self.dnd.open {
            let a = self.dnd.key(live, k);
            if !self.dnd.open {
                self.back_on(Row::Dnd);
            }
            a
        } else if self.battery.open {
            let a = self.battery.key(live, k);
            if !self.battery.open {
                self.back_on(Row::Battery);
            }
            a
        } else if self.shield.open {
            let a = match live.shield {
                Some(v) => self.shield.key(&v, k, now),
                None => QuickAction::Nothing,
            };
            if !self.shield.open {
                self.back_on(Row::Shield);
            }
            a
        } else if self.wifi.open {
            let a = self.wifi.key(live.config, k, now);
            if !self.wifi.open {
                self.back_on(Row::Wifi);
            }
            a
        } else if self.detail {
            self.detail_key(k)
        } else if repeat && self.steps_a_service(k) {
            QuickAction::Nothing
        } else {
            self.rows_key(live, k, now)
        };
        self.after_radio(&action, now);
        self.keep_in_view(live);
        if cancelled && action == QuickAction::Nothing { QuickAction::Redraw } else { action }
    }

    /// Moving away cancels "Reboot? ⏎": any key but its second activation, Enter (or Space on the
    /// session row).
    fn second_activation(&self, k: Key) -> bool {
        k == Key::Enter || (k == Key::Char(' ') && self.selected == Row::Session)
    }

    /// A held arrow on the headset or the power profile row would send `wpctl set-profile` (or
    /// `powerprofilesctl set`) again before the switch is reported.
    fn steps_a_service(&self, k: Key) -> bool {
        matches!(self.selected, Row::Headset | Row::Profile) && matches!(k, Key::Left | Key::Right)
    }

    fn rows_key(&mut self, live: &Live, k: Key, now: Instant) -> QuickAction {
        let rows = shown(live, self);
        let at = rows.iter().position(|r| *r == self.selected).unwrap_or(0);
        match k {
            Key::Escape => return QuickAction::Close,
            Key::Enter if self.selected == Row::Volume => return self.open_outputs(),
            _ => {}
        }
        let Some(to) = nav(k, Some(at), rows.len()) else { return self.act(live, k, now) };
        match rows.get(to) {
            Some(row) => moved(&mut self.selected, *row),
            None => QuickAction::Nothing,
        }
    }

    /// Space, Enter and ← → on a row.
    pub(super) fn act(&mut self, live: &Live, k: Key, now: Instant) -> QuickAction {
        let step = live.config.step;
        match (self.selected, k) {
            (Row::Headset, Key::Char(' ') | Key::Enter | Key::Left | Key::Right) => self.switch_headset(),
            (Row::Volume, Key::Right) => self.volume(live, Level::Up(step), now),
            (Row::Volume, Key::Left) => self.volume(live, Level::Down(step), now),
            (Row::Volume, Key::Char(' ')) => run(&["wpctl", "set-mute", SINK, "toggle"], "mute"),
            (Row::Brightness, Key::Right) => self.brightness(Level::Up(step), now),
            (Row::Brightness, Key::Left) => self.brightness(Level::Down(step), now),
            (Row::KbdBacklight, Key::Right) => self.kbd_to(|k| k.stepped(true, step), now),
            (Row::KbdBacklight, Key::Left) => self.kbd_to(|k| k.stepped(false, step), now),
            (Row::KbdBacklight, Key::Char(' ') | Key::Enter) => self.kbd_to(Kbd::cycled, now),
            (Row::Airplane, Key::Char(' ') | Key::Enter) => match self.airplane {
                Some(Airplane::Off) => airplane_command(true),
                Some(Airplane::On) => airplane_command(false),
                // Every radio held off by a kill switch: nothing rfkill can do.
                Some(Airplane::HardBlocked) | None => QuickAction::Nothing,
            },
            (Row::Wifi, Key::Char(' ')) => self.wifi.radio(),
            (Row::Wifi, Key::Enter | Key::Right) => self.open_wifi(),
            (Row::Bluetooth, Key::Char(' ')) => {
                let a = live.bluetooth.map_or(QuickAction::Nothing, |s| self.bt.power(s));
                self.bt.arm(now);
                a
            }
            (Row::Bluetooth, Key::Enter | Key::Right) => self.open_bt(live),
            (Row::Vpn, Key::Char(' ')) => self.vpn.toggle(now),
            (Row::Vpn, Key::Enter | Key::Right) => self.open_vpn(live),
            (Row::Mic, Key::Char(' ') | Key::Enter) => run(&["wpctl", "set-mute", SOURCE, "toggle"], "microphone mute"),
            (Row::Mixer, Key::Char(' ') | Key::Enter) => more::mixer(live.config).action("mixer"),
            (Row::Shield, Key::Char(' ')) => match live.shield {
                Some(v) if v.state.is_some() && !v.switching => QuickAction::Shield(ShieldAsk::Toggle),
                _ => QuickAction::Nothing,
            },
            (Row::Shield, Key::Enter | Key::Right) => self.open_shield(live),
            (Row::Dnd, Key::Char(' ')) => QuickAction::ToggleDnd,
            (Row::Dnd, Key::Enter | Key::Right) => self.open_dnd(live),
            (Row::Battery, Key::Enter | Key::Right) => self.open_battery(live),
            (Row::Profile, Key::Char(' ') | Key::Enter | Key::Right) => cycle(live, 1),
            (Row::Profile, Key::Left) => cycle(live, -1),
            (Row::KeepAwake, Key::Char(' ') | Key::Enter) => self.toggle(live, Toggle::KeepAwake, now),
            (Row::NightLight, Key::Char(' ') | Key::Enter) => match live.night {
                Some(NightRow::InUse) => QuickAction::Nothing,
                Some(_) => QuickAction::NightLight,
                None => self.toggle(live, Toggle::NightLight, now),
            },
            (Row::Session, Key::Left) => self.move_button(live, -1),
            (Row::Session, Key::Right) => self.move_button(live, 1),
            (Row::Session, Key::Char(' ') | Key::Enter) => self.activate(live, self.button, now),
            _ => QuickAction::Nothing,
        }
    }

    /// The volume by a step or to a level, from the level shown: shown at once, sent as an
    /// absolute level now or when its window ends.
    pub(super) fn volume(&mut self, live: &Live, to: Level, now: Instant) -> QuickAction {
        let Some(from) = self.volume_level.or_else(|| live.sound.and_then(|s| s.sink).map(|v| v.percent)) else {
            return QuickAction::Nothing;
        };
        let n = to.from(from, 0);
        if self.volume_level.is_none() {
            self.volume_sink = live.sound.and_then(|s| s.sink_name.as_ref()).map(|d| d.node.clone());
        }
        self.volume_level = Some(n);
        self.volume_settle = None;
        if self.volume.ask(now) { volume_command(n) } else { QuickAction::Redraw }
    }

    /// The backlight by a step or to a level, never below BRIGHTNESS_MIN: shown at once, sent as
    /// the volume is; re-read BRIGHTNESS_REREAD after the last command.
    pub(super) fn brightness(&mut self, to: Level, now: Instant) -> QuickAction {
        let Some(b) = self.backlight.as_mut() else { return QuickAction::Nothing };
        b.percent = to.from(b.percent, BRIGHTNESS_MIN);
        self.brightness_settle = None;
        if self.brightness.ask(now) { brightness_command(b) } else { QuickAction::Redraw }
    }

    /// The keyboard backlight to the level `to` gives from the one shown, sent as the brightness
    /// is (one command per window, the latest level); re-read BRIGHTNESS_REREAD after the last one.
    /// A level the keyboard already shows (← at 0, → at the maximum) sends nothing.
    pub(super) fn kbd_to(&mut self, to: impl Fn(&Kbd) -> u8, now: Instant) -> QuickAction {
        let Some(k) = self.kbd.as_mut() else { return QuickAction::Nothing };
        let level = to(k).min(k.max);
        if level == k.level {
            return QuickAction::Redraw;
        }
        k.level = level;
        self.kbd_settle = None;
        if self.kbd_pace.ask(now) { kbd_command(k) } else { QuickAction::Redraw }
    }

    /// After a key or a press: a radio switched (`switches_a_radio`) has the radios read again
    /// TOGGLE_REREAD later, so the airplane mode row never contradicts a radio switched from its own
    /// row. Nothing without the row (`[quick] airplane = false` reads nothing).
    fn after_radio(&mut self, a: &QuickAction, now: Instant) {
        if self.airplane.is_some() && switches_a_radio(a) {
            self.reread_airplane = Some(now + TOGGLE_REREAD);
        }
    }

    /// A configured toggle: its command as given; its state re-read TOGGLE_REREAD later.
    fn toggle(&mut self, live: &Live, t: Toggle, now: Instant) -> QuickAction {
        let argv = words(t.config(live.config).toggle.as_ref()).to_vec();
        if argv.is_empty() {
            return QuickAction::Nothing;
        }
        self.reread_toggles[t.index()] = Some(now + TOGGLE_REREAD);
        QuickAction::Run { argv, what: t.word().to_string() }
    }

    /// ← → between the session buttons, clamped.
    fn move_button(&mut self, live: &Live, delta: i32) -> QuickAction {
        let drawn = self.buttons(live);
        let at = drawn.iter().position(|b| *b == self.button).unwrap_or(0);
        match drawn.get(list::step(at, delta, drawn.len(), |_| true)) {
            Some(button) => moved(&mut self.button, *button),
            None => QuickAction::Nothing,
        }
    }

    /// A session button: lock and log out at once; reboot and power off on a second
    /// activation within CONFIRM, the first one turning the row into the question.
    pub(super) fn activate(&mut self, live: &Live, s: Session, now: Instant) -> QuickAction {
        let argv = words(s.command(live.config)).to_vec();
        if argv.is_empty() {
            return QuickAction::Nothing;
        }
        let activation = if s.asks() {
            confirm::ask(&mut self.confirm, Question::Session(s), now)
        } else {
            self.confirm = None;
            Activation::Run
        };
        match activation {
            // Too soon after the question: a double activation, which never confirms; the question
            // stays. See docs/decisions.md, "Reboot and power off ask first, and a second activation
            // confirms from 0.4 s to 3 s".
            Activation::Wait => QuickAction::Nothing,
            Activation::Ask => QuickAction::Redraw,
            Activation::Run if s.asks() => self.confirmed(live, s, argv, now),
            Activation::Run => QuickAction::RunAndClose { argv, what: s.word().to_string() },
        }
    }

    /// A press at `cell` (Boxed coordinates: column 0 the pad, row 0 the first line shown).
    pub fn press(&mut self, live: &Live, cell: (u16, u16), b: Button, now: Instant) -> QuickAction {
        self.fit(live);
        let all = lines(live, self);
        // The window may start below where the lines now end (a list shrank): it is cut to the last
        // window that fits.
        let top = self.top.min(all.len().saturating_sub(self.visible()));
        let Some(line) = all.get(top + usize::from(cell.1)).copied() else { return QuickAction::Nothing };
        // The counting row itself ignores a press (it must not cut the countdown short); a press on
        // any other line cancels it and runs nothing.
        if self.ticking.is_some() && line == Line::Row(Row::Session) {
            return QuickAction::Nothing;
        }
        if self.cancel_counting() {
            return QuickAction::Redraw;
        }
        // A press anywhere but the question's own line cancels it: the session row for a session
        // question, the asking device for a forget one.
        let keep = match (&self.confirm, line) {
            (Some((Question::Session(_), _)), Line::Row(Row::Session)) => true,
            (Some((Question::Forget(p), _)), Line::BtDevice(i)) => self.bt.devices().get(i).is_some_and(|d| &d.path == p),
            _ => false,
        };
        let cancelled = !keep && self.confirm.take().is_some();
        let before = self.selected;
        let action = self.press_line(live, line, cell, b, now);
        self.after_radio(&action, now);
        if action == QuickAction::Nothing && (cancelled || self.selected != before) { QuickAction::Redraw } else { action }
    }
}

// The `[power] countdown` in the panel: after the confirming press on Reboot or Power off, the
// session row reads "<glyph> <label> in N s · Esc", and the command runs at 0. Escape and every
// key but Enter and Space cancel it, a press or a hover on another row cancels it, and so does a
// reload that hides the row: the ⏻ menu's rules. No timer of its own: `Quick::deadline` wakes it once a second, `Quick::due`
// steps it, as the ⏻ menu's `Power::due` does; it lives and dies with the panel. See docs/features/power.md.

/// A session row counting down: its command `argv` runs at `ends`; `left` is the whole seconds drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counting {
    pub session: Session,
    argv: Vec<String>,
    pub ends: Instant,
    pub left: u8,
}

impl Counting {
    /// The row's text, drawn in warn: "⏻ Power off in 5 s · Esc" (the ⏻ menu's words).
    pub fn line(&self) -> String {
        format!("{} {} in {} s · Esc", self.session.glyph(), self.session.prompt(), self.left)
    }

    /// The instant `left` next changes: the end of the current second. Should the clock not hold
    /// that instant (before its origin), `ends` stands in: the row changes by then at the latest.
    pub fn next(&self) -> Instant {
        self.ends.checked_sub(Duration::from_secs(u64::from(self.left.saturating_sub(1)))).unwrap_or(self.ends)
    }
}

impl Quick {
    /// `s` confirmed at `now`: its countdown starts when `[power] countdown` is set, and the order
    /// to run waits for `due`; else it runs now.
    pub(super) fn confirmed(&mut self, live: &Live, s: Session, argv: Vec<String>, now: Instant) -> QuickAction {
        let secs = live.session_countdown;
        if secs == 0 {
            return QuickAction::RunAndClose { argv, what: s.word().to_string() };
        }
        self.ticking = Some(Counting { session: s, argv, ends: now + Duration::from_secs(u64::from(secs)), left: secs });
        QuickAction::Redraw
    }

    /// The session row's countdown, if one runs.
    pub fn counting(&self) -> Option<&Counting> {
        self.ticking.as_ref()
    }

    /// A countdown takes every key, as the ⏻ menu's does: Enter and Space do nothing (the key that
    /// confirmed must not cut it short), any other cancels it and nothing else happens. None when
    /// nothing counts.
    fn counting_key(&mut self, k: Key) -> Option<QuickAction> {
        self.ticking.as_ref()?;
        if matches!(k, Key::Enter | Key::Char(' ')) {
            return Some(QuickAction::Nothing);
        }
        self.ticking = None;
        Some(QuickAction::Redraw)
    }

    /// A key or a press that cancels a countdown and does nothing else; true when one was.
    pub(super) fn cancel_counting(&mut self) -> bool {
        self.ticking.take().is_some()
    }

    /// At `now`: the session question gone once its 3 s passed, the countdown's order to run at its end
    /// (the countdown gone); and whether the row is to be redrawn (the question went, the seconds left changed).
    pub(super) fn step_session(&mut self, now: Instant) -> (Option<QuickAction>, bool) {
        let expired = confirm::expire(&mut self.confirm, now);
        let Some(c) = self.ticking.as_mut() else { return (None, expired) };
        if now >= c.ends {
            let done = self.ticking.take();
            return (done.map(|c| QuickAction::RunAndClose { argv: c.argv, what: c.session.word().to_string() }), true);
        }
        // The seconds left, rounded up: 5 at the start, 4 once a whole second has passed.
        let rest = c.ends.saturating_duration_since(now);
        let left = u8::try_from(rest.as_secs() + u64::from(rest.subsec_nanos() > 0)).unwrap_or(u8::MAX);
        let changed = left != c.left;
        c.left = left;
        (None, changed || expired)
    }
}
