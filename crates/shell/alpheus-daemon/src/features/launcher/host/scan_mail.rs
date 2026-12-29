//! The open launcher's scan, as mail: how the deliveries start and where each one lands.

use super::scan_rules::{catalog_is_current, entries_are_current, takes_scan_deliveries};
use crate::startup::mail::Mail;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_launcher::files::preview::job::Job;
use alpheus_launcher::files::preview::loaded::Loaded;
use alpheus_launcher::files::preview::loader::{adopt, spawn_loader};
use alpheus_launcher::files::preview::preview_env::PreviewEnv;
use alpheus_launcher::files::preview::started::Started;
use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use alpheus_launcher_kit::scan;
use alpheus_launcher_kit::scan::catalog::Catalog;
use alpheus_launcher_kit::scan::scan_env::ScanEnv;
use alpheus_launcher_kit::scan::source_plan::SourcePlan;
use alpheus_launcher_kit::sources::entries::Entries;
use smithay_client_toolkit::reexports::calloop::channel;
use std::io;

/// Starts the scan of an open: its deliveries go to the loop as mail, tagged with `generation`.
pub(super) fn start_scan(env: ScanEnv, plan: Option<SourcePlan>, tx: channel::Sender<Mail>, generation: u64) -> io::Result<()> {
    let (entries_tx, files_tx) = (tx.clone(), tx.clone());
    scan::spawn::spawn_scan(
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
        Mail::Catalog { generation, catalog } => launcher_catalog(app, generation, catalog),
        Mail::Entries { generation, entries } => launcher_entries(app, generation, entries),
        Mail::Files(generation, files) => launcher_files(app, generation, files),
        Mail::Preview(loaded) => launcher_preview_mail(app, loaded),
        _ => {}
    }
}

/// An open's catalog: adopted by the open app launcher it is for (`adopt_catalog`), else dropped and
/// its pages given back. At most one scan runs at a time (`scan::spawn_scan`): whatever arrives,
/// the one it was in flight for is now done.
fn launcher_catalog(app: &mut App, generation: u64, catalog: Catalog) {
    app.scan_started = None;
    app.launcher_guarded("catalog", move |app| {
        if app.launcher.as_mut().is_some_and(|open| adopt_catalog(&mut open.model, open.generation, generation, catalog)) {
            app.launcher_redraw();
        } else {
            alpheus_paint::memory::release_memory();
        }
    });
}

/// An open's source entries, its second delivery: adopted under `entries_are_current`, else
/// dropped. One log line when adopted: how many, how long after the request, never a line.
fn launcher_entries(app: &mut App, generation: u64, entries: Entries) {
    app.launcher_guarded("entries", move |app| {
        let Some(open) = app.launcher.as_mut() else {
            alpheus_paint::memory::release_memory();
            return;
        };
        let (count, waited) = (entries.items.len(), open.requested_at.elapsed().as_millis());
        if adopt_entries(&mut open.model, open.generation, generation, entries) {
            log(&format!("launcher sources: {count} entries, {waited} ms after the request"));
            app.launcher_redraw();
        } else {
            alpheus_paint::memory::release_memory();
        }
    });
}

/// Gives `catalog` (a delivery of `generation`) to `model`, the open of `open_generation`, when
/// `catalog_is_current` says it is for it and the open takes scan deliveries; says whether it did.
pub(super) fn adopt_catalog(model: &mut Launcher, open_generation: u64, generation: u64, catalog: Catalog) -> bool {
    let open = Some((open_generation, model.catalog.is_some()));
    if !takes_scan_deliveries(model) || !catalog_is_current(open, generation) {
        return false;
    }
    model.set_catalog(catalog);
    true
}

/// Gives `entries` to `model` under `entries_are_current`'s rule; says whether it did.
pub(super) fn adopt_entries(model: &mut Launcher, open_generation: u64, generation: u64, entries: Entries) -> bool {
    let open = Some((open_generation, model.entries.is_some()));
    if !entries_are_current(open, takes_scan_deliveries(model), generation) {
        return false;
    }
    model.set_entries(entries);
    true
}

/// An open's recent files, its delivery after the apps: adopted under `entries_are_current`'s
/// rule (its own generation, or none yet), else dropped.
pub fn launcher_files(app: &mut App, generation: u64, files: Vec<RecentFile>) {
    app.launcher_guarded("files", move |app| {
        let adopted = app.launcher.as_mut().is_some_and(|open| adopt_files(&mut open.model, open.generation, generation, files));
        if adopted {
            app.launcher_redraw();
        } else {
            alpheus_paint::memory::release_memory();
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
/// else dropped; a stale one starts the next load (`preview::loader::adopt`). Nothing starts with the box closed.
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
