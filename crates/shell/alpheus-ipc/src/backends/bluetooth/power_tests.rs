//! The Bluetooth backend's power and connect: the exact `rfkill` and `bluetoothctl` lines.

use super::unblock::UNBLOCK_READS;
use super::*;
use alpheus_common::backends::error::BackendError;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::output::Output;

const BLOCKED: &str = "Controller x\n\tPowered: no\n\tPowerState: off-blocked\n";
const OFF: &str = "Controller x\n\tPowered: no\n\tPowerState: off\n";

/// A fake whose `bluetoothctl show` answers from a script (the last answer repeats).
struct Script {
    inner: FakeExecutor,
    shows: std::sync::Mutex<std::collections::VecDeque<&'static str>>,
}

impl Executor for Script {
    fn run(&self, prog: &str, args: &[&str]) -> Result<Output, alpheus_common::exec::error::ExecError> {
        if (prog, args) == ("bluetoothctl", &["show"][..]) {
            let mut q = self.shows.lock().unwrap();
            let next = if q.len() > 1 { q.pop_front() } else { q.front().copied() };
            self.inner.ok("bluetoothctl show", next.unwrap_or(""));
        }
        self.inner.run(prog, args)
    }
    fn run_within(&self, p: &str, a: &[&str], _: std::time::Duration) -> Result<Output, alpheus_common::exec::error::ExecError> {
        self.run(p, a)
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

/// `set_power(true)` over the scripted `show` answers, no pause; the lines run, the result.
fn power_on(shows: &[&'static str], power: Result<Output, alpheus_common::exec::error::ExecError>) -> (Vec<String>, BResult<()>) {
    let inner = FakeExecutor::new();
    inner.ok("rfkill unblock bluetooth", "");
    inner.respond("bluetoothctl power on", power);
    let f = Arc::new(Script { inner, shows: shows.iter().copied().collect::<std::collections::VecDeque<_>>().into() });
    let mut b = BluetoothCtl::new(f.clone());
    b.step = std::time::Duration::ZERO;
    let r = b.set_power(true);
    (f.inner.calls(), r)
}

const SHOW: &str = "bluetoothctl show";
const UNBLOCK: &str = "rfkill unblock bluetooth";
const POWER: &str = "bluetoothctl power on";

#[test]
fn unblocked_at_the_first_reread_powers_on_at_once() {
    let (calls, r) = power_on(&[BLOCKED, OFF], Ok(Output::ok("")));
    assert_eq!((calls, r), (vec![SHOW.into(), UNBLOCK.into(), SHOW.into(), POWER.into()], Ok(())));
}

#[test]
fn unblocked_at_the_third_reread_waits_for_it() {
    let (calls, r) = power_on(&[BLOCKED, BLOCKED, BLOCKED, OFF], Ok(Output::ok("")));
    let want = [SHOW, UNBLOCK, SHOW, SHOW, SHOW, POWER];
    assert_eq!((calls, r), (want.map(String::from).to_vec(), Ok(())));
}

#[test]
fn never_unblocked_powers_on_once_at_the_bound_and_shows_its_error() {
    let (calls, r) = power_on(&[BLOCKED], Ok(Output::fail(1, "Failed to set power on: org.bluez.Error.Blocked")));
    let shows = calls.iter().filter(|c| *c == SHOW).count();
    assert_eq!(shows, 1 + UNBLOCK_READS, "the first read, then the bounded re-reads");
    assert_eq!(calls.iter().filter(|c| *c == POWER).count(), 1);
    assert!(matches!(r, Err(BackendError::Failed { .. })), "{r:?}");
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

const MAC: &str = "00:11:22:33:44:55";

#[test]
fn a_connect_that_was_already_done_counts_as_done() {
    // The word is on standard output or error, depending on the bluez version.
    for (stdout, stderr) in [("Failed to connect: org.bluez.Error.AlreadyConnected\n", ""), ("", "org.bluez.Error.AlreadyConnected")] {
        let f = Arc::new(FakeExecutor::new());
        f.respond(&format!("bluetoothctl connect {MAC}"), Ok(Output { code: Some(1), stdout: stdout.into(), stderr: stderr.into() }));
        assert_eq!(BluetoothCtl::new(f).set_connected(MAC, true), Ok(()), "{stdout}{stderr}");
    }
}

#[test]
fn any_other_failure_stays_a_failure_and_a_disconnect_gets_no_pass() {
    let f = Arc::new(FakeExecutor::new());
    f.respond(&format!("bluetoothctl connect {MAC}"), Ok(Output::fail(1, "Failed to connect: org.bluez.Error.Failed")));
    f.respond(&format!("bluetoothctl disconnect {MAC}"), Ok(Output::fail(1, "org.bluez.Error.AlreadyConnected")));
    let b = BluetoothCtl::new(f);
    assert!(b.set_connected(MAC, true).is_err());
    assert!(b.set_connected(MAC, false).is_err(), "only a connect is done by being connected");
}
