//! `Loaded`, a loader's result mailed to the loop.

use super::preview_content::PreviewContent;

/// A loader's result, mailed to the loop (`Mail::Preview`).
#[derive(Debug)]
pub struct Loaded {
    pub generation: u64,
    pub path: String,
    pub content: PreviewContent,
}
