//! `SysKbd`, the keyboard backlight read from sysfs and set with `brightnessctl --class=leds`.

use crate::backends::kbd::KbdBacklight;
use alpheus_common::backends::result::{BResult, run_ok};
use alpheus_common::exec::executor::Executor;
use alpheus_common::radios::kbd_backlight::{Kbd, find};
use alpheus_common::radios::quick_argv::kbd_argv;
use std::path::PathBuf;
use std::sync::Arc;

pub struct SysKbd {
    exec: Arc<dyn Executor>,
    dir: PathBuf,
    shown: bool,
}

impl SysKbd {
    /// `dir` is `[quick] kbd_backlight_dir`, `shown` is `[quick] kbd_backlight`.
    pub fn new(exec: Arc<dyn Executor>, dir: PathBuf, shown: bool) -> Self {
        SysKbd { exec, dir, shown }
    }
}

impl KbdBacklight for SysKbd {
    fn read(&self) -> BResult<Option<Kbd>> {
        Ok(if self.shown { find(&self.dir) } else { None })
    }

    fn set(&self, device: &str, level: u8) -> BResult<()> {
        let argv = kbd_argv(device, level);
        let args: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        run_ok(&*self.exec, &argv[0], &args).map(|_| ())
    }
}
