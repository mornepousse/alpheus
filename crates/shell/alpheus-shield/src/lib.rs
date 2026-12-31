//! The Shield family's pure halves, one module per leaf: Shield mode and the automatic behaviours.
//!
//! Shield mode's model, worker and USB listing, and the automatic behaviours' machines (power saving, Shield on an untrusted Wi-Fi, smart audio, the night light).
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod auto;
pub mod shield;
