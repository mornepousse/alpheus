//! `[displays]`, `[hooks]`, `[timer]`, `[clipboard]` and `[keyboard]`.

use crate::panels::timer_idle::TimerIdle;
use serde::Deserialize;
use std::path::PathBuf;

/// The durations the Tools menu offers for a scheduled power off: the label, then the length in
/// minutes.
pub const SHUTDOWN_DURATIONS: [(&str, u64); 5] = [("30 min", 30), ("1 h", 60), ("1 h 30", 90), ("2 h", 120), ("3 h", 180)];

/// The longest `[timer]` length, in minutes.
pub const TIMER_MINUTES_MAX: u32 = 180;
/// The most `[timer] rounds`.
pub const TIMER_ROUNDS_MAX: u8 = 12;

/// `[timer]`. Lengths are minutes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimerConfig {
    /// The popup's Timer row at start.
    pub countdown: u32,
    pub work: u32,
    pub short_break: u32,
    pub long_break: u32,
    /// Work sessions before the long break.
    pub rounds: u8,
    /// Run as given at each end, never through a shell; empty: no sound.
    pub sound: Vec<String>,
    pub idle: TimerIdle,
    /// Where the scheduled shutdown lists processes to tell a locked session (`timer/lockscreen/mod.rs`);
    /// only a test changes it.
    pub proc_dir: PathBuf,
}

impl Default for TimerConfig {
    fn default() -> Self {
        TimerConfig {
            countdown: 10,
            work: 25,
            short_break: 5,
            long_break: 15,
            rounds: 4,
            sound: Vec::new(),
            idle: TimerIdle::Glyph,
            proc_dir: PathBuf::from("/proc"),
        }
    }
}

/// `[timer]` checked: every length 1 to 180 minutes, `rounds` 1 to 12, a non-blank sound program
/// with no NUL (as `[quick]`'s commands).
pub(crate) fn check_timer(t: &TimerConfig) -> Result<(), String> {
    for (key, v) in
        [("timer.countdown", t.countdown), ("timer.work", t.work), ("timer.short_break", t.short_break), ("timer.long_break", t.long_break)]
    {
        if !(1..=TIMER_MINUTES_MAX).contains(&v) {
            return Err(format!("{key} {v} out of range 1 to {TIMER_MINUTES_MAX} minutes"));
        }
    }
    if !(1..=TIMER_ROUNDS_MAX).contains(&t.rounds) {
        return Err(format!("timer.rounds {} out of range 1 to {TIMER_ROUNDS_MAX}", t.rounds));
    }
    if t.sound.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("timer.sound: the program is blank".into());
    }
    if t.sound.iter().any(|a| a.contains('\0')) {
        return Err("timer.sound: an argument holds a NUL".into());
    }
    if !t.proc_dir.is_absolute() {
        return Err("timer.proc_dir must be an absolute path".into());
    }
    Ok(())
}
