//! Pure dismissal and interactive-preview state machine.
//!
//! In normal screensaver mode:
//! - input during the first `GRACE_MS` is ignored so releasing the launch keybind (`Super+Esc`)
//!   does not immediately close the screensaver;
//! - after grace, any key press, pointer button press, or cumulative pointer travel of at least
//!   `POINTER_THRESHOLD` logical px exits cleanly.
//!
//! In `--preview` mode:
//! - pointer motion never dismisses;
//! - Left/Right/Space cycle scenes, `c` toggles the clock, `+`/`-` adjust pixel size, Esc/q exit.

use std::time::{Duration, Instant};

/// Startup grace window against key-release or launch bounce.
pub const GRACE: Duration = Duration::from_millis(350);
/// Cumulative pointer movement (logical px, Manhattan distance) required to dismiss.
pub const POINTER_THRESHOLD: f64 = 12.0;

/// High-level keys the screensaver distinguishes (for `--preview` navigation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaverKey {
    Left,
    Right,
    Space,
    Escape,
    Quit,
    ToggleClock,
    PixelUp,
    PixelDown,
    Other,
}

/// Outcome of handling one input event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    None,
    Exit,
    NextScene,
    PrevScene,
    ToggleClock,
    PixelUp,
    PixelDown,
}

/// Tracks grace period and pointer travel.
#[derive(Debug, Clone)]
pub struct Dismiss {
    started: Instant,
    preview: bool,
    last_pointer: Option<(f64, f64)>,
    travel: f64,
}

impl Dismiss {
    pub fn new(started: Instant, preview: bool) -> Self {
        Dismiss { started, preview, last_pointer: None, travel: 0.0 }
    }

    fn in_grace(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < GRACE
    }

    /// Handles a key press.
    pub fn on_key(&self, key: SaverKey, now: Instant) -> Command {
        if self.preview {
            return match key {
                SaverKey::Escape | SaverKey::Quit => Command::Exit,
                SaverKey::Right | SaverKey::Space => Command::NextScene,
                SaverKey::Left => Command::PrevScene,
                SaverKey::ToggleClock => Command::ToggleClock,
                SaverKey::PixelUp => Command::PixelUp,
                SaverKey::PixelDown => Command::PixelDown,
                SaverKey::Other => Command::None,
            };
        }
        if self.in_grace(now) { Command::None } else { Command::Exit }
    }

    /// Handles a pointer button press.
    pub fn on_button(&self, now: Instant) -> Command {
        if self.preview || self.in_grace(now) { Command::None } else { Command::Exit }
    }

    /// Records a pointer enter position (resets origin without counting as travel).
    pub fn on_pointer_enter(&mut self, pos: (f64, f64)) {
        self.last_pointer = Some(pos);
    }

    /// Handles pointer motion; exits once cumulative travel reaches `POINTER_THRESHOLD`.
    pub fn on_pointer_motion(&mut self, pos: (f64, f64), now: Instant) -> Command {
        if self.preview {
            return Command::None;
        }
        if self.in_grace(now) {
            self.last_pointer = Some(pos);
            self.travel = 0.0;
            return Command::None;
        }
        if let Some((lx, ly)) = self.last_pointer {
            self.travel += (pos.0 - lx).abs() + (pos.1 - ly).abs();
        }
        self.last_pointer = Some(pos);
        if self.travel >= POINTER_THRESHOLD { Command::Exit } else { Command::None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_mode_ignores_input_during_grace_then_exits() {
        let t0 = Instant::now();
        let d = Dismiss::new(t0, false);
        assert_eq!(d.on_key(SaverKey::Other, t0 + Duration::from_millis(100)), Command::None);
        assert_eq!(d.on_button(t0 + Duration::from_millis(349)), Command::None);
        assert_eq!(d.on_key(SaverKey::Other, t0 + GRACE), Command::Exit);
        assert_eq!(d.on_button(t0 + GRACE), Command::Exit);
    }

    #[test]
    fn pointer_jitter_below_threshold_does_not_dismiss() {
        let t0 = Instant::now();
        let after = t0 + Duration::from_secs(1);
        let mut d = Dismiss::new(t0, false);
        d.on_pointer_enter((100.0, 100.0));
        assert_eq!(d.on_pointer_motion((105.0, 104.0), after), Command::None);
        // Cumulative travel so far: 9.0 px (< 12.0). Next 4 px crosses threshold.
        assert_eq!(d.on_pointer_motion((109.0, 104.0), after), Command::Exit);
    }

    #[test]
    fn pointer_motion_during_grace_does_not_bank_travel() {
        let t0 = Instant::now();
        let mut d = Dismiss::new(t0, false);
        d.on_pointer_enter((0.0, 0.0));
        assert_eq!(d.on_pointer_motion((500.0, 500.0), t0 + Duration::from_millis(100)), Command::None);
        assert_eq!(d.on_pointer_motion((502.0, 502.0), t0 + Duration::from_secs(1)), Command::None);
    }

    #[test]
    fn preview_mode_routes_controls_and_ignores_pointer() {
        let t0 = Instant::now();
        let after = t0 + Duration::from_secs(2);
        let mut d = Dismiss::new(t0, true);
        d.on_pointer_enter((0.0, 0.0));
        assert_eq!(d.on_pointer_motion((200.0, 200.0), after), Command::None);
        assert_eq!(d.on_button(after), Command::None);
        assert_eq!(d.on_key(SaverKey::Right, t0), Command::NextScene);
        assert_eq!(d.on_key(SaverKey::Space, t0), Command::NextScene);
        assert_eq!(d.on_key(SaverKey::Left, t0), Command::PrevScene);
        assert_eq!(d.on_key(SaverKey::ToggleClock, t0), Command::ToggleClock);
        assert_eq!(d.on_key(SaverKey::PixelUp, t0), Command::PixelUp);
        assert_eq!(d.on_key(SaverKey::PixelDown, t0), Command::PixelDown);
        assert_eq!(d.on_key(SaverKey::Other, t0), Command::None);
        assert_eq!(d.on_key(SaverKey::Escape, t0), Command::Exit);
        assert_eq!(d.on_key(SaverKey::Quit, t0), Command::Exit);
    }
}
