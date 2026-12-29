//! Tools for the guard group's end-to-end tests: a headless sway (a disposable Wayland compositor
//! with virtual outputs), a private D-Bus daemon and its peers, the fake polkit. Nothing touches
//! the user's session: a temporary run directory, a cleared environment, neither WAYLAND_DISPLAY
//! nor the session's signature. A trimmed copy of the daemon's harness.
//!
//! **Assumes NixOS.** `coreutils_dir()` (below) needs `cat` (and with it `sleep`/`mv`) to
//! resolve, through `$PATH` and symlinks, into one shared coreutils derivation directory that
//! carries nothing session-specific.
#![allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]

mod sway;
pub use sway::*;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

#[path = "../support/polkit.rs"]
pub mod polkit;

/// coreutils-only store path. The fake programs need cat, sleep, mv; the session's profile
/// (wm-set, systemd-run, real applications) stays out of the PATH of a program under test.
fn coreutils_dir() -> PathBuf {
    let path = env::var_os("PATH").unwrap_or_default();
    let cat = env::split_paths(&path).map(|d| d.join("cat")).find(|p| p.is_file()).expect("cat on PATH");
    let dir = fs::canonicalize(&cat).unwrap().parent().unwrap().to_path_buf();
    // The whole point of this directory is to carry nothing that would act on the session or the
    // machine: assert it, don't just assume it.
    for real in
        ["systemd-run", "wm-set", "alpheus-wm", "systemctl", "loginctl", "alpheus-lock", "pkexec", "usbguard", "brightnessctl", "rfkill"]
    {
        assert!(!dir.join(real).exists(), "coreutils dir {} also has {real}", dir.display());
    }
    dir
}

/// A skipped test says so, on stderr and in a CI summary.
pub fn skip(test: &str, reason: &str) {
    let line = format!("SKIPPED {test}: {reason}");
    eprintln!("{line}");
    if let Some(summary) = env::var_os("GITHUB_STEP_SUMMARY")
        && let Ok(mut file) = fs::OpenOptions::new().append(true).open(summary)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// Waits for a file holding a PID (a fake program writes its own).
pub fn wait_for_pid_file(path: &Path, timeout: Duration) -> i32 {
    let t = Instant::now();
    loop {
        if let Some(p) = fs::read_to_string(path).ok().and_then(|s| s.trim().parse().ok()) {
            return p;
        }
        assert!(t.elapsed() < timeout, "{} never written", path.display());
        thread::sleep(Duration::from_millis(20));
    }
}

/// A private D-Bus daemon for the tests: its own socket in a temporary
/// directory, the session configuration (anyone may own a name). Never the
/// user's session bus nor the system bus.
pub struct PrivateBus {
    child: Child,
    /// `unix:path=…`, without the server's guid: the same address across
    /// `restart`s (a new daemon has a new guid, which a client may refuse).
    pub address: String,
    directory: PathBuf,
}

impl PrivateBus {
    pub fn start(name: &str) -> PrivateBus {
        let directory = env::temp_dir().join(format!("alpheus-guard-bus-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let address = format!("unix:path={}", directory.join("bus").display());
        let child = Self::spawn(&directory, &address);
        PrivateBus { child, address, directory }
    }

    /// A minimal configuration of our own, never the system's session.conf: no
    /// `<standard_session_servicedirs/>`; the only `<servicedir>` is the bus's own, empty
    /// `services` directory, so nothing is activatable unless a test calls `add_service`; every
    /// client may own names and send to anyone (the test peers stand in for system services).
    fn config(directory: &Path, address: &str) -> PathBuf {
        let path = directory.join("bus.conf");
        fs::create_dir_all(directory.join("services")).unwrap();
        let text = format!(
            "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\"\n \
             \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
             <busconfig><type>session</type><listen>{address}</listen>\
             <servicedir>{services}</servicedir>\
             <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
             <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>\n",
            services = directory.join("services").display()
        );
        fs::write(&path, text).unwrap();
        path
    }

    /// Makes `name` activatable: the bus runs `exec` (absolute, no arguments) to start it.
    pub fn add_service(&self, name: &str, exec: &Path) {
        let text = format!("[D-BUS Service]\nName={name}\nExec={}\n", exec.display());
        fs::write(self.directory.join("services").join(format!("{name}.service")), text).unwrap();
    }

    /// Starts a dbus-daemon and waits for its readiness line (the printed address); anything else
    /// and it is killed and reaped before the panic.
    fn spawn(directory: &Path, address: &str) -> Child {
        let mut command = Command::new("dbus-daemon");
        command
            .args(["--nofork", "--nopidfile", "--print-address=1"])
            .arg(format!("--config-file={}", Self::config(directory, address).display()))
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        // SAFETY: as for sway (see `Sway::start`): a single prctl(2) between
        // fork and exec, so the bus dies with the test even on a SIGKILL.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let mut child = command.spawn().expect("dbus-daemon not found: run these tests inside `nix develop`");
        let pid = child.id() as i32;
        // The printed address means it listens.
        let mut line = String::new();
        let _ = BufReader::new(child.stdout.take().unwrap()).read_line(&mut line);
        if line.starts_with(address) {
            return child;
        }
        // SAFETY: kill(2) towards the group this child received at launch
        // (`process_group(0)` above), not reaped yet: still ours.
        unsafe { libc::kill(-pid, libc::SIGKILL) };
        let _ = child.wait();
        panic!("dbus-daemon (pid {pid}, killed and reaped): {line:?}");
    }

    /// Kills it and starts a new one at the same address: a system bus
    /// restarting (dbus.service restarted, or a crash).
    pub fn restart(&mut self) {
        self.kill();
        let _ = fs::remove_file(self.directory.join("bus")); // left behind by a SIGKILL
        self.child = Self::spawn(&self.directory, &self.address);
    }

    /// Kills it right away (a system bus going away).
    pub fn kill(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            // SAFETY: kill(2) towards the group this dbus-daemon received at
            // launch (process_group(0)), not reaped yet: still ours.
            unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
        }
        let _ = self.child.wait();
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        self.kill();
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// Another client of a `PrivateBus` (stands in for logind, polkitd, gcr…), on dbus-rs. Test code
/// only: it may own names, emit signals and call anything.
pub struct Peer {
    pub channel: dbus::channel::Channel,
    /// Its unique name (":1.N").
    pub name: String,
}

impl Peer {
    pub fn connect(bus: &PrivateBus) -> Peer {
        Peer::connect_at(&bus.address)
    }

    /// The same, from the address alone (a fake service restarting inside its own thread).
    pub fn connect_at(address: &str) -> Peer {
        let mut channel = dbus::channel::Channel::open_private(address).unwrap();
        channel.register().unwrap();
        let name = channel.unique_name().unwrap().to_string();
        Peer { channel, name }
    }

    /// Calls and waits for the reply (5 s at most).
    pub fn call(&self, msg: dbus::Message) -> Result<dbus::Message, dbus::Error> {
        self.channel.send_with_reply_and_block(msg, Duration::from_secs(5))
    }

    /// Takes `name` on the bus (RequestName, flags 0), as a service would.
    pub fn own(&self, name: &str) {
        let m = dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName")
            .unwrap()
            .append2(name, 0u32);
        assert_eq!(self.call(m).unwrap().read1::<u32>().unwrap(), 1, "primary owner of {name}");
    }

    /// The next method call addressed to this peer; None once the bus is gone.
    pub fn next_call(&self) -> Option<dbus::Message> {
        loop {
            match self.channel.blocking_pop_message(Duration::from_secs(3600)) {
                Ok(Some(m)) if m.msg_type() == dbus::message::MessageType::MethodCall => return Some(m),
                Ok(_) if self.channel.is_connected() => continue,
                _ => return None,
            }
        }
    }
}
