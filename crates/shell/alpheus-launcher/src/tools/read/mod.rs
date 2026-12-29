//! The Tools menu's reader of each entry's `state`, `choices_cmd` and the wallpaper folder.
//!
//! They are read on one short-lived thread, one job at a time, bounded in time, lines and bytes. A log note names
//! an entry by its position, never its name, command or output.

pub mod job_event;
pub mod spawn;
pub mod why;

#[cfg(test)]
mod tests;
