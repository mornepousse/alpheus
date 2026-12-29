//! The resident's loop: one `poll` on the bus, the signalfd and the prompt's pidfd, no timeout.
//!
//! Never:
//! - add a timer, a thread or a poll interval: the resident wakes for the bus, a signal or its
//!   prompt, and for nothing else;
//! - log anything but fixed words: no action, message, cookie, identity or path;
//! - signal a pid it did not start.
//!
//! See: docs/features/polkit.md.

mod poll;

use crate::log::log;
use crate::polkitd::agent::Agent;
use crate::polkitd::register::{
    POLKIT_NAME, StartFailure, classify, locale, logind_by_pid, logind_display, register_call, session_id, unregister_call,
};
use crate::process::prompt::Prompt;
use alpheus_common::polkit_request::probe::probe_helper;
use dbus::Message;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use std::ffi::OsString;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILURE: i32 = 1;
/// Not here: registration refused, no Wayland, no prompt binary. The unit lists it in
/// `RestartPreventExitStatus`.
pub const EXIT_NOT_HERE: i32 = 3;

const PROMPT_NAME: &str = "alpheus-polkit-prompt";
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
const MATCH_RULE: &str = "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.PolicyKit1'";

/// Why the loop ended.
enum Ending {
    Signal,
    Failure,
}

struct Resident {
    channel: Channel,
    agent: Agent,
    prompt_bin: PathBuf,
    prompt: Option<Prompt>,
}

/// The prompt binary: `--prompt`'s path if it exists, else `alpheus-polkit-prompt` beside the
/// running executable if that exists.
pub fn prompt_path(arg: Option<PathBuf>, exe: io::Result<PathBuf>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    match arg {
        Some(path) => exists(&path).then_some(path),
        None => exe.ok()?.parent().map(|dir| dir.join(PROMPT_NAME)).filter(|p| exists(p)),
    }
}

/// `--prompt <path>` and nothing else; `Err` for any other argument.
fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Option<PathBuf>, ()> {
    let mut prompt = None;
    while let Some(arg) = args.next() {
        if arg == "--prompt" {
            prompt = Some(PathBuf::from(args.next().ok_or(())?));
        } else {
            return Err(());
        }
    }
    Ok(prompt)
}

/// SIGTERM and SIGINT blocked and read through a signalfd.
fn signal_fd() -> io::Result<OwnedFd> {
    // SAFETY: a zeroed sigset is then initialised by sigemptyset/sigaddset before use; the mask
    // is changed for this thread, the only one (nothing else is started).
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        if libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()) != 0 {
            return Err(io::Error::last_os_error());
        }
        let fd = libc::signalfd(-1, &set, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(OwnedFd::from_raw_fd(fd))
    }
}

fn call_block(c: &Channel, msg: Message) -> Result<Message, dbus::Error> {
    c.send_with_reply_and_block(msg, REPLY_TIMEOUT)
}

/// Asks the bus daemon to activate polkitd: `GetNameOwner` does not, and polkitd is
/// bus-activated, so at login nothing may have started it yet. The result is not read: an
/// error falls through to `polkit_owner`, which reports "polkit not ready".
fn start_polkit(c: &Channel) {
    if let Ok(m) = Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "StartServiceByName") {
        let _ = call_block(c, m.append2(POLKIT_NAME, 0u32));
    }
}

/// The unique name that owns polkit now.
fn polkit_owner(c: &Channel) -> Option<String> {
    let msg = Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner")
        .ok()?
        .append1(POLKIT_NAME);
    call_block(c, msg).ok()?.read1().ok()
}

fn watch_owner_changes(c: &Channel) -> bool {
    Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch")
        .is_ok_and(|m| call_block(c, m.append1(MATCH_RULE)).is_ok())
}

/// Whether the bus daemon says polkit's name left its owner. The sender is checked: a peer can
/// unicast a forged signal, and each false alarm is an exit that counts against the unit's
/// start limit.
fn is_owner_change(m: &Message) -> bool {
    m.msg_type() == MessageType::Signal
        && m.sender().is_some_and(|s| &*s == "org.freedesktop.DBus")
        && m.interface().is_some_and(|i| &*i == "org.freedesktop.DBus")
        && m.member().is_some_and(|n| &*n == "NameOwnerChanged")
        // A name appearing from nobody is polkitd's bus activation, not a restart: the owner
        // read right after it is the new one.
        && m.read3::<&str, &str, &str>().is_ok_and(|(name, old, _)| name == POLKIT_NAME && !old.is_empty())
}

fn is_disconnect(m: &Message) -> bool {
    m.msg_type() == MessageType::Signal && m.interface().is_some_and(|i| &*i == "org.freedesktop.DBus.Local")
}

/// The resident: its exit status (`EXIT_OK` on SIGTERM or SIGINT, `EXIT_FAILURE` to be restarted,
/// `EXIT_NOT_HERE` to stay down).
pub fn run(args: impl Iterator<Item = OsString>) -> i32 {
    let Ok(arg) = parse_args(args) else {
        log("bad argument");
        return EXIT_NOT_HERE;
    };
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    let Some(prompt_bin) = prompt_path(arg, std::env::current_exe(), |p| p.is_file()).filter(|_| wayland) else {
        log("no prompt possible");
        return EXIT_NOT_HERE;
    };
    let Ok(signals) = signal_fd() else {
        log("no signalfd");
        return EXIT_FAILURE;
    };
    let Ok(mut channel) = Channel::get_private(BusType::System) else {
        log("no system bus");
        return EXIT_FAILURE;
    };
    channel.set_watch_enabled(true);
    let by_pid = || logind_by_pid(&channel);
    let display = || logind_display(&channel);
    let Some(session) = session_id(std::env::var("XDG_SESSION_ID").ok(), by_pid, display) else {
        log("no session");
        return EXIT_FAILURE;
    };
    // The match comes before the owner is read: a polkitd restart between the two is queued as
    // a signal, and the first drain turns it into an exit.
    if !watch_owner_changes(&channel) {
        log("no owner watch");
        return EXIT_FAILURE;
    }
    start_polkit(&channel);
    let Some(owner) = polkit_owner(&channel) else {
        log("polkit not ready");
        return EXIT_FAILURE;
    };
    if let Err(code) = register(&channel, &session) {
        return code;
    }
    let agent = Agent::new(owner, Box::new(|| probe_helper(|p| p.exists())));
    let mut resident = Resident { channel, agent, prompt_bin, prompt: None };
    match resident.run(&signals) {
        Ending::Signal => stop(resident, &session),
        Ending::Failure => EXIT_FAILURE,
    }
}

/// Registers the agent for `session` with polkitd; the exit code to leave with when it refuses or
/// polkitd is not ready.
fn register(channel: &Channel, session: &str) -> Result<(), i32> {
    let locale = locale(|k| std::env::var(k).ok());
    if let Err(e) = call_block(channel, register_call(session, &locale)) {
        return Err(match classify(e.name()) {
            StartFailure::Refused => {
                log("registration refused");
                EXIT_NOT_HERE
            }
            StartFailure::NotReady => {
                log("polkit not ready");
                EXIT_FAILURE
            }
        });
    }
    log("registered");
    Ok(())
}

/// The shutdown after a signal: the pending requests are cancelled, the prompt is dropped and the
/// agent unregistered.
fn stop(mut resident: Resident, session: &str) -> i32 {
    let effects = resident.agent.on_shutdown();
    resident.apply(effects);
    // Dropping the prompt SIGKILLs and reaps it, bounded: a prompt that ignores SIGTERM
    // cannot hold the shutdown (the Cancelled replies are already flushed).
    drop(resident.prompt.take());
    let _ = call_block(&resident.channel, unregister_call(session));
    log("stopped");
    EXIT_OK
}

#[cfg(test)]
mod poll_tests;
#[cfg(test)]
mod tests;
