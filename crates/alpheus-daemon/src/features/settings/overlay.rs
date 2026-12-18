//! The saved values laid over `bar.toml`'s configuration at start, one key at a time in the table's
//! order, each through the very checks of the file (`config::assemble`): a value that no longer
//! passes (a bound moved, a module gone) is dropped alone and reported by key.

use super::file::Saved;
use crate::config::{BarConfig, Raw, finish, set_key};
use alpheus_common::settings::keys::{File, KEYS};

/// A saved value that was not applied, and the words of the check that refused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    pub key: &'static str,
    pub words: String,
}

/// `base` with the saved bar keys laid over it, and the keys that did not pass. The launcher's and
/// the theme's keys are laid over their own files by their own readers.
pub fn overlay(base: &BarConfig, saved: &Saved) -> (BarConfig, Vec<Stale>) {
    let mut config = base.clone();
    let mut stale = Vec::new();
    for key in KEYS.iter().filter(|k| k.file == File::Bar) {
        let Some(value) = saved.get(key) else { continue };
        let mut raw = Raw::from_config(&config);
        match set_key(&mut raw, key.path, value.clone()).and_then(|()| finish(raw)) {
            Ok(next) => config = next,
            Err(words) => stale.push(Stale { key: key.path, words }),
        }
    }
    (config, stale)
}
