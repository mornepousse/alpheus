//! `Radio`, one kill switch as sysfs gives it.

use super::kind::Kind;

/// One switch: its type, blocked by software (`rfkill block`) and by hardware (a kill switch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Radio {
    pub kind: Kind,
    pub soft: bool,
    pub hard: bool,
}
