//! `Request`, what the `App` asks the worker.

use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;

/// What the `App` asks of the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Refresh(Vec<Domain>),
    Do(Op),
    Diag(DiagRead),
}
