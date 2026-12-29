//! Tests of the keyboard backlight: the LED read from sysfs, the panel's own command run.

use crate::backends::kbd::sys::SysKbd;
use crate::backends::kbd::*;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::temp_path::TempPath;
use std::path::PathBuf;
use std::sync::Arc;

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
