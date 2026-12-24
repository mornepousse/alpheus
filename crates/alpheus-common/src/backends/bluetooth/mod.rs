//! Bluetooth: bluetoothctl.
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

pub mod adapter;
pub mod device;
mod rules;
pub mod status;
mod unblock;

use crate::backends::error::unparsable;
use crate::backends::result::{BResult, run_ok};
use crate::exec::Executor;
use adapter::Bluetooth;
use device::BtDevice;
use status::BtStatus;
use std::sync::Arc;

pub use rules::{PowerPlan, adapter_blocked, connect_after_pairing, connect_already_done, name_key, paired_key, power_plan};
pub use unblock::{UNBLOCK_READS, UNBLOCK_STEP, UnblockWait, unblock_wait};

const TOOL: &str = "bluetoothctl";

/// How long a connection may take: the bound of `connect` and `disconnect` only (every other
/// command keeps the executor's own).
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// The most paired devices listed: past it the list is cut, after the sort by name.
pub const MAX_PAIRED: usize = 32;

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
        crate::backends::result::checked(TOOL, out).map(|_| ())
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
