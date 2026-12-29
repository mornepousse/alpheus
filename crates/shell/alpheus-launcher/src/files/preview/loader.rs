//! Quick Look's loader thread, one job at a time, and the model's side of it.
//!
//! The model's side is what to ask before a draw and which result to adopt.

use super::job::Job;
use super::loaded::Loaded;
use super::preview_content::{PreviewContent, load};
use super::preview_env::PreviewEnv;
use super::started::Started;
use crate::state::launcher::Launcher;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set while the loader thread runs: one at a time, so a stuck disk holds one thread, not one per key.
static LOADER_RUNNING: AtomicBool = AtomicBool::new(false);
const LOADER_THREAD: &str = "alpheus-preview";

/// Clears LOADER_RUNNING however the loader ends.
struct LoaderRunning;

impl Drop for LoaderRunning {
    fn drop(&mut self) {
        LOADER_RUNNING.store(false, Ordering::Release);
    }
}

/// Runs `job` on the loader thread, `deliver` getting its result; `Busy` and no thread while another
/// loader runs. The thread ends with its delivery.
pub fn spawn_loader(job: Job, deliver: impl FnOnce(Loaded) + Send + 'static) -> Started {
    spawn_with(job, load, deliver)
}

/// `spawn_loader` with the load injected (tests make it hang).
pub(super) fn spawn_with(
    job: Job,
    run: fn(&RecentFile, &PreviewEnv) -> PreviewContent,
    deliver: impl FnOnce(Loaded) + Send + 'static,
) -> Started {
    if LOADER_RUNNING.swap(true, Ordering::AcqRel) {
        return Started::Busy;
    }
    let running = LoaderRunning;
    let spawned = std::thread::Builder::new().name(LOADER_THREAD.into()).spawn(move || {
        // A panic is `Nothing` (no payload is read: it can quote a path).
        let content = catch_unwind(AssertUnwindSafe(|| run(&job.file, &job.env))).unwrap_or(PreviewContent::Nothing);
        // Cleared before `deliver`, for SCAN_RUNNING's reason (scan/mod.rs): the next request may race it.
        drop(running);
        deliver(Loaded { generation: job.generation, path: job.file.path, content });
    });
    // A failed spawn drops the closure, and with it `running`.
    if spawned.is_ok() { Started::Yes } else { Started::Failed }
}

/// Before a draw: asks `start` for the file the model wants (`preview_wants`; the pane shows an
/// ellipsis until the answer is adopted), or frees the content of one that is no longer the selection.
pub fn sync(model: &mut Launcher, env: &PreviewEnv, start: impl FnOnce(Job) -> Started) {
    let Some(i) = model.preview_wants() else { return model.release_preview_content() };
    let Some(file) = model.recent.as_ref().and_then(|r| r.get(i)).cloned() else { return };
    let Some(state) = model.preview.as_mut() else { return };
    state.generation += 1;
    let job = Job { generation: state.generation, file, env: env.clone() };
    state.loaded = Some((job.file.path.clone(), PreviewContent::Loading));
    if start(job.clone()) == Started::Failed {
        state.loaded = Some((job.file.path, PreviewContent::Nothing));
    }
}

/// A loader's result: adopted when it is the latest request's and the pane still waits for it;
/// else dropped, and the waiting request (if any) is started now; one that cannot be shows nothing.
/// Says whether the pane changed.
pub fn adopt(model: &mut Launcher, env: &PreviewEnv, got: Loaded, start: impl FnOnce(Job) -> Started) -> bool {
    let Some(state) = model.preview.as_mut().filter(|p| p.on) else { return false };
    let waiting = state.loaded.as_ref().filter(|(_, c)| *c == PreviewContent::Loading).map(|(p, _)| p.clone());
    let Some(path) = waiting else { return false };
    if got.generation == state.generation && got.path == path {
        state.loaded = Some((path, got.content));
        return true;
    }
    let generation = state.generation;
    let file = model.recent.as_ref().and_then(|r| r.iter().find(|f| f.path == path)).cloned();
    let started = file.map_or(Started::Failed, |file| start(Job { generation, file, env: env.clone() }));
    if started != Started::Failed {
        return false;
    }
    if let Some(state) = model.preview.as_mut() {
        state.loaded = Some((path, PreviewContent::Nothing));
    }
    true
}
