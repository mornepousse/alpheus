//! `Class`, what applying a key's change costs.

/// How a change applies: **L** in place, **R** a surface or a reader rebuilt in place, **S** the
/// daemon restarts itself when the change starts or stops a source (else as L or R).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    InPlace,
    Rebuild,
    MayRestart,
}
