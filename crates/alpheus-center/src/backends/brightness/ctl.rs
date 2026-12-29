//! `BrightnessCtl`, the screen brightness read and set with `brightnessctl`.

use crate::backends::brightness::{Brightness, MIN_PERCENT};
use alpheus_common::backends::error::unparsable;
use alpheus_common::backends::result::{BResult, run_ok};
use alpheus_common::exec::executor::Executor;
use std::sync::Arc;

const TOOL: &str = "brightnessctl";

pub struct BrightnessCtl {
    exec: Arc<dyn Executor>,
}

impl BrightnessCtl {
    pub fn new(exec: Arc<dyn Executor>) -> Self {
        BrightnessCtl { exec }
    }
}

impl Brightness for BrightnessCtl {
    fn get(&self) -> BResult<u8> {
        parse_machine(&run_ok(&*self.exec, TOOL, &["-m", "--class=backlight", "info"])?)
    }

    fn set(&self, percent: u8) -> BResult<()> {
        let p = percent.clamp(MIN_PERCENT, 100);
        run_ok(&*self.exec, TOOL, &["--class=backlight", "set", &format!("{p}%")]).map(|_| ())
    }
}

/// `intel_backlight,backlight,3879,20%,19393`: current and maximum.
pub fn parse_machine(out: &str) -> BResult<u8> {
    let line = out.lines().next().ok_or_else(|| unparsable(TOOL, "empty output"))?;
    let f: Vec<&str> = line.split(',').collect();
    if f.len() < 5 {
        return Err(unparsable(TOOL, format!("{} fields instead of 5", f.len())));
    }
    let cur: u64 = f[2].trim().parse().map_err(|_| unparsable(TOOL, format!("value `{}`", f[2])))?;
    let max: u64 = f[4].trim().parse().map_err(|_| unparsable(TOOL, format!("maximum `{}`", f[4])))?;
    if max == 0 {
        return Err(unparsable(TOOL, "zero maximum"));
    }
    Ok(((cur * 100 + max / 2) / max).min(100) as u8)
}
