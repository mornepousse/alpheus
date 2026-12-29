//! Quick Look: what the preview pane shows for a recent file. An existing freedesktop thumbnail
//! (`$XDG_CACHE_HOME/thumbnails/{x-large,large,normal}/<md5 of the URI>.png`, decoded with the `png` crate the
//! daemon already has, never a new decoder), else the head of a text file. Nothing here makes a thumbnail.
//!
//! Everything read is bounded and untrusted: the thumbnail's size, dimensions and decoded bytes are
//! capped before anything is allocated, a cache that lies on or goes through a network mount is not
//! touched, a text head is read from a regular file only. A refusal is `Nothing`; no log carries a path.
//!
//! The reads run on one short-lived loader thread (`spawn_loader`), never on the event loop: a
//! spun-down or dying disk stalls the loader, not the bar. See "Quick Look loads off the loop" in
//! `docs/decisions.md`.

pub mod job;
pub mod loaded;
pub mod loader;
#[cfg(test)]
mod loader_tests;
pub mod preview_content;
pub mod preview_env;
pub mod preview_state;
mod regular;
pub mod started;
#[cfg(test)]
mod tests;
pub mod thumb;
