//! A fake polkitd on a `PrivateBus`, and the helpers to start the resident `alpheus-polkit` against
//! it, for the tests only (polkit agent). Raw D-Bus, never the agent's code: the names are written
//! out here on purpose, as a cross-check of the agent's constants. Fictional cookies and texts only.
//!
//! `FakeAuthority` owns `org.freedesktop.PolicyKit1` as polkitd does, on its own thread: it records
//! `RegisterAuthenticationAgent` / `UnregisterAuthenticationAgent` (or refuses the first), and sends
//! `BeginAuthentication` / `CancelAuthentication` to the agent on command, handing each reply back
//! through a channel. Never a real polkitd, helper or password.

use super::{GroupChild, Peer, PrivateBus, coreutils_dir};
use dbus::Message;
use dbus::arg::{IterAppend, PropMap, RefArg, Variant};
use dbus::message::MessageType;
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const NAME: &str = "org.freedesktop.PolicyKit1";
pub const AGENT_PATH: &str = "/org/alpheus/PolkitAgent";
pub const AGENT_IFACE: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
/// How long the fake waits on its socket before looking at its commands.
const POLL: Duration = Duration::from_millis(20);

#[derive(Default)]
struct State {
    /// The agent's unique name once it registered.
    agent: Option<String>,
    session: Option<String>,
    path: Option<String>,
    unregistered: bool,
}

enum Order {
    Begin { agent: String, cookie: String, message: String, identities: Vec<(String, String, u32)>, reply: Sender<Result<(), String>> },
    Cancel { agent: String, cookie: String },
    Release,
    Stop,
}

pub struct FakeAuthority {
    state: Arc<Mutex<State>>,
    commands: Sender<Order>,
    thread: Option<JoinHandle<()>>,
}

impl FakeAuthority {
    /// Owns polkit's name at once; `refuse` answers every registration with a polkit error.
    pub fn start(bus: &PrivateBus, refuse: bool) -> FakeAuthority {
        let peer = Peer::connect(bus);
        peer.own(NAME);
        let state = Arc::new(Mutex::new(State::default()));
        let (commands, rx) = mpsc::channel();
        let s = state.clone();
        let thread = thread::spawn(move || serve(peer, s, refuse, rx));
        FakeAuthority { state, commands, thread: Some(thread) }
    }

    /// Takes polkit's name only once `marker` exists: a bus-activated polkitd, whose activation
    /// script (`add_service`) touches the file. Until then the name has no owner.
    pub fn start_when(bus: &PrivateBus, marker: &Path) -> FakeAuthority {
        let peer = Peer::connect(bus);
        let state = Arc::new(Mutex::new(State::default()));
        let (commands, rx) = mpsc::channel();
        let (s, marker) = (state.clone(), marker.to_path_buf());
        let thread = thread::spawn(move || {
            while !marker.exists() {
                // No order is meaningful before polkitd exists; Stop ends the wait (a test whose
                // activation never came must not hang in Drop).
                if let Ok(Order::Stop) = rx.recv_timeout(POLL) {
                    return;
                }
            }
            peer.own(NAME);
            serve(peer, s, false, rx);
        });
        FakeAuthority { state, commands, thread: Some(thread) }
    }

    fn wait<T>(&self, within: Duration, read: impl Fn(&State) -> Option<T>) -> Option<T> {
        let end = Instant::now() + within;
        loop {
            if let Some(v) = read(&self.state.lock().unwrap()) {
                return Some(v);
            }
            if Instant::now() >= end {
                return None;
            }
            thread::sleep(POLL);
        }
    }

    /// The agent's unique name, once it has registered (within `within`).
    pub fn registered(&self, within: Duration) -> Option<String> {
        self.wait(within, |s| s.agent.clone())
    }

    /// The session id and object path the agent registered with.
    pub fn registration(&self) -> Option<(String, String)> {
        let s = self.state.lock().unwrap();
        Some((s.session.clone()?, s.path.clone()?))
    }

    pub fn unregistered(&self, within: Duration) -> bool {
        self.wait(within, |s| s.unregistered.then_some(())).is_some()
    }

    /// `BeginAuthentication` to `agent`; the reply (Ok for an empty return, the error name for an error)
    /// arrives on the receiver.
    pub fn begin(&self, agent: &str, cookie: &str, identities: &[(&str, &str, u32)]) -> Receiver<Result<(), String>> {
        self.begin_message(agent, cookie, "Run a test action", identities)
    }

    pub fn begin_message(
        &self,
        agent: &str,
        cookie: &str,
        message: &str,
        identities: &[(&str, &str, u32)],
    ) -> Receiver<Result<(), String>> {
        let (reply, rx) = mpsc::channel();
        let identities = identities.iter().map(|(k, d, n)| (k.to_string(), d.to_string(), *n)).collect();
        let _ = self.commands.send(Order::Begin { agent: agent.into(), cookie: cookie.into(), message: message.into(), identities, reply });
        rx
    }

    pub fn cancel(&self, agent: &str, cookie: &str) {
        let _ = self.commands.send(Order::Cancel { agent: agent.into(), cookie: cookie.into() });
    }

    /// Gives polkit's name up while staying connected: a polkitd going away.
    pub fn release_name(&self) {
        let _ = self.commands.send(Order::Release);
    }
}

impl Drop for FakeAuthority {
    fn drop(&mut self) {
        let _ = self.commands.send(Order::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The body's signature (every argument's, one after the other): what polkitd checks a call against.
fn signature_of(m: &Message) -> String {
    let mut iter = m.iter_init();
    let mut out = String::new();
    loop {
        out.push_str(&iter.signature());
        if !iter.next() {
            return out;
        }
    }
}

/// polkitd answers a call whose arguments do not match its interface with InvalidArgs, as the real one
/// does (data/org.freedesktop.PolicyKit1.Authority.xml: the object path is a string, `s`, not `o`).
fn invalid_args(m: &Message, expected: &str) -> Option<Message> {
    let got = signature_of(m);
    (got != expected).then(|| {
        let name = dbus::strings::ErrorName::new("org.freedesktop.DBus.Error.InvalidArgs").unwrap();
        let text = std::ffi::CString::new(format!("Type of message, \"{got}\", does not match expected type \"{expected}\"")).unwrap();
        m.error(&name, &text)
    })
}

fn begin_call(agent: &str, cookie: &str, message: &str, identities: &[(String, String, u32)]) -> Message {
    let mut m = Message::new_method_call(agent, AGENT_PATH, AGENT_IFACE, "BeginAuthentication").unwrap();
    let ids: Vec<(String, PropMap)> = identities
        .iter()
        .map(|(kind, key, n)| {
            let mut details = PropMap::new();
            details.insert(key.clone(), Variant(Box::new(*n) as Box<dyn RefArg>));
            (kind.clone(), details)
        })
        .collect();
    {
        let mut i = IterAppend::new(&mut m);
        i.append("org.example.test.action");
        i.append(message);
        i.append("");
        i.append(HashMap::<String, String>::new());
        i.append(cookie);
        i.append(ids);
    }
    // The agent interface's own signature (org.freedesktop.PolicyKit1.AuthenticationAgent.xml).
    assert_eq!(signature_of(&m), "sssa{ss}sa(sa{sv})", "the fake's BeginAuthentication is polkit's");
    m
}

fn serve(peer: Peer, state: Arc<Mutex<State>>, refuse: bool, commands: Receiver<Order>) {
    let mut pending: HashMap<u32, Sender<Result<(), String>>> = HashMap::new();
    loop {
        while let Ok(c) = commands.try_recv() {
            match c {
                Order::Begin { agent, cookie, message, identities, reply } => {
                    if let Ok(serial) = peer.channel.send(begin_call(&agent, &cookie, &message, &identities)) {
                        pending.insert(serial, reply);
                    }
                    peer.channel.flush();
                }
                Order::Cancel { agent, cookie } => {
                    let m =
                        Message::new_method_call(agent.as_str(), AGENT_PATH, AGENT_IFACE, "CancelAuthentication").unwrap().append1(cookie);
                    let _ = peer.channel.send(m);
                    peer.channel.flush();
                }
                Order::Release => {
                    let m = Message::new_method_call(DBUS, DBUS_PATH, DBUS, "ReleaseName").unwrap().append1(NAME);
                    let _ = peer.call(m);
                }
                Order::Stop => return,
            }
        }
        let Ok(Some(mut m)) = peer.channel.blocking_pop_message(POLL) else { continue };
        match m.msg_type() {
            MessageType::MethodCall => {
                let member = m.member().map(|x| x.to_string()).unwrap_or_default();
                let path = m.path().map(|p| p.to_string());
                if path.as_deref() != Some(AUTHORITY_PATH) {
                    continue;
                }
                let expected = match member.as_str() {
                    "RegisterAuthenticationAgent" => Some("(sa{sv})ss"),
                    "UnregisterAuthenticationAgent" => Some("(sa{sv})s"),
                    _ => None,
                };
                if let Some(error) = expected.and_then(|e| invalid_args(&m, e)) {
                    let _ = peer.channel.send(error);
                    peer.channel.flush();
                    continue;
                }
                let reply = match member.as_str() {
                    "RegisterAuthenticationAgent" if refuse => {
                        let name = dbus::strings::ErrorName::new("org.freedesktop.PolicyKit1.Error.Failed").unwrap();
                        m.error(&name, c"refused")
                    }
                    "RegisterAuthenticationAgent" => {
                        if let Ok(((_, details), _, path)) = m.read3::<(String, PropMap), &str, &str>() {
                            let mut s = state.lock().unwrap();
                            s.agent = m.sender().map(|n| n.to_string());
                            s.session = details.get("session-id").and_then(|v| v.0.as_str()).map(String::from);
                            s.path = Some(path.to_string());
                        }
                        m.method_return()
                    }
                    "UnregisterAuthenticationAgent" => {
                        state.lock().unwrap().unregistered = true;
                        m.method_return()
                    }
                    _ => continue,
                };
                let _ = peer.channel.send(reply);
                peer.channel.flush();
            }
            MessageType::MethodReturn | MessageType::Error => {
                if let Some(tx) = m.get_reply_serial().and_then(|s| pending.remove(&s)) {
                    let _ = tx.send(m.as_result().map(|_| ()).map_err(|e| e.name().unwrap_or("").to_string()));
                }
            }
            _ => {}
        }
    }
}

/// The resident under test: `ALPHEUS_POLKIT_UNDER_TEST`, or this tree's `alpheus-polkit`, built now with
/// the cargo that runs the test and in its profile (cargo builds a dev-dependency's library, never its
/// binary, and `alpheus-polkit` is not this package's).
pub fn polkit_binary() -> PathBuf {
    if let Some(path) = std::env::var_os("ALPHEUS_POLKIT_UNDER_TEST") {
        return PathBuf::from(path);
    }
    build_sibling("alpheus-polkit")
}

/// Builds `package`'s binary of the same name in this build's profile, and returns the path cargo
/// reports for it: where a test binary sits relative to the others changes with cargo's layout.
pub fn build_sibling(package: &str) -> PathBuf {
    let mut build = Command::new(env!("CARGO"));
    build
        .args(["build", "--quiet", "--message-format=json", "-p", package, "--bin", package])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stderr(Stdio::inherit());
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let out = build.output().expect("cargo");
    assert!(out.status.success(), "cargo build -p {package} failed");
    executable_of(&String::from_utf8_lossy(&out.stdout), package).unwrap_or_else(|| panic!("cargo named no executable for {package}"))
}

/// The `executable` of `package`'s binary in cargo's JSON messages, one per line.
fn executable_of(messages: &str, package: &str) -> Option<PathBuf> {
    const KEY: &str = "\"executable\":\"";
    let target = format!("\"name\":\"{package}\"");
    messages.lines().filter(|l| l.contains("\"reason\":\"compiler-artifact\"") && l.contains(&target)).find_map(|l| {
        let rest = &l[l.find(KEY)? + KEY.len()..];
        Some(PathBuf::from(&rest[..rest.find('"')?]))
    })
}

/// An executable `#!/bin/sh` script `dir/prompt` with `body`: the fake prompt of a test.
pub fn fake_prompt(dir: &Path, body: &str) -> PathBuf {
    fake_script(dir, "prompt", body)
}

pub fn fake_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// The resident in its own process group, environment cleared: the private bus as the system bus,
/// session `c1`, a Wayland display name when `wayland` (never connected to: the fake prompt does not
/// draw), a PATH of coreutils only for the fake prompt's `cat` and `sleep`. Killed by its group on drop.
pub fn start_agent(bus: &PrivateBus, prompt: &Path, wayland: bool) -> GroupChild {
    let mut command = Command::new(polkit_binary());
    command
        .arg("--prompt")
        .arg(prompt)
        .env_clear()
        .env("PATH", coreutils_dir())
        .env("DBUS_SYSTEM_BUS_ADDRESS", &bus.address)
        .env("XDG_SESSION_ID", "c1")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    if wayland {
        command.env("WAYLAND_DISPLAY", "wayland-test");
    }
    // The agent dies with the test even on a SIGKILL.
    // SAFETY: one prctl(2) between fork and exec, as for the sway and dbus-daemon children.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    GroupChild::spawn(&mut command)
}

/// The coreutils directory the fake prompts and helpers get as their whole PATH.
pub fn coreutils() -> PathBuf {
    coreutils_dir()
}
