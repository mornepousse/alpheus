//! Tests of Bluetooth through `bluetoothctl`: its outputs read, the exact commands.

use crate::backends::bluetooth::adapter::Bluetooth;
use crate::backends::bluetooth::device::BtDevice;
use crate::backends::bluetooth::*;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::fake::FakeExecutor;
use std::fmt::Write as _;
use std::sync::Arc;

const SHOW: &str = include_str!("../../../tests/fixtures/bluetoothctl-show.txt");
const DEVICES: &str = include_str!("../../../tests/fixtures/bluetoothctl-devices.txt");

#[test]
fn real_show() {
    assert_eq!(parse_show(SHOW), Ok(true));
    assert_eq!(parse_show("Controller x\n\tPowered: no\n"), Ok(false));
}

#[test]
fn no_controller() {
    let e = parse_show("No default controller available\n").unwrap_err();
    assert!(e.to_string().contains("controller"), "{e}");
    assert!(parse_show("Controller x\n").is_err());
}

#[test]
fn real_devices() {
    assert_eq!(parse_devices(DEVICES), vec![BtDevice { mac: "AA:BB:CC:DD:EE:01".into(), name: "CasqueBT".into() }]);
    assert!(parse_devices("Waiting to connect to bluetoothd...\n").is_empty());
}

#[test]
fn powered_off_does_not_list_devices() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl show", "Controller x\n\tPowered: no\n");
    let st = BluetoothCtl::new(f.clone()).status().unwrap();
    assert!(!st.powered);
    assert_eq!(f.calls(), vec!["bluetoothctl show"]);
}

#[test]
fn exact_commands() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl show", SHOW);
    f.ok("bluetoothctl devices Connected", DEVICES);
    f.ok("bluetoothctl power on", "Changing power on succeeded\n");
    let b = BluetoothCtl::new(f);
    assert_eq!(b.status().unwrap().connected.len(), 1);
    b.set_power(true).unwrap();
}

const PAIRED: &str = "Device 00:11:22:33:44:55 Example Mouse\nDevice AA:BB:CC:DD:EE:01 CasqueBT\nDevice not-a-mac Broken\nWaiting to connect to bluetoothd...\nDevice 00:11:22:33:44:66 alpha keys\n";

#[test]
fn paired_devices_are_parsed_bounded_and_ordered() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl devices Paired", PAIRED);
    let list = BluetoothCtl::new(f.clone()).paired().unwrap();
    let names: Vec<&str> = list.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["alpha keys", "CasqueBT", "Example Mouse"], "by name, case aside; the broken address is left out");
    assert_eq!(list[2].mac, "00:11:22:33:44:55");
    assert_eq!(f.calls(), vec!["bluetoothctl devices Paired"]);
    // Past the bound the list is cut, after the sort.
    let many: String = (0..40).fold(String::new(), |mut out, i| {
        let _ = writeln!(out, "Device 00:11:22:33:44:{i:02x} dev{i:02}");
        out
    });
    f.ok("bluetoothctl devices Paired", &many);
    let list = BluetoothCtl::new(f).paired().unwrap();
    assert_eq!((list.len(), list[0].name.as_str(), list[31].name.as_str()), (MAX_PAIRED, "dev00", "dev31"));
}

#[test]
fn connecting_runs_the_exact_lines() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl connect 00:11:22:33:44:55", "Connection successful\n");
    f.ok("bluetoothctl disconnect 00:11:22:33:44:55", "Successful disconnected\n");
    let b = BluetoothCtl::new(f.clone());
    b.set_connected("00:11:22:33:44:55", true).unwrap();
    b.set_connected("00:11:22:33:44:55", false).unwrap();
    assert_eq!(f.calls(), vec!["bluetoothctl connect 00:11:22:33:44:55", "bluetoothctl disconnect 00:11:22:33:44:55"]);
}

/// A fake that notes the bound each `run_within` was given and answers as the inner fake does.
struct Bounds {
    inner: FakeExecutor,
    seen: std::sync::Mutex<Vec<(String, std::time::Duration)>>,
}

impl Executor for Bounds {
    fn run(&self, prog: &str, args: &[&str]) -> Result<alpheus_common::exec::output::Output, alpheus_common::exec::error::ExecError> {
        self.inner.run(prog, args)
    }
    fn run_within(
        &self,
        prog: &str,
        args: &[&str],
        limit: std::time::Duration,
    ) -> Result<alpheus_common::exec::output::Output, alpheus_common::exec::error::ExecError> {
        self.seen.lock().unwrap().push((format!("{prog} {}", args.join(" ")), limit));
        self.inner.run(prog, args)
    }
    fn spawn(&self, _: &str, _: &[&str]) -> Result<(), alpheus_common::exec::error::ExecError> {
        unreachable!()
    }
    fn spawn_with_input(&self, _: &str, _: &[&str], _: &[&[u8]]) -> Result<(), alpheus_common::exec::error::ExecError> {
        unreachable!()
    }
    fn spawn_with_env(&self, _: &str, _: &[&str], _: &[(&str, &str)], _: &[&str]) -> Result<(), alpheus_common::exec::error::ExecError> {
        unreachable!()
    }
    fn stream(&self, _: &str, _: &[&str]) -> Result<alpheus_common::exec::stream::Stream, alpheus_common::exec::error::ExecError> {
        unreachable!()
    }
    fn capture(
        &self,
        _: &str,
        _: &[&str],
        _: alpheus_common::exec::captured::limits::CaptureLimits,
    ) -> Result<alpheus_common::exec::captured::Captured, alpheus_common::exec::error::ExecError> {
        unreachable!()
    }
    fn run_silent(&self, _: &str, _: &[&str]) -> Result<Option<i32>, alpheus_common::exec::error::ExecError> {
        unreachable!()
    }
}

#[test]
fn only_connect_and_disconnect_get_fifteen_seconds() {
    let inner = FakeExecutor::new();
    inner.ok("bluetoothctl show", SHOW);
    inner.ok("bluetoothctl devices Connected", DEVICES);
    inner.ok("bluetoothctl devices Paired", PAIRED);
    inner.ok("bluetoothctl power on", "");
    inner.ok("bluetoothctl connect 00:11:22:33:44:55", "");
    inner.ok("bluetoothctl disconnect 00:11:22:33:44:55", "");
    let f = Arc::new(Bounds { inner, seen: std::sync::Mutex::default() });
    let b = BluetoothCtl::new(f.clone());
    b.status().unwrap();
    b.paired().unwrap();
    b.set_power(true).unwrap();
    assert!(f.seen.lock().unwrap().is_empty(), "the reads and the power switch keep the executor's bound");
    b.set_connected("00:11:22:33:44:55", true).unwrap();
    b.set_connected("00:11:22:33:44:55", false).unwrap();
    let fifteen = std::time::Duration::from_secs(15);
    assert_eq!(
        *f.seen.lock().unwrap(),
        vec![
            ("bluetoothctl connect 00:11:22:33:44:55".to_string(), fifteen),
            ("bluetoothctl disconnect 00:11:22:33:44:55".to_string(), fifteen)
        ]
    );
}

#[test]
fn a_malformed_mac_runs_nothing() {
    let f = Arc::new(FakeExecutor::new());
    let b = BluetoothCtl::new(f.clone());
    for bad in [
        "",
        "-h",
        "00:11:22:33:44",
        "00:11:22:33:44:55:66",
        "00:11:22:33:44:5g",
        "0:11:22:33:44:55",
        "00-11-22-33-44-55",
        "00:11:22:33:44:55 x",
    ] {
        assert!(b.set_connected(bad, true).is_err(), "{bad:?}");
    }
    assert!(f.calls().is_empty(), "{:?}", f.calls());
}
