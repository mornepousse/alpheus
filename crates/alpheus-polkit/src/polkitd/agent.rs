//! The agent's dispatch: polkitd's calls in, effects out. Pure: no bus, no process, so the loop
//! applies the effects and the tests read them.
//!
//! Never:
//! - leave a `BeginAuthentication` without exactly one reply (polkitd waits on it for good);
//! - serve a call from anyone but the unique name that owned polkit at registration;
//! - log or `Debug` a request: the cookie and the message stay out of every line.
//!
//! See: docs/features/polkit.md.

use crate::register::AGENT_PATH;
use alpheus_common::polkit_request::request::{MAX_COOKIE, Request};
use alpheus_common::polkit_request::{identity::Identity, probe::HelperPaths};
use dbus::Message;
use dbus::arg::{PropMap, RefArg};
use dbus::message::MessageType;
use std::collections::{HashMap, VecDeque};
use std::ffi::CStr;
use std::process::ExitStatus;

pub const AGENT_IFACE: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";
pub const CANCELLED: &str = "org.freedesktop.PolicyKit1.Error.Cancelled";

/// Held requests waiting behind the running one: polkit sends a few at most, and each holds a
/// request in memory, so a flood from a confused peer cannot grow the resident.
pub const MAX_QUEUED: usize = 16;

const ACCESS_DENIED: &str = "org.freedesktop.DBus.Error.AccessDenied";
const INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";
const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
const UNKNOWN_OBJECT: &str = "org.freedesktop.DBus.Error.UnknownObject";
const INTROSPECTABLE: &str = "org.freedesktop.DBus.Introspectable";

const INTROSPECTION: &str = concat!(
    "<node><interface name=\"org.freedesktop.PolicyKit1.AuthenticationAgent\">",
    "<method name=\"BeginAuthentication\">",
    "<arg type=\"s\" name=\"action_id\" direction=\"in\"/>",
    "<arg type=\"s\" name=\"message\" direction=\"in\"/>",
    "<arg type=\"s\" name=\"icon_name\" direction=\"in\"/>",
    "<arg type=\"a{ss}\" name=\"details\" direction=\"in\"/>",
    "<arg type=\"s\" name=\"cookie\" direction=\"in\"/>",
    "<arg type=\"a(sa{sv})\" name=\"identities\" direction=\"in\"/>",
    "</method>",
    "<method name=\"CancelAuthentication\">",
    "<arg type=\"s\" name=\"cookie\" direction=\"in\"/>",
    "</method></interface></node>"
);

/// What the loop must do after a call or an exit.
pub enum Effect {
    Send(Message),
    Start(Request),
    /// SIGTERM the running prompt.
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptOutcome {
    Authenticated,
    Cancelled,
    Failed,
}

impl PromptOutcome {
    /// 0 authenticated, 1 cancelled, anything else (2, a signal) failed.
    pub fn of(status: ExitStatus) -> PromptOutcome {
        match status.code() {
            Some(0) => PromptOutcome::Authenticated,
            Some(1) => PromptOutcome::Cancelled,
            _ => PromptOutcome::Failed,
        }
    }
}

/// A `BeginAuthentication` whose reply is held.
struct Held {
    call: Message,
    request: Request,
}

struct Running {
    held: Held,
    /// A `CancelAuthentication` (or the shutdown) asked the prompt to stop: the reply is Cancelled
    /// whatever the exit status says.
    stopping: bool,
}

pub struct Agent {
    owner: String,
    helper: Box<dyn Fn() -> HelperPaths>,
    running: Option<Running>,
    queue: VecDeque<Held>,
}

fn error(call: &Message, name: &str, text: &CStr) -> Effect {
    let name = dbus::strings::ErrorName::new(name).expect("fixed error names are valid");
    Effect::Send(call.error(&name, text))
}

fn cancelled(call: &Message) -> Effect {
    error(call, CANCELLED, c"Cancelled")
}

impl Agent {
    pub fn new(polkit_owner: String, helper: Box<dyn Fn() -> HelperPaths>) -> Agent {
        Agent { owner: polkit_owner, helper, running: None, queue: VecDeque::new() }
    }

    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn on_call(&mut self, call: Message) -> Vec<Effect> {
        if call.msg_type() != MessageType::MethodCall {
            return Vec::new();
        }
        let member = call.member().map(|m| m.to_string()).unwrap_or_default();
        let iface = call.interface().map(|i| i.to_string());
        if iface.as_deref() == Some(INTROSPECTABLE) && member == "Introspect" {
            if call.path().is_none_or(|p| &*p != AGENT_PATH) {
                return vec![error(&call, UNKNOWN_OBJECT, c"Unknown object")];
            }
            return vec![Effect::Send(call.method_return().append1(INTROSPECTION))];
        }
        let ours =
            matches!(member.as_str(), "BeginAuthentication" | "CancelAuthentication") && iface.as_deref().is_none_or(|i| i == AGENT_IFACE);
        if !ours {
            return vec![error(&call, UNKNOWN_METHOD, c"Unknown method")];
        }
        if call.path().is_none_or(|p| &*p != AGENT_PATH) {
            return vec![error(&call, UNKNOWN_OBJECT, c"Unknown object")];
        }
        if call.sender().is_none_or(|s| *s != self.owner) {
            return vec![error(&call, ACCESS_DENIED, c"Not polkit")];
        }
        if member == "BeginAuthentication" { self.begin(call) } else { self.cancel(&call) }
    }

    fn begin(&mut self, call: Message) -> Vec<Effect> {
        let Some(request) = self.request_of(&call) else {
            return vec![error(&call, INVALID_ARGS, c"Invalid arguments")];
        };
        let held = Held { call, request };
        if self.running.is_some() {
            if self.queue.len() >= MAX_QUEUED {
                return vec![cancelled(&held.call)];
            }
            self.queue.push_back(held);
            return Vec::new();
        }
        let start = Effect::Start(held.request.clone());
        self.running = Some(Running { held, stopping: false });
        vec![start]
    }

    /// The request out of a call's six arguments; `None` for anything malformed, a cookie over
    /// the cap included (cutting it would break the authentication).
    fn request_of(&self, call: &Message) -> Option<Request> {
        type Args = (String, String, String, HashMap<String, String>, String, Vec<(String, PropMap)>);
        let (_action, message, _icon, _details, cookie, ids) = call.read_all::<Args>().ok()?;
        if cookie.len() > MAX_COOKIE {
            return None;
        }
        let identities = ids.iter().filter_map(|(kind, details)| identity(kind, details)).collect();
        Some(Request { cookie, message, identities, helper: (self.helper)() })
    }

    fn cancel(&mut self, call: &Message) -> Vec<Effect> {
        let Ok(cookie) = call.read1::<String>() else {
            return vec![error(call, INVALID_ARGS, c"Invalid arguments")];
        };
        let mut out = vec![Effect::Send(call.method_return())];
        if let Some(run) = self.running.as_mut().filter(|r| r.held.request.cookie == cookie) {
            if !run.stopping {
                run.stopping = true;
                out.push(Effect::Stop);
            }
        } else if let Some(i) = self.queue.iter().position(|h| h.request.cookie == cookie)
            && let Some(held) = self.queue.remove(i)
        {
            out.push(cancelled(&held.call));
        }
        out
    }

    /// The running prompt ended: its held call gets its one reply (empty only when it
    /// authenticated and nobody asked it to stop), then the next queued request starts.
    pub fn on_prompt_exit(&mut self, outcome: PromptOutcome) -> Vec<Effect> {
        let Some(run) = self.running.take() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if outcome == PromptOutcome::Authenticated && !run.stopping {
            out.push(Effect::Send(run.held.call.method_return()));
        } else {
            out.push(cancelled(&run.held.call));
        }
        if let Some(next) = self.queue.pop_front() {
            out.push(Effect::Start(next.request.clone()));
            self.running = Some(Running { held: next, stopping: false });
        }
        out
    }

    /// SIGTERM or SIGINT: every held call is Cancelled and the running prompt stopped.
    pub fn on_shutdown(&mut self) -> Vec<Effect> {
        let mut out = Vec::new();
        if let Some(run) = self.running.take() {
            out.push(Effect::Stop);
            out.push(cancelled(&run.held.call));
        }
        out.extend(self.queue.drain(..).map(|h| cancelled(&h.call)));
        out
    }
}

/// `unix-user`/`uid` and `unix-group`/`gid`, the number a `u32` variant; anything else is skipped.
fn identity(kind: &str, details: &PropMap) -> Option<Identity> {
    let number = |key: &str| details.get(key).and_then(|v| v.0.as_u64()).and_then(|n| u32::try_from(n).ok());
    match kind {
        "unix-user" => number("uid").map(Identity::User),
        "unix-group" => number("gid").map(Identity::Group),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
