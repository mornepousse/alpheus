//! Tests of the screen brightness: `brightnessctl`'s machine line read, the exact commands.

use crate::backends::brightness::ctl::{BrightnessCtl, parse_machine};
use crate::backends::brightness::*;
use alpheus_common::exec::fake::FakeExecutor;
use std::sync::Arc;

#[test]
fn parses_the_real_output() {
    assert_eq!(parse_machine("intel_backlight,backlight,3879,20%,19393\n").unwrap(), 20);
    assert_eq!(parse_machine("x,backlight,19393,100%,19393\n").unwrap(), 100);
}

#[test]
fn unreadable_output() {
    assert!(parse_machine("").is_err());
    assert!(parse_machine("a,b").is_err());
    assert!(parse_machine("x,backlight,5,0%,0").is_err()); // zero maximum
}

#[test]
fn exact_commands() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("brightnessctl -m --class=backlight info", "intel_backlight,backlight,3879,20%,19393\n");
    f.ok("brightnessctl --class=backlight set 35%", "");
    let b = BrightnessCtl::new(f);
    assert_eq!(b.get().unwrap(), 20);
    b.set(35).unwrap();
}

#[test]
fn set_is_clamped_to_1_percent() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("brightnessctl --class=backlight set 1%", "");
    f.ok("brightnessctl --class=backlight set 100%", "");
    let b = BrightnessCtl::new(f.clone());
    b.set(0).unwrap();
    b.set(250).unwrap();
    assert_eq!(f.calls(), vec!["brightnessctl --class=backlight set 1%", "brightnessctl --class=backlight set 100%"]);
}
