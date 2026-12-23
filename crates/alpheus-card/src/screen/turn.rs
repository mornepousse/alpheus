//! One card on screen across alpheus: the polkit prompt, the keyring prompt and the pinentry are
//! separate programs, and two cards with the keyboard to themselves would fight for the keys. Each
//! takes its turn, an exclusive `flock` on one file under `$XDG_RUNTIME_DIR`, before it shows its
//! card, and lets go when it ends.
//!
//! Never:
//! - poll for the lock: a busy turn is waited for by one thread blocked in `flock`, which hands the
//!   turn over and ends; a free one starts no thread at all;
//! - keep a turn nobody waits for: the waiter that finds its receiver gone drops it at once.
//!
//! See: docs/decisions.md, "One card on screen: a shared lock under the runtime directory".

use std::fs::OpenOptions;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use smithay_client_toolkit::reexports::calloop::channel::{self, Channel};

/// The lock file, under `$XDG_RUNTIME_DIR`.
pub const LOCK_FILE: &str = "alpheus-card.lock";

/// The right to show a card; dropping it lets the next program show its own.
pub struct Turn {
    _fd: OwnedFd,
}

pub enum Ask {
    /// Nobody else had it.
    Now(Turn),
    /// Another card is up: the turn comes on this channel when it closes.
    Later(Channel<Turn>),
}

/// `flock(fd, op)`, again while a signal interrupts it.
fn flock(fd: &OwnedFd, op: libc::c_int) -> io::Result<()> {
    loop {
        // SAFETY: flock(2) on a descriptor this function borrows.
        if unsafe { libc::flock(fd.as_raw_fd(), op) } == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Asks for the turn: `Now` when the lock is free, else `Later` with the channel a short-lived
/// thread hands it on. The file is created private (0600), never through a symbolic link.
pub fn ask_turn(runtime_dir: &Path) -> io::Result<Ask> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(runtime_dir.join(LOCK_FILE))?;
    let fd = OwnedFd::from(file);
    match flock(&fd, libc::LOCK_EX | libc::LOCK_NB) {
        Ok(()) => return Ok(Ask::Now(Turn { _fd: fd })),
        Err(e) if e.raw_os_error() == Some(libc::EWOULDBLOCK) => {}
        Err(e) => return Err(e),
    }
    let (sender, receiver) = channel::channel();
    std::thread::Builder::new().name("card-turn".into()).spawn(move || {
        // A failed wait drops the sender: the receiver sees the channel close.
        if flock(&fd, libc::LOCK_EX).is_ok() {
            // Nobody left to take it: the error carries the turn, dropped (released) here.
            let _ = sender.send(Turn { _fd: fd });
        }
    })?;
    Ok(Ask::Later(receiver))
}

#[cfg(test)]
mod tests;
