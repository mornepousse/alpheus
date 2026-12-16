//! The battery's charge limit, asked of the alpheus daemon (UPower is the daemon's connection):
//! the last reading from its memory, and the one-shot full charge. Never a tool, never D-Bus.
//!
//! See: docs/features/control-center.md (Power), docs/features/power.md.

use super::daemon::{self, UNEXPECTED};
use crate::launcher_ipc::{Reply, Request};
use crate::wire::battery::{BatteryBody, decode};
use std::path::PathBuf;

pub trait BatteryLimit: Send + Sync {
    /// The daemon's last reading.
    fn read(&self) -> Result<BatteryBody, String>;
    /// Charge to 100 % once (`full`), or end that (`keep`): the panel's own rules decide.
    fn ask(&self, full: bool) -> Result<(), String>;
}

/// The client of the daemon's `battery` verbs.
pub struct DaemonBattery {
    socket: PathBuf,
}

impl DaemonBattery {
    pub fn new(socket: PathBuf) -> Self {
        DaemonBattery { socket }
    }
}

impl BatteryLimit for DaemonBattery {
    fn read(&self) -> Result<BatteryBody, String> {
        match daemon::ask(&self.socket, &Request::Battery)? {
            Reply::Battery(body) => decode(&body).map_err(|e| format!("unreadable battery state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn ask(&self, full: bool) -> Result<(), String> {
        daemon::done(&self.socket, &Request::BatteryAsk(full))
    }
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A battery that answers `body` and notes what it was asked.
    pub struct FakeBattery {
        pub body: Mutex<Result<BatteryBody, String>>,
        pub asked: Mutex<Vec<bool>>,
    }

    impl FakeBattery {
        pub fn new(body: Result<BatteryBody, String>) -> Self {
            FakeBattery { body: Mutex::new(body), asked: Mutex::new(Vec::new()) }
        }
    }

    impl BatteryLimit for FakeBattery {
        fn read(&self) -> Result<BatteryBody, String> {
            self.body.lock().unwrap().clone()
        }

        fn ask(&self, full: bool) -> Result<(), String> {
            self.asked.lock().unwrap().push(full);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::daemon::{NOT_RUNNING, OLDER, serve};
    use crate::temp_path::TempPath;
    use crate::wire::battery::{BatteryInfo, encode};

    fn info() -> BatteryBody {
        BatteryBody::On(BatteryInfo {
            limit: Some((75, 80)),
            one_shot: false,
            can_one_shot: true,
            health: Some(87),
            cycles: Some(277),
            on_mains: Some(true),
        })
    }

    #[test]
    fn battery_decodes_the_daemon_body() {
        let dir = TempPath::dir("battery-read");
        let (socket, h) = serve(&dir, Reply::Battery(encode(&info())));
        assert_eq!(DaemonBattery::new(socket).read(), Ok(info()));
        assert_eq!(h.join().unwrap(), Request::Battery);
    }

    #[test]
    fn battery_sends_the_exact_request() {
        let dir = TempPath::dir("battery-ask");
        for full in [true, false] {
            let (socket, h) = serve(&dir, Reply::Done);
            assert_eq!(DaemonBattery::new(socket).ask(full), Ok(()));
            assert_eq!(h.join().unwrap(), Request::BatteryAsk(full));
        }
    }

    #[test]
    fn an_older_daemon_reads_as_older() {
        let dir = TempPath::dir("battery-older");
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"battery\"".into()));
        assert_eq!(DaemonBattery::new(socket).read(), Err(OLDER.to_string()));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
        assert_eq!(DaemonBattery::new(socket).read(), Err("not yet".to_string()));
        h.join().unwrap();
    }

    #[test]
    fn no_daemon_reads_as_not_running() {
        let dir = TempPath::dir("battery-absent");
        let b = DaemonBattery::new(dir.join("alpheus-launcher.sock"));
        assert_eq!(b.read(), Err(NOT_RUNNING.to_string()));
        assert_eq!(b.ask(true), Err(NOT_RUNNING.to_string()));
    }

    #[test]
    fn an_unreadable_body_is_unexpected() {
        let dir = TempPath::dir("battery-bad");
        let (socket, h) = serve(&dir, Reply::Battery("limit 1\n".into()));
        let e = DaemonBattery::new(socket).read().unwrap_err();
        assert!(e.starts_with("unreadable battery state from the daemon"), "{e}");
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Done);
        assert_eq!(DaemonBattery::new(socket).read(), Err(UNEXPECTED.to_string()));
        h.join().unwrap();
    }
}
