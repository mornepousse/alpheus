//! The settings' pure half: the saved file, its values, and what a change does.
//! That is the file and its values (`file`), their laying over `bar.toml`
//! (`overlay`), what a change restarts (`class`), and the launcher's and the theme's keys as their
//! own files read them (`launcher`, `theme`). No loop, no `App`: the daemon's `features/settings/` is the glue.

pub mod class;
pub mod file;
pub mod launcher;
pub mod overlay;
pub mod saved;
pub mod theme;

#[cfg(test)]
mod tests;
