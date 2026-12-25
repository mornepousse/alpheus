//! Recent files and folders (GTK's `recently-used.xbel`) and what is known of each entry.
//!
//! They are read at each open of the launcher on the
//! scan thread. Nothing here is resident while the box is closed.

pub mod file_facts;
pub mod file_kind;
pub mod md5;
pub mod mounts;
pub mod recent;
pub mod recent_file;
pub mod recent_plan;
pub mod stat;
#[cfg(test)]
mod tests;
pub mod xbel;

// The daemon's root names the recent file through its role: a path into the role's file would be one more deep path.
pub use recent_file::RecentFile;
