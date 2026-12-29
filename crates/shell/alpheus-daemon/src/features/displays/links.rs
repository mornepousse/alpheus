//! `DisplayLinks`: which heads are DisplayLink screens, read from the DRM folder once per new head.

use alpheus_displays::model::head::Head;
use std::path::Path;

/// Entries of `drm_dir` looked at, at most (a machine has a handful).
const MAX_DRM_ENTRIES: usize = 512;

/// The DisplayLink flag of each head, read once per new head name (`is_displaylink` is
/// injected for the tests).
#[derive(Debug, Default)]
pub(crate) struct DisplayLinks {
    /// The heads of the last `done`, with their flag.
    known: Vec<(String, bool)>,
}

/// Whether the connector `name` is on a DRM card driven by `evdi` (DisplayLink): the
/// `card<N>-<name>` entry of `drm_dir` whose card's driver link names `evdi`. On sysfs the
/// connector's `device` is its card, whose `device/driver` is the driver; a `device/driver`
/// right under the connector is accepted too. Links are read, never followed into files.
pub(crate) fn is_displaylink(drm_dir: &Path, name: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(drm_dir) else { return false };
    // `flatten` skips the entries that could not be read.
    for entry in entries.flatten().take(MAX_DRM_ENTRIES) {
        let file_name = entry.file_name();
        let Some(entry_name) = file_name.to_str() else { continue };
        if connector_of(entry_name) != Some(name) {
            continue;
        }
        for link in ["device/device/driver", "device/driver"] {
            let Ok(target) = std::fs::read_link(entry.path().join(link)) else { continue };
            let Some(driver) = target.file_name() else { continue };
            if driver.to_string_lossy().ends_with("evdi") {
                return true;
            }
        }
    }
    false
}

/// The connector of a `card<N>-<connector>` entry.
fn connector_of(entry: &str) -> Option<&str> {
    let rest = entry.strip_prefix("card")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    // The digits are ASCII, so `digits` is a character boundary and the slice cannot panic.
    let connector = rest[digits..].strip_prefix('-')?;
    if connector.is_empty() {
        return None;
    }
    Some(connector)
}

impl DisplayLinks {
    /// Sets `displaylink` on every head; only a name not in the last `done` is read.
    pub(crate) fn mark(&mut self, heads: &mut [Head], mut read: impl FnMut(&str) -> bool) {
        let mut known = Vec::with_capacity(heads.len());
        for h in heads.iter_mut() {
            h.displaylink = match self.known.iter().find(|(n, _)| *n == h.name) {
                Some(&(_, flag)) => flag,
                None => read(&h.name),
            };
            known.push((h.name.clone(), h.displaylink));
        }
        self.known = known;
    }
}
