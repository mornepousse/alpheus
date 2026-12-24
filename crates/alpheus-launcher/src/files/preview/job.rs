//! `Job`, one file handed to the preview's loader.

use super::preview_env::PreviewEnv;
use alpheus_launcher_kit::files::recent_file::RecentFile;

/// One file for the loader: its generation, the file and where to look.
#[derive(Debug, Clone)]
pub struct Job {
    pub generation: u64,
    pub file: RecentFile,
    pub env: PreviewEnv,
}
