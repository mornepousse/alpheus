//! The temporary files a save left behind when its process died, removed at the next save.

use std::fs;
use std::path::Path;

/// `"<name>.tmp-<pid>"` files left by a process that died between its write
/// and its rename (only ours and those of running processes are kept).
pub(super) fn remove_stale_temporaries(dir: &Path, name: &str) {
    remove_stale_with_prefix(dir, &format!("{name}.tmp-"));
}

/// The files of `dir` named `<prefix><pid>` whose process is gone (not this one, not a running one)
/// removed: the leftovers of a crash between a write and its rename.
pub fn remove_stale_with_prefix(dir: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let file = e.file_name();
        let Some(pid) = file.to_str().and_then(|f| f.strip_prefix(prefix)) else { continue };
        let dead = pid.parse::<u32>().is_ok_and(|p| p != std::process::id() && !Path::new(&format!("/proc/{p}")).exists());
        if dead {
            let _ = fs::remove_file(e.path());
        }
    }
}
