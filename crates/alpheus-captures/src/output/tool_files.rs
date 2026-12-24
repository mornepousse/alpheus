//! `ToolFiles`, the private files of one tool run.
//!
//! Never: follow a link, or remove a file that is not its own; log, or panic.
//! See: docs/features/captures.md

use crate::output::tools::Tool;
use alpheus_base::files::state_file::remove_private;
use std::path::{Path, PathBuf};

/// The private files of one tool run, by name in `dir`: the image handed to the tool, and what it
/// gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolFiles {
    pub dir: PathBuf,
    pub input: String,
    pub output: String,
}

impl ToolFiles {
    /// The files of capture `n`'s run of `tool`, in the private folder `dir`.
    pub fn new(dir: &Path, n: u64, tool: Tool) -> ToolFiles {
        let output = match tool {
            Tool::Annotate => format!("capture-{n}-out.png"),
            Tool::Ocr => format!("capture-{n}.txt"),
        };
        ToolFiles { dir: dir.to_path_buf(), input: format!("capture-{n}.png"), output }
    }

    pub fn input_path(&self) -> PathBuf {
        self.dir.join(&self.input)
    }

    pub fn output_path(&self) -> PathBuf {
        self.dir.join(&self.output)
    }

    /// Both files removed, best effort (a run given up, or a daemon stopping).
    pub fn remove(&self) {
        let _ = remove_private(&self.dir, &self.input);
        let _ = remove_private(&self.dir, &self.output);
    }
}
