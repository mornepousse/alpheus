//! The Bluetooth backend's power and connect: the exact `rfkill` and `bluetoothctl` lines.

use super::*;
use crate::exec::Output;
use crate::exec::fake::FakeExecutor;

#[test]
fn powering_on_a_blocked_adapter_unblocks_it_first() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl show", "Controller AA:BB:CC:DD:EE:02 (public)\n\tPowered: no\n\tPowerState: off-blocked\n");
    f.ok("rfkill unblock bluetooth", "");
    f.ok("bluetoothctl power on", "Changing power on succeeded\n");
    BluetoothCtl::new(f.clone()).set_power(true).unwrap();
    assert_eq!(f.calls(), vec!["bluetoothctl show", "rfkill unblock bluetooth", "bluetoothctl power on"]);
}

#[test]
fn powering_on_an_unblocked_adapter_and_powering_off_skip_rfkill() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl show", "Controller x\n\tPowered: no\n\tPowerState: off\n");
    f.ok("bluetoothctl power on", "");
    f.ok("bluetoothctl power off", "");
    let b = BluetoothCtl::new(f.clone());
    b.set_power(true).unwrap();
    b.set_power(false).unwrap();
    assert_eq!(f.calls(), vec!["bluetoothctl show", "bluetoothctl power on", "bluetoothctl power off"]);
}

#[test]
fn a_failed_unblock_powers_nothing_on() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl show", "Controller x\n\tPowerState: off-blocked\n");
    f.respond("rfkill unblock bluetooth", Ok(Output::fail(1, "denied")));
    assert!(BluetoothCtl::new(f.clone()).set_power(true).is_err());
    assert_eq!(f.calls(), vec!["bluetoothctl show", "rfkill unblock bluetooth"]);
}
