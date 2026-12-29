//! The small decisions around an open: the order of a failed pool, the history path, the scan's `$PATH`.

use super::*;

/// The order `launcher_open` follows when its pool allocation fails: the
/// reply (if a client is waiting) goes out first; `model` — an argument,
/// otherwise alive until `launcher_open` itself returns — is dropped next,
/// since the failed attempt may still have allocated scratch (the ranker's
/// matrices, a catalog); `release` (`alpheus_paint::memory::release_memory`,
/// malloc_trim) runs LAST, so it actually sees those pages freed instead of
/// running while `model` still holds them.
/// Pulled out so the order itself is tested, without a real pool, model or
/// `Pending`.
pub(crate) fn pool_failure_order(reply: impl FnOnce(), drop_model: impl FnOnce(), release: impl FnOnce()) {
    reply();
    drop_model();
    release();
}

/// Some(path) unless the history is disabled (`history = 0`).
pub(crate) fn history_path_for(config: &LauncherConfig, state_dir: &Path) -> Option<PathBuf> {
    (config.history > 0).then(|| history::history_path(state_dir))
}

/// The scan's $PATH, read at open: `ScanEnv::from_env` only reads the
/// environment (no filesystem walk — the directory scan proper runs on its
/// own thread, asynchronously), so the app launcher's preview can show a
/// command's resolved path from the very first frame, before the scan has
/// even delivered its catalog. A script menu runs nothing (`sh -c`, the
/// focus template and the scan's own commands never apply to it): no $PATH
/// is read for it.
pub(crate) fn open_path_dirs(script: bool, var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    if script { Vec::new() } else { ScanEnv::from_env(var).path_dirs }
}
