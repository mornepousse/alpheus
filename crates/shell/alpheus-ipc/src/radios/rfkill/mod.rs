//! The radios' kill switches, read from the rfkill tree of sysfs.
//!
//! They are read when the quick panel opens (or 300 ms after a radio command)
//! and when the control center's Network tab is shown:
//! at most `MAX_ENTRIES` entries `<rfkill_dir>/rfkill*/{type,soft,hard}`, each a short word or a
//! `0`/`1`. Only the Wi-Fi, Bluetooth and WWAN switches count (`Kind`); a GPS, NFC or UWB one is
//! left alone. Read only and capped (`read_capped`); never watched, never written: `rfkill
//! block|unblock wlan bluetooth wwan` changes them (`quick_argv::airplane_argv`).
//!
//! Never:
//! - write a switch, open `/dev/rfkill`, watch the switches or run a command (`the_tray_spawns_no_thread`
//!   has this file on its `NO_THREAD_NOR_COMMAND` list, `the_radio_readers_only_read` lists it);
//! - count a hard-blocked radio as one airplane mode can switch: a kill switch wins;
//! - panic on what sysfs says (clippy denies `unwrap`, `expect` and `panic!`, see the crate's
//!   `lib.rs`).
//!
//! See: docs/features/quick-settings.md (the airplane mode row), docs/features/control-center.md,
//! docs/configuration.md (`[quick] airplane`, `rfkill_dir`). Callers: the daemon's quick panel
//! (`quick/app/mod.rs`) and the control center.

pub mod airplane;
pub mod kind;
pub mod radio;

use super::sysfs::plain;
use airplane::Airplane;
use alpheus_common::theme::settings::read_capped;
use kind::Kind;
use radio::Radio;
use std::path::Path;

/// Entries of the rfkill directory looked at, at most (a laptop lists two to four).
pub const MAX_ENTRIES: usize = 32;

/// The switches of the three kinds, never empty (`read` gives None instead).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Radios(pub Vec<Radio>);

impl Radios {
    /// The radios rfkill can switch are those not hard-blocked: none of them, `HardBlocked`; all of
    /// them soft-blocked, `On`; else `Off`.
    pub fn state(&self) -> Airplane {
        let mut usable = self.0.iter().filter(|r| !r.hard).peekable();
        if usable.peek().is_none() {
            return Airplane::HardBlocked;
        }
        if usable.all(|r| r.soft) { Airplane::On } else { Airplane::Off }
    }
}

/// `0` or `1`, a trailing newline allowed; None for anything else.
fn flag(path: &Path) -> Option<bool> {
    match read_capped(path).ok()?.trim_end_matches('\n') {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

/// One entry under `dir`: None when it is not a switch of the three kinds or a file does not read.
fn radio(dir: &Path, name: &str) -> Option<Radio> {
    if !plain(name) || !name.starts_with("rfkill") {
        return None;
    }
    let d = dir.join(name);
    let kind = Kind::of(read_capped(&d.join("type")).ok()?.trim_end_matches('\n'))?;
    Some(Radio { kind, soft: flag(&d.join("soft"))?, hard: flag(&d.join("hard"))? })
}

/// The Wi-Fi, Bluetooth and WWAN switches under `dir` (at most `MAX_ENTRIES` entries looked at);
/// None without one, which hides the row.
pub fn read(dir: &Path) -> Option<Radios> {
    let radios: Vec<Radio> = std::fs::read_dir(dir)
        .ok()?
        .take(MAX_ENTRIES)
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| radio(dir, &n))
        .collect();
    (!radios.is_empty()).then_some(Radios(radios))
}
