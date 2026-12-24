//! `CloseReason`, the reason `NotificationClosed` carries.

/// `NotificationClosed`'s reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Expired = 1,
    Dismissed = 2,
    Closed = 3,
}
