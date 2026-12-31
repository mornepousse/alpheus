//! The Keybindings level's disk: which dialect reads the session's compositor.
//!
//! It also has the one synchronous read of its config when the level opens.

use alpheus_common::process::compositor::Compositor;
use alpheus_launcher::tools::binds;
use alpheus_launcher::tools::binds::dialect::Dialect;
use alpheus_launcher::tools::binds::files::Files;
use std::io::Read;
use std::path::{Path, PathBuf};

/// At most this many entries of a folder `list` gives (an include glob's): the walk reads
/// `binds::limits::MAX_FILES` of them at most anyway.
const MAX_LISTED: usize = 256;

/// The disk, for `binds::load::load`: the Keybindings level's one read, synchronous, when it opens. A
/// path starting with `~` (Mango's `source=~/…`) is under `home`.
pub(crate) struct RealFiles {
    pub(crate) home: Option<PathBuf>,
}

/// The dialect of `binds/` that reads the session's compositor: Mango, Sway, Hyprland and niri;
/// none when no known compositor was detected (the Keybindings built-in then hides).
pub(crate) fn binds_dialect(c: Option<&Compositor>) -> Option<Dialect> {
    match c? {
        Compositor::Mango { .. } => Some(Dialect::Mango),
        Compositor::Sway { .. } => Some(Dialect::Sway),
        Compositor::Hyprland { .. } => Some(Dialect::Hyprland),
        Compositor::Niri { .. } => Some(Dialect::Niri),
    }
}

/// Why `--binds` is refused on this compositor: none for Mango, Sway, Hyprland and niri, the
/// documented text when no supported compositor is detected.
pub(crate) fn binds_refusal(c: Option<&Compositor>) -> Option<&'static str> {
    binds_dialect(c).is_none().then_some("no key bindings source for this compositor")
}

impl RealFiles {
    /// `path` with a leading `~` component replaced by the home folder (kept as is without one).
    fn expand(&self, path: &Path) -> PathBuf {
        match (path.strip_prefix("~"), &self.home) {
            (Ok(rest), Some(home)) => home.join(rest),
            _ => path.to_path_buf(),
        }
    }
}

impl Files for RealFiles {
    /// At most `max` bytes of a regular file. Opened without blocking and checked once open, so a
    /// FIFO, a device or a folder named in a config is refused, never waited on nor read forever.
    fn read(&self, path: &Path, max: usize) -> Option<String> {
        use std::os::unix::fs::OpenOptionsExt;
        let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY).open(self.expand(path)).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(u64::try_from(max).unwrap_or(u64::MAX)).read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The folder's entries, sorted (at most MAX_LISTED, the first by name): kept in a heap of
    /// MAX_LISTED while the folder is walked, so a huge folder never grows a list.
    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(self.expand(dir)) else { return Vec::new() };
        let mut first = std::collections::BinaryHeap::with_capacity(MAX_LISTED + 1);
        for path in entries.filter_map(|e| e.ok().map(|e| e.path())) {
            first.push(path);
            if first.len() > MAX_LISTED {
                // The greatest name goes: the heap keeps the first ones.
                first.pop();
            }
        }
        first.into_sorted_vec()
    }
}

/// The session's compositor's key bindings: `[tools] binds_files`, else its own config, read
/// through `files` (the one read of a Keybindings open). An unknown compositor reads nothing.
pub(crate) fn load_binds(
    compositor: Option<&Compositor>,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
    binds_files: &[String],
    files: &dyn Files,
) -> binds::Binds {
    let Some(dialect) = binds_dialect(compositor) else { return binds::Binds::default() };
    let roots = binds::roots::roots(dialect, var, binds_files);
    binds::load::load(dialect, &roots, files)
}
