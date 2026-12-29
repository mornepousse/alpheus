//! Whose program listens on the compositor's socket, as the kernel reports it.
//!
//! It is the pid of the peer of a connection made and dropped at once.
//!
//! The kill list uses it to know the compositor's pid (a name is not enough: a Nix-wrapped
//! compositor runs under another name). It lives here, with the compositor's other sockets, because
//! `compositor_sockets_opened_only_in_sources` allows a connection nowhere else.
//!
//! Never:
//! - write a byte to the socket, or read from it: only the kernel's peer credentials are asked
//!   (`SO_PEERCRED`), then the connection is dropped;
//! - wait: the connection is non-blocking, and a socket that takes no connection at once gives None;
//! - keep the connection: it lives inside one call;
//! - log the pid or the path: nothing here logs.
//!
//! See: docs/features/tools-menu.md ("Kill a process"), docs/decisions.md ("Only the user's own
//! processes are offered, and a reused pid is never signalled").

use alpheus_common::center_control::send::connect_now;
use alpheus_common::center_control::server::peer_cred;
use std::path::Path;

/// The pid of the program listening on `socket`; None when nothing answers at once or the kernel
/// gives no usable pid (0, or 1 which would be init).
pub fn peer_pid(socket: &Path) -> Option<i32> {
    let cred = peer_cred(&connect_now(socket)?).ok()?;
    usable_pid(cred.pid)
}

/// `pid` when it names a program of its own: above 1.
fn usable_pid(pid: i32) -> Option<i32> {
    (pid > 1).then_some(pid)
}

#[cfg(test)]
mod tests {
    use super::usable_pid;

    #[test]
    fn neither_no_pid_nor_init_is_usable() {
        assert_eq!(usable_pid(0), None);
        assert_eq!(usable_pid(1), None);
        assert_eq!(usable_pid(2), Some(2));
    }
}
