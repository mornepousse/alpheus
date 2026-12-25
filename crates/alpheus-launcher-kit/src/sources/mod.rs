//! The launcher's command sources: a `[[sources]]` table's `list`, read once per open.
//!
//! It is read on the scan
//! thread (1 s, 2,000 lines, 256 KiB), its lines cleaned into entries, `run` built with the chosen
//! line as one argument. Nothing runs between opens or through a shell; no line reaches the log.
//!
//! See: docs/features/launcher.md and docs/decisions.md ("The launcher reads its command sources after the
//! apps, on the same thread", "A command source is bounded and cannot stall the launcher").

pub mod capture;
pub mod entries;
pub mod limits;
pub mod lines;
pub mod source_entry;
#[cfg(test)]
mod tests;

// The daemon's root names the entries through the role: a path into the role's file would be one more deep path.
pub use entries::Entries;
