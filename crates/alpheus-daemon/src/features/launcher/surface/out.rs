//! What the launcher's entries ask of the other features: an `Out` the root maps once.
//!
//! The root maps it in `map_launcher` (`startup/route/outs.rs`), so the box never reaches into
//! another feature.
//!
//! Never: name another feature's object here; say what is wanted, the root asks.
//!
//! See: docs/ARCHITECTURE.md ("Leaves").

use crate::shell::socket::pending::Pending;
use alpheus_common::launcher_ipc::reply::Reply;

/// The answer of a launcher entry. `Nothing` at rest.
#[must_use]
#[derive(Default)]
pub(crate) enum Out {
    #[default]
    Nothing,
    /// The Shield picker was answered and the box is closed: the chosen position (`reply`, among
    /// `ids`) runs `allow`, and the waiting client hears the answer.
    ShieldPicked { ids: Vec<(u32, String)>, reply: Reply, pending: Option<Pending> },
}
