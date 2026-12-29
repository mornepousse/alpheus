//! `Delivery`, where a capture goes, and under what name.
//!
//! Never: hold a frame or a buffer.
//! See: docs/features/captures.md

use crate::request::job::Job;
use alpheus_common::exec::argv::Argv;
use std::path::Path;

/// Where a capture goes, and under what name.
pub struct Delivery<'a> {
    pub job: Job,
    /// `launcher.toml`'s `copy`: the program and its arguments; empty: no copy command.
    pub copy: Option<&'a Argv>,
    /// Where `Goal::Save` writes, made when missing; None: no folder could be chosen (no home to
    /// anchor the default), and a save fails rather than land in the working directory.
    pub save_dir: Option<&'a Path>,
    /// The dated name a save takes (`paths::file_name`).
    pub file_name: String,
    /// The private folder of the copy's file (`$XDG_RUNTIME_DIR/alpheus`).
    pub temp_dir: &'a Path,
    /// For an annotation or a recognition: the name, in `temp_dir`, of the image the tool opens
    /// (`tools::ToolFiles::input`).
    pub tool_input: Option<&'a str>,
}
