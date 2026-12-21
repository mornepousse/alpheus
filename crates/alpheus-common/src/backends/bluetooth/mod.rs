//! Bluetooth: bluetoothctl.
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

use super::{BResult, run_ok, unparsable};
use crate::exec::Executor;
use std::sync::Arc;

mod rules;

pub use rules::{
    PowerPlan, UNBLOCK_READS, UNBLOCK_STEP, UnblockWait, adapter_blocked, connect_after_pairing, connect_already_done, name_key,
    paired_key, power_plan, unblock_wait,
};

const TOOL: &str = "bluetoothctl";

/// How long a connection may take: the bound of `connect` and `disconnect` only (every other
/// command keeps the executor's own).
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtDevice {
    pub mac: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtStatus {
    pub powered: bool,
    pub connected: Vec<BtDevice>,
}

/// The most paired devices listed: past it the list is cut, after the sort by name.
pub const MAX_PAIRED: usize = 32;

pub trait Bluetooth: Send + Sync {
    fn status(&self) -> BResult<BtStatus>;
    fn set_power(&self, on: bool) -> BResult<()>;
    /// The paired devices by name, at most `MAX_PAIRED`; one whose address is not six hex pairs is
    /// left out (it could not be connected to).
    fn paired(&self) -> BResult<Vec<BtDevice>>;
    /// `bluetoothctl connect|disconnect <mac>`; a `mac` that is not six hex pairs runs nothing.
    fn set_connected(&self, mac: &str, on: bool) -> BResult<()>;
}

pub struct BluetoothCtl {
    exec: Arc<dyn Executor>,
    /// The pause between two reads while an unblock is waited for (`UNBLOCK_STEP`).
    step: std::time::Duration,
}

impl BluetoothCtl {
    pub fn new(exec: Arc<dyn Executor>) -> Self {
        BluetoothCtl { exec, step: UNBLOCK_STEP }
    }

    /// `PowerState` is `off-blocked` in `bluetoothctl show`.
    fn blocked(&self) -> BResult<bool> {
        Ok(adapter_blocked(power_state(&run_ok(&*self.exec, TOOL, &["show"])?)))
    }

    /// After an unblock: reads the adapter until BlueZ reports it unblocked, at most
    /// `UNBLOCK_READS` reads, `step` apart (`unblock_wait`). Runs on the worker thread.
    fn await_unblocked(&self) -> BResult<()> {
        let mut reads = 0;
        loop {
            reads += 1;
            if unblock_wait(reads, self.blocked()?) == UnblockWait::PowerOn {
                return Ok(());
            }
            std::thread::sleep(self.step);
        }
    }
}

impl Bluetooth for BluetoothCtl {
    fn status(&self) -> BResult<BtStatus> {
        let powered = parse_show(&run_ok(&*self.exec, TOOL, &["show"])?)?;
        let connected = if powered { parse_devices(&run_ok(&*self.exec, TOOL, &["devices", "Connected"])?) } else { Vec::new() };
        Ok(BtStatus { powered, connected })
    }

    fn set_power(&self, on: bool) -> BResult<()> {
        // Powering on is asked of BlueZ's own word first: a blocked adapter is unblocked by rfkill.
        let blocked = on && self.blocked()?;
        if power_plan(on, blocked) == PowerPlan::UnblockThenOn {
            run_ok(&*self.exec, "rfkill", &["unblock", "bluetooth"])?;
            self.await_unblocked()?;
        }
        run_ok(&*self.exec, TOOL, &["power", if on { "on" } else { "off" }]).map(|_| ())
    }

    fn paired(&self) -> BResult<Vec<BtDevice>> {
        let mut list: Vec<BtDevice> = parse_devices(&run_ok(&*self.exec, TOOL, &["devices", "Paired"])?);
        list.retain(|d| is_mac(&d.mac));
        list.sort_by_cached_key(|d| name_key(&d.name));
        list.truncate(MAX_PAIRED);
        Ok(list)
    }

    fn set_connected(&self, mac: &str, on: bool) -> BResult<()> {
        if !is_mac(mac) {
            return Err(unparsable(TOOL, "not a device address"));
        }
        let out = self.exec.run_within(TOOL, &[if on { "connect" } else { "disconnect" }, mac], CONNECT_TIMEOUT);
        // A device already connected is a connect that is done (the word comes on either stream).
        if let Ok(o) = &out
            && on
            && !o.success()
            && (connect_already_done(&o.stdout) || connect_already_done(&o.stderr))
        {
            return Ok(());
        }
        super::checked(TOOL, out).map(|_| ())
    }
}

/// Six pairs of hex digits joined by `:`.
pub fn is_mac(s: &str) -> bool {
    let pairs: Vec<&str> = s.split(':').collect();
    pairs.len() == 6 && pairs.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The `PowerState` word of `bluetoothctl show` (empty when the field is missing).
fn power_state(out: &str) -> &str {
    out.lines().find_map(|l| l.trim().strip_prefix("PowerState:")).map_or("", str::trim)
}

/// `Powered: yes|no` field of the default controller.
pub fn parse_show(out: &str) -> BResult<bool> {
    for line in out.lines() {
        if let Some(v) = line.trim().strip_prefix("Powered:") {
            return match v.trim() {
                "yes" => Ok(true),
                "no" => Ok(false),
                other => Err(unparsable(TOOL, format!("Powered `{other}`"))),
            };
        }
    }
    if out.contains("No default controller") {
        Err(unparsable(TOOL, "no Bluetooth controller"))
    } else {
        Err(unparsable(TOOL, "missing `Powered` field"))
    }
}

/// `Device <MAC> <name>` lines; others are ignored.
pub fn parse_devices(out: &str) -> Vec<BtDevice> {
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("Device "))
        .filter_map(|rest| rest.split_once(' '))
        .map(|(mac, name)| BtDevice { mac: mac.to_string(), name: name.trim().to_string() })
        .collect()
}

#[cfg(test)]
mod power_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;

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
        let b = BluetoothCtl::new(f.clone());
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
        let many: String = (0..40).map(|i| format!("Device 00:11:22:33:44:{i:02x} dev{i:02}\n")).collect();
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
        fn run(&self, prog: &str, args: &[&str]) -> Result<crate::exec::Output, crate::exec::ExecError> {
            self.inner.run(prog, args)
        }
        fn run_within(&self, prog: &str, args: &[&str], limit: std::time::Duration) -> Result<crate::exec::Output, crate::exec::ExecError> {
            self.seen.lock().unwrap().push((format!("{prog} {}", args.join(" ")), limit));
            self.inner.run(prog, args)
        }
        fn spawn(&self, _: &str, _: &[&str]) -> Result<(), crate::exec::ExecError> {
            unreachable!()
        }
        fn spawn_with_input(&self, _: &str, _: &[&str], _: &[&[u8]]) -> Result<(), crate::exec::ExecError> {
            unreachable!()
        }
        fn spawn_with_env(&self, _: &str, _: &[&str], _: &[(&str, &str)], _: &[&str]) -> Result<(), crate::exec::ExecError> {
            unreachable!()
        }
        fn stream(&self, _: &str, _: &[&str]) -> Result<crate::exec::Stream, crate::exec::ExecError> {
            unreachable!()
        }
        fn capture(&self, _: &str, _: &[&str], _: crate::exec::CaptureLimits) -> Result<crate::exec::Captured, crate::exec::ExecError> {
            unreachable!()
        }
        fn run_silent(&self, _: &str, _: &[&str]) -> Result<Option<i32>, crate::exec::ExecError> {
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
        let f = Arc::new(Bounds { inner, seen: Default::default() });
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
}
