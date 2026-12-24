//! `Finish`, how an attempt or a read of the blocked devices ended.

use crate::shield::state::reason::Reason;
use crate::shield::usb::Parsed;

/// How an attempt or a read ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    Switched(bool),
    SwitchFailed(bool, Reason),
    Allowed(u32, String),
    AllowFailed(u32, Reason),
    Listed(Parsed),
    ListFailed(Reason),
}
