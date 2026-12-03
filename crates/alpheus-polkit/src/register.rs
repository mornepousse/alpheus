//! Registering with polkitd: which session to register for, the calls, and what a failure means.
//!
//! Never:
//! - ask logind when the environment already names the session, nor after the start: the lookups
//!   are blocking calls with a 5 s reply timeout, made once;
//! - put anything of the registration in a log: the session id stays out of it.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md (resident: polkit side).

use dbus::Message;
use dbus::Path;
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::channel::Channel;
use std::time::Duration;

pub const AGENT_PATH: &str = "/org/alpheus/PolkitAgent";
pub const POLKIT_NAME: &str = "org.freedesktop.PolicyKit1";
pub const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
pub const AUTHORITY_IFACE: &str = "org.freedesktop.PolicyKit1.Authority";

const LOGIND: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER: &str = "org.freedesktop.login1.Manager";
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// How a failed start is told apart (Decision 7): polkit refused us, or is not up yet.
#[derive(Debug, PartialEq, Eq)]
pub enum StartFailure {
    Refused,
    NotReady,
}

/// The first non-empty of the environment, logind by pid, logind's display session; later ones
/// are asked only when the earlier ones gave nothing.
pub fn session_id(
    env: Option<String>,
    by_pid: impl FnOnce() -> Option<String>,
    display: impl FnOnce() -> Option<String>,
) -> Option<String> {
    env.filter(|s| !s.is_empty()).or_else(|| by_pid().filter(|s| !s.is_empty())).or_else(|| display().filter(|s| !s.is_empty()))
}

/// `LC_ALL`, `LC_MESSAGES`, `LANG`: the first non-empty, else `C`.
pub fn locale(var: impl Fn(&str) -> Option<String>) -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| var(k).filter(|v| !v.is_empty())).unwrap_or_else(|| "C".into())
}

/// The subject polkit wants: `("unix-session", {"session-id": <s>})`.
fn subject(session: &str) -> (&'static str, PropMap) {
    let mut details = PropMap::new();
    details.insert("session-id".into(), Variant(Box::new(session.to_string()) as Box<dyn RefArg>));
    ("unix-session", details)
}

fn authority_call(member: &str) -> Message {
    Message::new_method_call(POLKIT_NAME, AUTHORITY_PATH, AUTHORITY_IFACE, member).expect("fixed names are valid")
}

/// `RegisterAuthenticationAgent(subject, locale, object_path)`: the path is a string (`s`), as
/// polkit's API has it, not a D-Bus path.
pub fn register_call(session: &str, locale: &str) -> Message {
    authority_call("RegisterAuthenticationAgent").append3(subject(session), locale, AGENT_PATH)
}

/// `UnregisterAuthenticationAgent(subject, object_path)`.
pub fn unregister_call(session: &str) -> Message {
    authority_call("UnregisterAuthenticationAgent").append2(subject(session), AGENT_PATH)
}

/// Refusal when polkit itself answered with one of its errors, not ready for anything else
/// (no service yet, no reply, a dropped connection).
pub fn classify(error_name: Option<&str>) -> StartFailure {
    match error_name {
        Some(n) if n.starts_with("org.freedesktop.PolicyKit1.Error.") => StartFailure::Refused,
        _ => StartFailure::NotReady,
    }
}

fn logind_call(member: &str) -> Message {
    Message::new_method_call(LOGIND, LOGIND_PATH, LOGIND_MANAGER, member).expect("fixed names are valid")
}

/// One property of a logind object.
fn property<T: for<'a> dbus::arg::Get<'a> + 'static>(c: &Channel, path: Path<'static>, iface: &str, name: &str) -> Option<T> {
    let msg = Message::new_method_call(LOGIND, path, "org.freedesktop.DBus.Properties", "Get").ok()?.append2(iface, name);
    let reply = c.send_with_reply_and_block(msg, REPLY_TIMEOUT).ok()?;
    let v: Variant<T> = reply.read1().ok()?;
    Some(v.0)
}

/// The session logind places this process in (`GetSessionByPID`, then its `Id`).
pub fn logind_by_pid(c: &Channel) -> Option<String> {
    let reply = c.send_with_reply_and_block(logind_call("GetSessionByPID").append1(std::process::id()), REPLY_TIMEOUT).ok()?;
    let path: Path<'static> = reply.read1().ok()?;
    property(c, path, "org.freedesktop.login1.Session", "Id")
}

/// The user's display session (`GetUser(uid)`, then its `Display`: `(so)`).
pub fn logind_display(c: &Channel) -> Option<String> {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let reply = c.send_with_reply_and_block(logind_call("GetUser").append1(uid), REPLY_TIMEOUT).ok()?;
    let path: Path<'static> = reply.read1().ok()?;
    let (id, _): (String, Path<'static>) = property(c, path, "org.freedesktop.login1.User", "Display")?;
    Some(id)
}

#[cfg(test)]
mod tests;
