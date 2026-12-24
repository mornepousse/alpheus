//! The focus timer's steps that need no app: the effects and log lines of an end, the load of the saved
//! state, the shutdown's step and its lock hold, and the commands it spawns.
//!
//! Never: wait for the sound or the power off command, log a command or a path, or panic.
//! See: docs/features/timer.md

pub mod deadline;
pub mod dropped;
pub mod due;
pub mod effects;
pub mod hold;
pub mod lines;
pub mod load_ctx;
pub mod loaded;
pub mod power_off;
