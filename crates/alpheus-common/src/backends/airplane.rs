//! Airplane mode: the radios' soft-blocks read from the rfkill tree, and the panel's own
//! `rfkill block|unblock wlan bluetooth wwan` to change them.
//!
//! Never:
//! - write to the rfkill tree: it is read, the tool changes it;
//! - build a command line the quick panel does not (`quick_argv::airplane_argv` is the one place);
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md (Network), docs/features/quick-settings.md.

use super::{BResult, run_ok};
use crate::exec::Executor;
use crate::radios::quick_argv::airplane_argv;
use crate::radios::rfkill::{self, airplane::Airplane};
use std::path::PathBuf;
use std::sync::Arc;

pub trait AirplaneMode: Send + Sync {
    /// The switch's state; `None` hides the row (`[quick] airplane = false`, or no radio to switch).
    fn read(&self) -> BResult<Option<Airplane>>;
    /// Blocks (`true`) or unblocks the three radio types.
    fn set(&self, block: bool) -> BResult<()>;
}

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

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// An airplane switch held in memory; `sets` records each change asked.
    pub struct FakeAirplane {
        pub state: Mutex<BResult<Option<Airplane>>>,
        pub sets: Mutex<Vec<bool>>,
    }

    impl FakeAirplane {
        pub fn new(state: Option<Airplane>) -> Self {
            FakeAirplane { state: Mutex::new(Ok(state)), sets: Mutex::new(Vec::new()) }
        }
    }

    impl AirplaneMode for FakeAirplane {
        fn read(&self) -> BResult<Option<Airplane>> {
            self.state.lock().unwrap().clone()
        }
        fn set(&self, block: bool) -> BResult<()> {
            self.sets.lock().unwrap().push(block);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;
    use crate::temp_path::TempPath;
    use std::fs;

    fn radio(root: &std::path::Path, name: &str, kind: &str, soft: &str, hard: &str) {
        let d = root.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("type"), format!("{kind}\n")).unwrap();
        fs::write(d.join("soft"), soft).unwrap();
        fs::write(d.join("hard"), hard).unwrap();
    }

    fn backend(root: &TempPath, shown: bool) -> SysAirplane {
        SysAirplane::new(Arc::new(FakeExecutor::new()), root.to_path_buf(), shown)
    }

    #[test]
    fn airplane_follows_the_radios() {
        let root = TempPath::new("airplane-read");
        assert_eq!(backend(&root, true).read(), Ok(None), "no switch: the row is hidden");
        radio(&root, "rfkill0", "wlan", "1\n", "0\n");
        radio(&root, "rfkill1", "bluetooth", "0\n", "0\n");
        assert_eq!(backend(&root, true).read(), Ok(Some(Airplane::Off)));
        assert_eq!(backend(&root, false).read(), Ok(None), "`airplane = false` hides it without reading");
        radio(&root, "rfkill1", "bluetooth", "1\n", "0\n");
        assert_eq!(backend(&root, true).read(), Ok(Some(Airplane::On)));
        radio(&root, "rfkill0", "wlan", "1\n", "1\n");
        radio(&root, "rfkill1", "bluetooth", "1\n", "0\n");
        assert_eq!(backend(&root, true).read(), Ok(Some(Airplane::On)), "a hard-blocked radio is not counted while others switch");
        radio(&root, "rfkill1", "bluetooth", "1\n", "1\n");
        assert_eq!(backend(&root, true).read(), Ok(Some(Airplane::HardBlocked)));
    }

    #[test]
    fn space_runs_the_panels_command() {
        let f = Arc::new(FakeExecutor::new());
        f.ok("rfkill block wlan bluetooth wwan", "");
        f.ok("rfkill unblock wlan bluetooth wwan", "");
        let root = TempPath::new("airplane-set");
        let a = SysAirplane::new(f.clone(), root.to_path_buf(), true);
        a.set(true).unwrap();
        a.set(false).unwrap();
        assert_eq!(f.calls(), ["rfkill block wlan bluetooth wwan", "rfkill unblock wlan bluetooth wwan"]);
    }
}
