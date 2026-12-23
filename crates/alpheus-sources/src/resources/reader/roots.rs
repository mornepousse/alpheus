//! `Roots`, where the reader looks: the root, the home, the filesystem call.

use crate::resources::reader::stat_fs::StatFs;
use std::path::PathBuf;

/// Where the reader looks: `root` is "/" in the daemon and a temporary tree in tests, `home` the
/// directory whose filesystem the disk figure measures (None: no figure), `statfs` the call.
pub struct Roots {
    pub root: PathBuf,
    pub home: Option<PathBuf>,
    pub statfs: StatFs,
}
