//! When a scan's deliveries are for the open launcher, and when a refused scan shows as an error.

use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher::state::origin::Origin;
use std::io;
use std::time::Duration;

/// How long a scan `spawn_scan` refused (`WouldBlock`) must have been
/// running before a reopen shows the "could not scan" message instead of
/// waiting quietly for it: a normal scan finishes well
/// under this (bounded file counts and depth); one still going past
/// it is more likely stuck (a hung NFS/FUSE mount) than merely slow, and
/// the daemon's own `REQUEST_DEADLINE` already uses the same order of
/// magnitude for "too long" elsewhere on this socket.
pub(super) const SCAN_STUCK_AFTER: Duration = Duration::from_secs(2);

/// A finished scan is for the open launcher if its generation is the open
/// one's (the normal case), or — a quick reopen while the previous open's
/// scan is still running: `spawn_scan` allows only one scan
/// at a time, so a reopen whose own attempt was refused (`WouldBlock`,
/// `launcher_open_apps`) never starts a second one — if the open launcher
/// has not received a catalog of its own yet, whatever arrives next can
/// only be that same in-flight scan's answer, whichever generation it
/// carries.
pub(super) fn catalog_is_current(open: Option<(u64, bool)>, generation: u64) -> bool {
    match open {
        Some((g, has_catalog)) => g == generation || !has_catalog,
        None => false,
    }
}

/// Whether a source delivery is for the open launcher: the catalog's rule (`catalog_is_current`),
/// on an app launcher only (a script menu has no use for entries).
///
/// Two narrow races remain, both harmless. An open with no entries yet adopts whatever delivery
/// comes first: if the previous open's run lands, then its own (a reopen after that run ended but
/// before it was delivered), the open takes both, the second replacing the first — the same
/// sources, read twice. And the scan thread's "the previous open's are still being read" log
/// assumes the refused thread is the later one: an earlier open's thread that lost the race to the
/// next open's (it delivered its apps, then stalled before claiming the run) logs it too, though
/// the run in flight is then the next open's — the one the open launcher adopts anyway. The log
/// can name the wrong open, never the entries shown.
pub(super) fn entries_are_current(open: Option<(u64, bool)>, takes_entries: bool, generation: u64) -> bool {
    takes_entries && catalog_is_current(open, generation)
}

/// Whether a scan refusal (`spawn_scan`'s `Err`) is shown as an error in the
/// box: any refusal other than `WouldBlock`, right away — `WouldBlock` only
/// once the scan it is waiting on has been running at least `SCAN_STUCK_AFTER`
/// (`running_for`, `None` when no scan is known to be in flight at all).
/// A quick close-then-reopen while a normal scan is still finishing must
/// look like nothing happened, not like a failure; one that has run
/// suspiciously long deserves to say so.
pub(crate) fn scan_refusal_is_an_error(kind: io::ErrorKind, running_for: Option<Duration>) -> bool {
    kind != io::ErrorKind::WouldBlock || running_for.is_some_and(|d| d >= SCAN_STUCK_AFTER)
}

/// Whether a scan's deliveries (catalog, entries) are for this model: by how the open began, not
/// by its current mode (`Origin`), so a `/` jump into the Tools menu and back keeps them; a
/// `--tools` open, a script menu, the calculator or the switcher take none.
pub(crate) fn takes_scan_deliveries(model: &Launcher) -> bool {
    model.origin == Origin::Apps
}
