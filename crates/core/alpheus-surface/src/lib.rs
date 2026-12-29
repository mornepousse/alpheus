//! What a layer-shell surface of alpheus shares: the pieces the bar and the lock both use.
//!
//! The cell grid and the painting of it and of a boxed surface, the keys a surface understands,
//! the deadline timer on its loop and the retired Wayland objects that must not be dropped inside
//! a dispatch. What a surface does with them is decided by its program (the bar, the lock): this
//! crate is only the parts.
//!
//! Never:
//! - depend on a message bus, a terminal UI or a command (its guardrail is in the daemon's tests);
//! - start a thread, watch an fd or run a command; the one timer is `deadline`'s;
//! - read `bar.toml`: what it needs from the configuration its callers pass in.
//!
//! See: docs/ARCHITECTURE.md ("Crates").

pub mod boxed;
pub mod deadline;
pub mod grid;
pub mod keys;
pub mod paint;
pub mod retired;
