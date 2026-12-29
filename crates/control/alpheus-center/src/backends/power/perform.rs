//! `Power`, the session actions and the power menu's rows as a backend performs them.

use alpheus_common::backends::result::BResult;
use alpheus_ipc::backends::power::action::PowerAction;

pub trait Power: Send + Sync {
    fn perform(&self, a: PowerAction) -> BResult<()>;
    /// The `[[power.entry]]` row at `i` (file order), as the bar's menu runs it.
    fn entry(&self, i: usize) -> BResult<()>;
}
