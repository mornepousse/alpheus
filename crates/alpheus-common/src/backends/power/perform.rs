//! `Power`, the session actions and the power menu's rows as a backend performs them.

use crate::backends::power::action::PowerAction;
use crate::backends::result::BResult;

pub trait Power: Send + Sync {
    fn perform(&self, a: PowerAction) -> BResult<()>;
    /// The `[[power.entry]]` row at `i` (file order), as the bar's menu runs it.
    fn entry(&self, i: usize) -> BResult<()>;
}
