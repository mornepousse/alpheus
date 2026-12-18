//! Whether a change starts or stops a source: the one question that makes the daemon restart
//! itself (class S). It compares what `startup::Plan` reads to start sources, never anything else.
//!
//! Never:
//! - ask for a restart because a value changed: only a source that starts or stops does, and a
//!   module that stays another's user of it changes nothing;
//! - start or stop anything here: this only decides, the caller restarts after the reply.

use crate::config::BarConfig;
use crate::modules::{Needs, needs_of};

/// A source a `Needs` flag starts, with the phrases that say it starts or stops.
macro_rules! sources {
    ($(($flag:expr, $name:literal)),* $(,)?) => {
        &[$(($flag, concat!("to start ", $name), concat!("to stop ", $name))),*]
    };
}

const SOURCES: &[(Needs, &str, &str)] = sources![
    (Needs::SOUND, "the sound reader"),
    (Needs::NETWORK, "the network reader"),
    (Needs::BLUETOOTH, "the Bluetooth reader"),
    (Needs::BATTERY, "the battery reader"),
    (Needs::POWER_PROFILE, "the power profile reader"),
    (Needs::RESOURCES, "the resources reader"),
    (Needs::TRAY, "the tray"),
    (Needs::MEDIA, "the media reader"),
    (Needs::NOTIFICATIONS, "the notification server"),
    (Needs::CAMERA, "the camera watch"),
    (Needs::OSD_SCOPE, "the sound reader's pills"),
    (Needs::UNITS, "the failed units reader"),
    (Needs::KEYBOARD, "the keyboard reader"),
];

/// What `config` asks the daemon to run: the facts `Plan::of` starts sources from (the sound
/// scope, the camera watch and the keyboard layout are read from these same flags).
fn needs(config: &BarConfig) -> Needs {
    needs_of(&config.modules, &config.osd).or(config.auto.needs())
}

/// Why going from `before` to `after` needs the daemon to start again, in a phrase that follows
/// "so alpheus restarts": None when no source starts or stops and no source's own input changed.
pub fn restarts(before: &BarConfig, after: &BarConfig) -> Option<&'static str> {
    let (was, is) = (needs(before), needs(after));
    SOURCES
        .iter()
        .find_map(|(flag, start, stop)| match (was.contains(*flag), is.contains(*flag)) {
            (false, true) => Some(*start),
            (true, false) => Some(*stop),
            _ => None,
        })
        .or_else(|| kept_by_a_thread(before, after, is))
}

/// What a thread was started with and keeps for its whole life: the network thread's trusted
/// SSIDs and the battery thread's charge limit. No channel carries a new value to them, so the
/// daemon starts again and the start rule reads it (a source that stays running is told nothing).
fn kept_by_a_thread(before: &BarConfig, after: &BarConfig, is: Needs) -> Option<&'static str> {
    if before.auto.shield != after.auto.shield && is.contains(Needs::NETWORK) {
        return Some("to read the trusted Wi-Fi networks again");
    }
    // A charge limit needs the `battery` module (a check of the file), so the reader is there.
    (before.battery.charge_limit != after.battery.charge_limit).then_some("to ask UPower for the charge limit again")
}

#[cfg(test)]
mod tests;
