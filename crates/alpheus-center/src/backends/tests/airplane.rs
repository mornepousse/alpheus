//! Tests of the airplane switch: the rfkill tree read, the panel's own command run.

use crate::backends::airplane::sys::SysAirplane;
use crate::backends::airplane::*;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::radios::rfkill::airplane::Airplane;
use alpheus_common::temp_path::TempPath;
use std::fs;
use std::sync::Arc;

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
