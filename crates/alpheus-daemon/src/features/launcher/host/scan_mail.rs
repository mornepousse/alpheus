//! The open launcher's scan, as mail: how the deliveries start and where each one lands.

use super::{entries_are_current, takes_scan_deliveries};
use crate::features::launcher::files::RecentFile;
use crate::features::launcher::files::preview::{Job, Loaded, PreviewEnv, Started, adopt, spawn_loader};
use crate::features::launcher::model::Launcher;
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
        Mail::Preview(loaded) => launcher_preview_mail(app, loaded),
        _ => {}
    }
}

/// An open's recent files, its delivery after the apps: adopted under `entries_are_current`'s
/// rule (its own generation, or none yet), else dropped.
pub fn launcher_files(app: &mut App, generation: u64, files: Vec<RecentFile>) {
    app.launcher_guarded("files", move |app| {
        let adopted = app.launcher.as_mut().is_some_and(|open| adopt_files(&mut open.model, open.generation, generation, files));
        if adopted {
            app.launcher_redraw();
        } else {
            crate::memory::release_memory();
        }
    });
}

/// Gives `files` (a delivery of `generation`) to `model`, the open of `open_generation`, when
/// `entries_are_current` says it is for it; says whether it did (else they are dropped).
pub(super) fn adopt_files(model: &mut Launcher, open_generation: u64, generation: u64, files: Vec<RecentFile>) -> bool {
    let open = Some((open_generation, model.recent.is_some()));
    if !entries_are_current(open, takes_scan_deliveries(model), generation) {
        return false;
    }
    model.set_recent(files);
    true
}

/// Quick Look's loader finished: the result is adopted by the open launcher whose pane waits for it,
/// else dropped; a stale one starts the next load (`preview::adopt`). Nothing starts with the box closed.
fn launcher_preview_mail(app: &mut App, loaded: Loaded) {
    app.launcher_guarded("preview", move |app| {
        let (Some(tx), Some(env)) = (app.mail.clone(), PreviewEnv::from_env(|k| std::env::var_os(k))) else { return };
        let adopted = app.launcher.as_mut().is_some_and(|o| adopt(&mut o.model, &env, loaded, |job| start_loader(job, tx)));
        if adopted {
            app.launcher_redraw();
        }
    });
}

/// A loader for `job`, its result mailed to the loop.
pub fn start_loader(job: Job, tx: channel::Sender<Mail>) -> Started {
    spawn_loader(job, move |loaded| {
        let _ = tx.send(Mail::Preview(loaded));
    })
}
