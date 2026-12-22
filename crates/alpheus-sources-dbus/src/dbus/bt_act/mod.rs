//! Bluetooth's acting connection: the only place alpheus
//! changes anything on BlueZ. Its own private connection to the system bus: reads never block, the
//! connect and the writes do, as the tray's session connection does; opened only while the panel's
//! Bluetooth detail is open or a call is in flight. Every call is a typed `ActCall`, built in ONE
//! place (`build`) from the pinned `ActMethod` list, sent to `org.bluez`'s unique name (read first
//! with `GetNameOwner`, calls queued meanwhile) with auto-start off: nothing outside the list can
//! reach BlueZ, and no call can start it. Answers are matched by reply serial; the read connection
//! (`bt.rs`) stays read only.
//!
//! Never:
//! - send a call outside the pinned list, or build one anywhere but in `build`
//!   (`the_bluetooth_connection_acts_only_through_act_method`, whose counts pin the one
//!   `new_method_call`, the one `.send(`, the one `set_auto_start(false)`, the one reply and the one
//!   error);
//! - serve anything but its own pairing agent (`the_bluetooth_connection_serves_only_the_agent`);
//! - outlive the panel's detail or a call in flight, agent unregistered first
//!   (`the_bluetooth_connection_goes_with_the_panel`);
//! - name a device, an address or an object path in a log line
//!   (`the_bluetooth_logs_name_no_device`), or panic (`the_bluetooth_d_bus_files_have_no_panicking_path`).
//!
//! See: docs/features/quick-settings.md ("Bluetooth", "How it talks to BlueZ"),
//! docs/decisions.md ("A pairing is answered by alpheus's own agent, for that device only", "The
//! Bluetooth acting connection opens with one blocking connect and asks for BlueZ's owner itself").

use super::{BLUEZ, BUS_DRIVER, BUS_DRIVER_PATH, PROPERTIES};
use alpheus_sources::pipewire::drawable;
use dbus::Message;
use dbus::arg::Variant;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::strings::{BusName, ErrorName, Interface, Member, Path};
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::time::Duration;

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const AGENT_MANAGER: &str = "org.bluez.AgentManager1";
const LOCAL: &str = "org.freedesktop.DBus.Local";
/// Where `AgentManager1` lives.
const AGENT_MANAGER_PATH: &str = "/org/bluez";
/// The one object this connection serves, to BlueZ's unique name only.
pub const AGENT_PATH: &str = "/org/alpheus/bluetooth/agent";
/// The agent's IO capability: it shows a code and confirms one, never types one in.
pub const CAPABILITY: &str = "KeyboardDisplay";
/// The one interface served, at AGENT_PATH.
const AGENT_INTERFACE: &str = "org.bluez.Agent1";
/// What any sender but BlueZ's unique name gets: it learns nothing, not even what is served.
const ACCESS_DENIED: &str = "org.freedesktop.DBus.Error.AccessDenied";
/// What BlueZ gets for any other path, interface or member.
const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
/// The agent's refusal (a code declined, a passkey out of range, a held call evicted or closed).
const REJECTED: &str = "org.bluez.Error.Rejected";
/// Agent calls waiting for the panel's answer; beyond it the oldest is rejected.
const MAX_HELD: usize = 4;
/// A legacy PIN, in characters, once cleaned.
const MAX_PIN: usize = 16;
/// A call libdbus refused to build (an object path that is not one).
const INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";
/// The bus's answer when a call's recipient left without replying, or a timeout: told apart by
/// asking BlueZ's owner again (`recheck`).
const NO_REPLY: &str = "org.freedesktop.DBus.Error.NoReply";

/// Every method this connection may call, exhaustively (pinned by tests/guardrails.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActMethod {
    GetNameOwner,
    Set,
    StartDiscovery,
    StopDiscovery,
    RemoveDevice,
    Connect,
    Disconnect,
    Pair,
    CancelPairing,
    RegisterAgent,
    UnregisterAgent,
}

impl ActMethod {
    pub const ALL: [ActMethod; 11] = [
        ActMethod::GetNameOwner,
        ActMethod::Set,
        ActMethod::StartDiscovery,
        ActMethod::StopDiscovery,
        ActMethod::RemoveDevice,
        ActMethod::Connect,
        ActMethod::Disconnect,
        ActMethod::Pair,
        ActMethod::CancelPairing,
        ActMethod::RegisterAgent,
        ActMethod::UnregisterAgent,
    ];

    /// The D-Bus member.
    pub fn name(self) -> &'static str {
        match self {
            ActMethod::GetNameOwner => "GetNameOwner",
            ActMethod::Set => "Set",
            ActMethod::StartDiscovery => "StartDiscovery",
            ActMethod::StopDiscovery => "StopDiscovery",
            ActMethod::RemoveDevice => "RemoveDevice",
            ActMethod::Connect => "Connect",
            ActMethod::Disconnect => "Disconnect",
            ActMethod::Pair => "Pair",
            ActMethod::CancelPairing => "CancelPairing",
            ActMethod::RegisterAgent => "RegisterAgent",
            ActMethod::UnregisterAgent => "UnregisterAgent",
        }
    }

    fn interface(self) -> &'static str {
        match self {
            ActMethod::GetNameOwner => BUS_DRIVER,
            ActMethod::Set => PROPERTIES,
            ActMethod::StartDiscovery | ActMethod::StopDiscovery | ActMethod::RemoveDevice => ADAPTER,
            ActMethod::Connect | ActMethod::Disconnect | ActMethod::Pair | ActMethod::CancelPairing => DEVICE,
            ActMethod::RegisterAgent | ActMethod::UnregisterAgent => AGENT_MANAGER,
        }
    }
}

/// One action on BlueZ, as the panel asks it; paths are BlueZ object paths (never logged: they
/// embed the device's address).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActCall {
    /// The adapter's `Powered`.
    Powered {
        adapter: String,
        on: bool,
    },
    /// A device's `Trusted`, only ever set to true.
    Trusted {
        device: String,
    },
    StartDiscovery {
        adapter: String,
    },
    StopDiscovery {
        adapter: String,
    },
    /// Forgets a device (unpairs it).
    RemoveDevice {
        adapter: String,
        device: String,
    },
    Connect {
        device: String,
    },
    Disconnect {
        device: String,
    },
    Pair {
        device: String,
    },
    CancelPairing {
        device: String,
    },
}

impl ActCall {
    pub fn method(&self) -> ActMethod {
        match self {
            ActCall::Powered { .. } | ActCall::Trusted { .. } => ActMethod::Set,
            ActCall::StartDiscovery { .. } => ActMethod::StartDiscovery,
            ActCall::StopDiscovery { .. } => ActMethod::StopDiscovery,
            ActCall::RemoveDevice { .. } => ActMethod::RemoveDevice,
            ActCall::Connect { .. } => ActMethod::Connect,
            ActCall::Disconnect { .. } => ActMethod::Disconnect,
            ActCall::Pair { .. } => ActMethod::Pair,
            ActCall::CancelPairing { .. } => ActMethod::CancelPairing,
        }
    }

    /// The action's word in the log line `quick: bluetooth <word> failed (…)`.
    pub fn word(&self) -> &'static str {
        match self {
            ActCall::Powered { .. } => "power",
            ActCall::Trusted { .. } => "trust",
            ActCall::StartDiscovery { .. } => "discovery",
            ActCall::StopDiscovery { .. } => "discovery stop",
            ActCall::RemoveDevice { .. } => "forget",
            ActCall::Connect { .. } => "connect",
            ActCall::Disconnect { .. } => "disconnect",
            ActCall::Pair { .. } => "pair",
            ActCall::CancelPairing { .. } => "cancel pairing",
        }
    }
}

/// Why a call did not succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActError {
    /// BlueZ (or the bus) answered this D-Bus error name.
    Remote(String),
    /// BlueZ is not there, or the connection went: the action ends silently.
    Gone,
}

/// An agent call waiting for `BtAct::reply`: the incoming call's serial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentId(pub u32);

/// The agent's answer to one of BlueZ's requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentReply {
    Ok,
    Rejected,
}

/// What BlueZ asks the agent (`org.bluez.Agent1`); `device` is an object path (never logged).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentRequest {
    DisplayPasskey { device: String, passkey: u32 },
    DisplayPinCode { device: String, pincode: String },
    RequestConfirmation { device: String, passkey: u32 },
    RequestAuthorization { device: String },
    RequestPinCode { device: String },
    RequestPasskey { device: String },
    AuthorizeService { device: String },
    Cancel,
    Release,
}

/// What `BtAct::read` delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtEvent {
    Answer {
        call: ActCall,
        result: Result<(), ActError>,
    },
    Agent {
        id: AgentId,
        request: AgentRequest,
    },
    /// The connection went; every call in flight was answered `Gone` first.
    Closed,
}

/// Builds every call of this file: one `ActMethod`, auto-start off. None: libdbus refused a name
/// or a path (each is checked here first: dbus-rs's `From<&str>` conversions panic on an invalid one).
fn build(destination: &str, path: &str, method: ActMethod) -> Option<Message> {
    let destination = BusName::new(destination).ok()?;
    let path = Path::new(path).ok()?;
    let (interface, member) = (Interface::new(method.interface()).ok()?, Member::new(method.name()).ok()?);
    let mut m = Message::new_method_call(destination, path, interface, member).ok()?;
    m.set_auto_start(false);
    Some(m)
}

/// The bus driver's `GetNameOwner("org.bluez")`.
fn name_owner() -> Option<Message> {
    Some(build(BUS_DRIVER, BUS_DRIVER_PATH, ActMethod::GetNameOwner)?.append1(BLUEZ))
}

/// `call` as a message to `owner`, BlueZ's unique name. None: libdbus refused a path (never a panic).
pub fn message(call: &ActCall, owner: &str) -> Option<Message> {
    let set = |path: &str, interface: &str, property: &str, value: bool| {
        Some(build(owner, path, ActMethod::Set)?.append3(interface, property, Variant(value)))
    };
    match call {
        ActCall::Powered { adapter, on } => set(adapter, ADAPTER, "Powered", *on),
        ActCall::Trusted { device } => set(device, DEVICE, "Trusted", true),
        ActCall::RemoveDevice { adapter, device } => {
            let device = Path::new(device.as_str()).ok()?;
            Some(build(owner, adapter, ActMethod::RemoveDevice)?.append1(device))
        }
        ActCall::StartDiscovery { adapter } | ActCall::StopDiscovery { adapter } => build(owner, adapter, call.method()),
        ActCall::Connect { device } | ActCall::Disconnect { device } | ActCall::Pair { device } | ActCall::CancelPairing { device } => {
            build(owner, device, call.method())
        }
    }
}

/// What an error name means for the action: BlueZ or the connection gone, or a remote error kept
/// by name (`NoReply` too: the connection first asks who owns `org.bluez` now, `recheck`).
fn act_error(name: &str) -> ActError {
    match name {
        "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner"
        | "org.freedesktop.DBus.Error.Disconnected" => ActError::Gone,
        _ => ActError::Remote(name.to_string()),
    }
}

/// The reply to a method call made to this connection: a plain return, or the error `outcome`
/// names (a plain return only if libdbus refused that name; the names are constants).
fn answer(call: &Message, outcome: Result<(), &'static str>) -> Message {
    match outcome.err().and_then(|name| ErrorName::new(name).ok()) {
        Some(name) => call.error(&name, c"alpheus serves no such call"),
        None => call.method_return(),
    }
}

/// An agent call, read with its member's exact signature; None for any other member or a
/// signature that does not match. A PIN is cleaned (`drawable`) and capped at MAX_PIN characters.
pub(crate) fn agent_request(m: &Message) -> Option<AgentRequest> {
    use AgentRequest::*;
    let device = |p: Path| p.to_string();
    Some(match &*m.member()? {
        "DisplayPasskey" => {
            let (d, passkey, _entered) = m.read3::<Path, u32, u16>().ok()?;
            DisplayPasskey { device: device(d), passkey }
        }
        "DisplayPinCode" => {
            let (d, pin) = m.read2::<Path, &str>().ok()?;
            DisplayPinCode { device: device(d), pincode: drawable(pin).chars().take(MAX_PIN).collect() }
        }
        "RequestConfirmation" => {
            let (d, passkey) = m.read2::<Path, u32>().ok()?;
            RequestConfirmation { device: device(d), passkey }
        }
        "RequestAuthorization" => RequestAuthorization { device: device(m.read1::<Path>().ok()?) },
        "RequestPinCode" => RequestPinCode { device: device(m.read1::<Path>().ok()?) },
        "RequestPasskey" => RequestPasskey { device: device(m.read1::<Path>().ok()?) },
        "AuthorizeService" => AuthorizeService { device: device(m.read2::<Path, &str>().ok()?.0) },
        "Cancel" => Cancel,
        "Release" => Release,
        _ => return None,
    })
}

/// What becomes of a method call made to this connection.
#[derive(Debug, PartialEq, Eq)]
enum Screen {
    /// Held until the panel's `reply`.
    Deliver(AgentRequest),
    /// Answered at once, then told to the panel.
    AckAndDeliver(AgentRequest),
    /// Answered with this error name; the panel never hears of it.
    Refuse(&'static str),
}

/// Sorts an incoming call: the sender first (BlueZ's unique name, `owner`, or ACCESS_DENIED: no
/// owner known means nobody is BlueZ), then the path and interface, the member and its signature
/// (UNKNOWN_METHOD), then the passkey's six digits (REJECTED).
fn screen(m: &Message, owner: Option<&str>) -> Screen {
    let sender = m.sender();
    if owner.is_none() || sender.as_deref() != owner {
        return Screen::Refuse(ACCESS_DENIED);
    }
    if m.path().as_deref() != Some(AGENT_PATH) || m.interface().as_deref() != Some(AGENT_INTERFACE) {
        return Screen::Refuse(UNKNOWN_METHOD);
    }
    match agent_request(m) {
        None => Screen::Refuse(UNKNOWN_METHOD),
        Some(AgentRequest::DisplayPasskey { passkey, .. } | AgentRequest::RequestConfirmation { passkey, .. }) if passkey > 999_999 => {
            Screen::Refuse(REJECTED)
        }
        Some(r @ (AgentRequest::Cancel | AgentRequest::Release)) => Screen::AckAndDeliver(r),
        Some(r) => Screen::Deliver(r),
    }
}

/// Keeps `m` for its answer; beyond MAX_HELD the oldest comes back, to be rejected.
fn hold(held: &mut VecDeque<(AgentId, Message)>, id: AgentId, m: Message) -> Option<Message> {
    held.push_back((id, m));
    if held.len() > MAX_HELD { held.pop_front().map(|(_, m)| m) } else { None }
}

/// A call to answer now, with its outcome (`answer`).
type Answer = (Message, Result<(), &'static str>);

/// What becomes of a screened call `m` (serial `id`): the calls to answer now with their outcome,
/// and the request told to the panel. A call expecting no reply (BlueZ's `DisplayPasskey`) is told,
/// never held, so it never evicts one that needs an answer; BlueZ's `Cancel` ends its pending
/// requests: the held calls are dropped unanswered.
fn route(held: &mut VecDeque<(AgentId, Message)>, id: AgentId, m: Message, screened: Screen) -> (Vec<Answer>, Option<AgentRequest>) {
    match screened {
        Screen::Refuse(name) => (vec![(m, Err(name))], None),
        Screen::AckAndDeliver(request) => {
            if request == AgentRequest::Cancel {
                held.clear();
            }
            (vec![(m, Ok(()))], Some(request))
        }
        Screen::Deliver(request) if m.get_no_reply() => (Vec::new(), Some(request)),
        Screen::Deliver(request) => (hold(held, id, m).map(|evicted| (evicted, Err(REJECTED))).into_iter().collect(), Some(request)),
    }
}

/// Removes the held call `id`: None when unknown or already answered.
fn take(held: &mut VecDeque<(AgentId, Message)>, id: AgentId) -> Option<Message> {
    let i = held.iter().position(|(h, _)| *h == id)?;
    held.remove(i).map(|(_, m)| m)
}

/// A `NoReply` once the owner was asked again (`answer`: the owner's unique name, None when
/// `org.bluez` has none): BlueZ still there under the same name, a remote error that shows
/// `failed`; gone or replaced, the action ends silently.
fn rechecked(known: Option<&str>, answer: Option<&str>) -> ActError {
    match (known, answer) {
        (Some(k), Some(a)) if k == a => ActError::Remote(NO_REPLY.into()),
        _ => ActError::Gone,
    }
}

/// Who answers for `org.bluez`.
#[derive(Debug)]
enum Owner {
    /// `GetNameOwner` sent with this serial; calls wait in `queued`.
    Asking(u32),
    /// BlueZ's unique name: every call goes there.
    Known(String),
    /// No BlueZ on the bus: every call is answered `Gone`.
    Absent,
}

/// The acting connection (see the module's doc). Calls are queued in libdbus until `flush`;
/// answers come from `read`.
pub struct BtAct {
    channel: Channel,
    owner: Owner,
    /// Calls made while the owner was still asked for, in order.
    queued: Vec<ActCall>,
    /// Calls sent, by serial.
    pending: BTreeMap<u32, ActCall>,
    /// Events `read` delivers first.
    ready: Vec<BtEvent>,
    /// Agent calls waiting for `reply`, oldest first (at most MAX_HELD).
    held: VecDeque<(AgentId, Message)>,
    /// `RegisterAgent` was sent: `close` unregisters.
    registered: bool,
    /// `GetNameOwner` sent again after a `NoReply` (its serial), and the calls waiting for it.
    rechecking: Option<(u32, Vec<ActCall>)>,
    closed: bool,
}

impl BtAct {
    /// The system bus ($DBUS_SYSTEM_BUS_ADDRESS, else libdbus's default socket). Blocking connect
    /// and Hello, once.
    pub fn system() -> io::Result<BtAct> {
        BtAct::start(Channel::get_private(BusType::System).map_err(failed)?)
    }

    /// The bus at `address` (tests: a PrivateBus).
    pub fn at(address: &str) -> io::Result<BtAct> {
        let mut channel = Channel::open_private(address).map_err(failed)?;
        channel.register().map_err(failed)?;
        BtAct::start(channel)
    }

    fn start(mut channel: Channel) -> io::Result<BtAct> {
        channel.set_watch_enabled(true);
        let mut act = BtAct {
            channel,
            owner: Owner::Absent,
            queued: Vec::new(),
            pending: BTreeMap::new(),
            ready: Vec::new(),
            held: VecDeque::new(),
            registered: false,
            rechecking: None,
            closed: false,
        };
        let serial = name_owner().and_then(|m| act.post(m)).ok_or_else(|| io::Error::other("GetNameOwner not sent"))?;
        act.owner = Owner::Asking(serial);
        Ok(act)
    }

    /// A CLOEXEC duplicate of the connection's fd, for a calloop Generic source (READ, level).
    pub fn watch_fd(&mut self) -> io::Result<OwnedFd> {
        let fd = self.channel.watch().fd;
        // SAFETY: `fd` is libdbus's socket, open as long as `self.channel`
        // lives; it is only borrowed for the duplication (F_DUPFD_CLOEXEC).
        unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()
    }

    /// The only place a message leaves; Some(its serial) once libdbus queued it.
    fn post(&mut self, m: Message) -> Option<u32> {
        self.channel.send(m).ok()
    }

    /// Asks `call`: sent to BlueZ's unique name (queued while it is still asked for), or answered at
    /// the next `read` without a round-trip when there is no BlueZ, no connection or no valid path.
    /// `flush` writes it.
    pub fn call(&mut self, call: ActCall) {
        match &self.owner {
            _ if self.closed => self.ready.push(BtEvent::Answer { call, result: Err(ActError::Gone) }),
            Owner::Absent => self.ready.push(BtEvent::Answer { call, result: Err(ActError::Gone) }),
            Owner::Asking(_) => self.queued.push(call),
            Owner::Known(owner) => {
                let owner = owner.clone();
                self.dispatch(call, &owner);
            }
        }
    }

    /// Builds `call` for `owner` and posts it, kept by serial; an unbuildable one is answered at once.
    fn dispatch(&mut self, call: ActCall, owner: &str) {
        match message(&call, owner).map(|m| self.post(m)) {
            Some(Some(serial)) => {
                self.pending.insert(serial, call);
            }
            Some(None) => self.ready.push(BtEvent::Answer { call, result: Err(ActError::Gone) }),
            None => self.ready.push(BtEvent::Answer { call, result: Err(ActError::Remote(INVALID_ARGS.into())) }),
        }
    }

    /// Stops waiting for `call`: its answer, if it ever comes, is dropped (a queued one is never
    /// sent).
    pub fn forget(&mut self, call: &ActCall) {
        if let Some(serial) = self.pending.iter().find(|(_, c)| *c == call).map(|(s, _)| *s) {
            self.pending.remove(&serial);
        } else if let Some(i) = self.queued.iter().position(|c| c == call) {
            self.queued.remove(i);
        } else if let Some((_, calls)) = self.rechecking.as_mut()
            && let Some(i) = calls.iter().position(|c| c == call)
        {
            calls.remove(i);
        }
    }

    /// Reads without blocking (read_write(Some(0))) and drains every queued message. What `call`
    /// or `flush` left comes first.
    pub fn read(&mut self) -> Vec<BtEvent> {
        let mut out = std::mem::take(&mut self.ready);
        if self.closed {
            return out;
        }
        let lost = self.channel.read_write(Some(Duration::ZERO)).is_err();
        if self.drain(&mut out, lost) {
            self.settle(&mut out);
        }
        out
    }

    /// Writes libdbus's outgoing queue (blocking, as the tray's `SessionBus::flush`: only the bus
    /// daemon reads this socket). libdbus also reads then, so what arrived is drained into what the
    /// next `read` delivers: the caller must `read()` after it, the fd may no longer be readable.
    pub fn flush(&mut self) {
        if self.closed {
            return;
        }
        let mut out = Vec::new();
        self.settle(&mut out);
        self.ready.extend(out);
    }

    /// Flushes and drains until a drain posts nothing more, so no message is left in libdbus's
    /// queue behind a quiet fd.
    fn settle(&mut self, out: &mut Vec<BtEvent>) {
        while !self.closed {
            self.channel.flush();
            if !self.drain(out, false) {
                break;
            }
        }
    }

    /// Pops every message libdbus holds; true when a message was posted meanwhile (a queued call
    /// sent, a refusal). A lost connection answers every call in flight `Gone`, then `Closed`.
    fn drain(&mut self, out: &mut Vec<BtEvent>, mut lost: bool) -> bool {
        let mut posted = false;
        while let Some(mut m) = self.channel.pop_message() {
            match m.msg_type() {
                MessageType::MethodReturn | MessageType::Error => {
                    let serial = m.get_reply_serial();
                    if matches!(self.owner, Owner::Asking(s) if Some(s) == serial) {
                        posted |= self.owned(&m, out);
                    } else if self.rechecking.as_ref().is_some_and(|(s, _)| Some(*s) == serial) {
                        self.recheck_answered(&m, out);
                    } else if let Some(call) = serial.and_then(|s| self.pending.remove(&s)) {
                        let result = match m.as_result() {
                            Ok(_) => Ok(()),
                            Err(e) => Err(act_error(e.name().unwrap_or(""))),
                        };
                        match result {
                            Err(ActError::Remote(why)) if why == NO_REPLY => posted |= self.recheck(call, out),
                            result => out.push(BtEvent::Answer { call, result }),
                        }
                    }
                }
                MessageType::MethodCall => posted |= self.agent_call(m, out),
                MessageType::Signal if m.interface().is_some_and(|i| &*i == LOCAL) => lost = true,
                MessageType::Signal => {}
            }
        }
        if lost || !self.channel.is_connected() {
            self.closed = true;
            let pending = std::mem::take(&mut self.pending).into_values();
            let rechecking = self.rechecking.take().map(|(_, calls)| calls).unwrap_or_default();
            for call in pending.chain(std::mem::take(&mut self.queued)).chain(rechecking) {
                out.push(BtEvent::Answer { call, result: Err(ActError::Gone) });
            }
            out.push(BtEvent::Closed);
        }
        posted
    }

    /// `GetNameOwner`'s answer: the queued calls sent to the owner in order, or all answered `Gone`.
    /// True when one was posted.
    fn owned(&mut self, reply: &Message, out: &mut Vec<BtEvent>) -> bool {
        let owner = match reply.msg_type() {
            MessageType::MethodReturn => reply.read1::<&str>().ok().map(String::from),
            _ => None,
        };
        let queued = std::mem::take(&mut self.queued);
        match owner {
            Some(owner) => {
                self.owner = Owner::Known(owner.clone());
                // First: one connection's messages are handled in order, so BlueZ has the agent
                // before any `Pair`.
                self.registered = self.agent_manager(&owner, ActMethod::RegisterAgent);
                let sent = self.registered || !queued.is_empty();
                for call in queued {
                    self.dispatch(call, &owner);
                }
                out.append(&mut self.ready);
                sent
            }
            None => {
                self.owner = Owner::Absent;
                out.extend(queued.into_iter().map(|call| BtEvent::Answer { call, result: Err(ActError::Gone) }));
                false
            }
        }
    }

    /// `call` got `NoReply`: BlueZ may have left (the bus answers so for a recipient gone without
    /// replying) or timed out. Its answer waits for `GetNameOwner` asked again (one at a time; the
    /// calls meeting a `NoReply` meanwhile wait for the same one). True when it was posted; not
    /// posted, the call is answered `Gone` (the connection is going).
    fn recheck(&mut self, call: ActCall, out: &mut Vec<BtEvent>) -> bool {
        if let Some((_, calls)) = self.rechecking.as_mut() {
            calls.push(call);
            return false;
        }
        match name_owner().and_then(|m| self.post(m)) {
            Some(serial) => {
                self.rechecking = Some((serial, vec![call]));
                true
            }
            None => {
                out.push(BtEvent::Answer { call, result: Err(ActError::Gone) });
                false
            }
        }
    }

    /// The owner asked again: each waiting call answered `rechecked`. BlueZ gone or replaced, the
    /// owner is forgotten: no later call (nor `UnregisterAgent`) goes to the old unique name.
    fn recheck_answered(&mut self, reply: &Message, out: &mut Vec<BtEvent>) {
        let now = match reply.msg_type() {
            MessageType::MethodReturn => reply.read1::<&str>().ok(),
            _ => None,
        };
        let known = match &self.owner {
            Owner::Known(owner) => Some(owner.as_str()),
            _ => None,
        };
        let error = rechecked(known, now);
        if error == ActError::Gone {
            self.owner = Owner::Absent;
        }
        let calls = self.rechecking.take().map(|(_, calls)| calls).unwrap_or_default();
        out.extend(calls.into_iter().map(|call| BtEvent::Answer { call, result: Err(error.clone()) }));
    }

    /// Calls waiting for an answer, queued ones included (`GetNameOwner` is not one).
    pub fn in_flight(&self) -> usize {
        self.queued.len() + self.pending.len() + self.rechecking.as_ref().map_or(0, |(_, calls)| calls.len())
    }

    /// The panel's answer to the held agent call `id`; an unknown (or already answered) `id` does
    /// nothing. `flush` writes it.
    pub fn reply(&mut self, id: AgentId, reply: AgentReply) {
        let Some(m) = take(&mut self.held, id) else { return };
        let outcome = match reply {
            AgentReply::Ok => Ok(()),
            AgentReply::Rejected => Err(REJECTED),
        };
        self.respond(&m, outcome);
    }

    /// Posts `answer(m, outcome)` unless `m` expects no reply; true when posted.
    fn respond(&mut self, m: &Message, outcome: Result<(), &'static str>) -> bool {
        !m.get_no_reply() && self.post(answer(m, outcome)).is_some()
    }

    /// `AgentManager1.RegisterAgent` or `UnregisterAgent` for AGENT_PATH, to `owner`; no reply
    /// expected (a refused registration shows up as a failed `Pair`). True when posted.
    fn agent_manager(&mut self, owner: &str, method: ActMethod) -> bool {
        let Ok(agent) = Path::new(AGENT_PATH) else { return false };
        let Some(m) = build(owner, AGENT_MANAGER_PATH, method) else { return false };
        let mut m = if method == ActMethod::RegisterAgent { m.append2(agent, CAPABILITY) } else { m.append1(agent) };
        m.set_no_reply(true);
        self.post(m).is_some()
    }

    /// An agent call: screened then routed (refused, acknowledged and told, or held and told). A
    /// `Release` means BlueZ dropped the agent itself: `close` unregisters nothing after it.
    fn agent_call(&mut self, m: Message, out: &mut Vec<BtEvent>) -> bool {
        let owner = match &self.owner {
            Owner::Known(owner) => Some(owner.clone()),
            _ => None,
        };
        let Some(serial) = m.get_serial() else { return false };
        let id = AgentId(serial);
        let screened = screen(&m, owner.as_deref());
        let (answers, request) = route(&mut self.held, id, m, screened);
        let mut posted = false;
        for (m, outcome) in answers {
            posted |= self.respond(&m, outcome);
        }
        if let Some(request) = request {
            if request == AgentRequest::Release {
                self.registered = false;
            }
            out.push(BtEvent::Agent { id, request });
        }
        posted
    }

    /// Rejects every held agent call, unregisters the agent, writes what is queued, then closes
    /// the connection.
    pub fn close(mut self) {
        for (_, m) in std::mem::take(&mut self.held) {
            self.respond(&m, Err(REJECTED));
        }
        if let (true, Owner::Known(owner)) = (self.registered, &self.owner) {
            let owner = owner.clone();
            self.agent_manager(&owner, ActMethod::UnregisterAgent);
        }
        self.flush();
    }
}

/// A connection error as an io::Error naming it.
fn failed(e: dbus::Error) -> io::Error {
    io::Error::other(e.name().unwrap_or("org.freedesktop.DBus.Error.Failed").to_string())
}

#[cfg(test)]
mod tests;
