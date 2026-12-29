//! `SysAirplane`, the airplane switch on the rfkill tree and the `rfkill` tool.

use crate::backends::airplane::AirplaneMode;
use alpheus_common::backends::result::{BResult, run_ok};
use alpheus_common::exec::executor::Executor;
use alpheus_common::radios::quick_argv::airplane_argv;
use alpheus_common::radios::rfkill::{self, airplane::Airplane};
use std::path::PathBuf;
use std::sync::Arc;

/// The sysfs reader and the `rfkill` tool.
pub struct SysAirplane {
    exec: Arc<dyn Executor>,
    rfkill_dir: PathBuf,
    shown: bool,
}

impl SysAirplane {
    /// `shown` is `[quick] airplane`: `false` reads nothing at all.
    pub fn new(exec: Arc<dyn Executor>, rfkill_dir: PathBuf, shown: bool) -> Self {
        SysAirplane { exec, rfkill_dir, shown }
    }
}

impl AirplaneMode for SysAirplane {
    fn read(&self) -> BResult<Option<Airplane>> {
        if !self.shown {
            return Ok(None);
        }
        Ok(rfkill::read(&self.rfkill_dir).map(|r| r.state()))
    }

    fn set(&self, block: bool) -> BResult<()> {
        let argv = airplane_argv(block);
        let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        run_ok(&*self.exec, &argv[0], &args).map(|_| ())
    }
}
