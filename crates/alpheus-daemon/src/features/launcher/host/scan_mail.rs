//! The open launcher's scan, as mail: how the deliveries start and where each one lands.

use super::{entries_are_current, takes_scan_deliveries};
use crate::features::launcher::files::RecentFile;
use crate::features::launcher::scan::{self, ScanEnv, SourcePlan};
use crate::startup::Mail;
use crate::wayland::App;
use smithay_client_toolkit::reexports::calloop::channel;
use std::io;

/// Starts the scan of an open: its deliveries go to the loop as mail, tagged with `generation`.
pub(super) fn start_scan(env: ScanEnv, plan: Option<SourcePlan>, tx: channel::Sender<Mail>, generation: u64) -> io::Result<()> {
    let (entries_tx, files_tx) = (tx.clone(), tx.clone());
    scan::spawn_scan(
        env,
        plan,
        move |catalog| {
            let _ = tx.send(Mail::Catalog { generation, catalog });
        },
        move |entries| {
            let _ = entries_tx.send(Mail::Entries { generation, entries });
        },
        move |files| {
            let _ = files_tx.send(Mail::Files(generation, files));
        },
    )
}

/// One delivery of the open launcher's scan (`Mail::Catalog`, `Mail::Files`, `Mail::Entries`).
pub fn launcher_scan_mail(app: &mut App, mail: Mail) {
    match mail {
        Mail::Catalog { generation, catalog } => app.launcher_catalog(generation, catalog),
        Mail::Entries { generation, entries } => app.launcher_entries(generation, entries),
        Mail::Files(generation, files) => launcher_files(app, generation, files),
        _ => {}
    }
}

/// An open's recent files, its delivery after the apps: adopted under `entries_are_current`'s
/// rule (its own generation, or none yet), else dropped.
pub fn launcher_files(app: &mut App, generation: u64, files: Vec<RecentFile>) {
    app.launcher_guarded("files", move |app| {
        let open = app.launcher.as_ref().map(|o| (o.generation, o.model.recent.is_some()));
        let takes = app.launcher.as_ref().is_some_and(|o| takes_scan_deliveries(&o.model));
        if !entries_are_current(open, takes, generation) {
            drop(files);
            crate::memory::release_memory();
            return;
        }
        if let Some(open) = app.launcher.as_mut() {
            open.model.set_recent(files);
        }
        app.launcher_redraw();
    });
}
