//! The keyboard backlight of the control center's Home tab: the LED read from sysfs, a level set
//! with `brightnessctl --class=leds`.
//!
//! The read is `radios::kbd_backlight::find` (the panel's own), the command is
//! `quick_argv::kbd_argv` (the panel's own); `[quick] kbd_backlight = false` hides the row and the
//! LED is then never read.
//!
//! Never:
//! - write sysfs: `brightnessctl` is the interface;
//! - take a level from anywhere but the LED's own range: the caller passes one it stepped over
//!   `Kbd::stepped`;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/features/quick-settings.md (the keyboard backlight row).

use super::{BResult, run_ok};
use crate::exec::Executor;
use crate::radios::kbd_backlight::{Kbd, find};
use crate::radios::quick_argv::kbd_argv;
use std::path::PathBuf;
use std::sync::Arc;

pub trait KbdBacklight: Send + Sync {
    /// The backlight, or None when there is none (no LED, or `[quick] kbd_backlight = false`).
    fn read(&self) -> BResult<Option<Kbd>>;
    /// Sets `device`'s own level (0 allowed).
    fn set(&self, device: &str, level: u8) -> BResult<()>;
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;
    use crate::temp_path::TempPath;

    fn led(root: &TempPath, name: &str, level: &str, max: &str) {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("brightness"), level).unwrap();
        std::fs::write(root.join(name).join("max_brightness"), max).unwrap();
    }

    fn kbd(root: &TempPath, shown: bool) -> SysKbd {
        SysKbd::new(Arc::new(FakeExecutor::new()), root.to_path_buf(), shown)
    }

    #[test]
    fn kbd_follows_the_led() {
        let root = TempPath::dir("kbd-follows");
        assert_eq!(kbd(&root, true).read(), Ok(None), "no LED: hidden");
        led(&root, "input0::capslock", "0\n", "1\n");
        assert_eq!(kbd(&root, true).read(), Ok(None), "a capslock LED is no backlight");
        led(&root, "tpacpi::kbd_backlight", "1\n", "2\n");
        assert_eq!(kbd(&root, true).read(), Ok(Some(Kbd { device: "tpacpi::kbd_backlight".into(), level: 1, max: 2 })));
        // `[quick] kbd_backlight = false`: hidden, the LED there or not.
        assert_eq!(kbd(&root, false).read(), Ok(None));
    }

    #[test]
    fn the_slider_runs_brightnessctl_on_the_led() {
        let fake = Arc::new(FakeExecutor::new());
        for level in [0, 2] {
            fake.ok(&format!("brightnessctl --class=leds --device=tpacpi::kbd_backlight set {level}"), "");
        }
        let k = SysKbd::new(fake.clone(), PathBuf::from("/nowhere"), true);
        k.set("tpacpi::kbd_backlight", 2).unwrap();
        k.set("tpacpi::kbd_backlight", 0).unwrap();
        assert_eq!(
            fake.calls(),
            [
                "brightnessctl --class=leds --device=tpacpi::kbd_backlight set 2",
                "brightnessctl --class=leds --device=tpacpi::kbd_backlight set 0"
            ]
        );
    }
}
