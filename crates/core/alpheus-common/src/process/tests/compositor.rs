//! Tests of the compositor's detection from the environment.

use crate::process::compositor::*;
use std::path::PathBuf;

#[test]
fn compositor_ipc_sockets() {
    let sock = |p: &str| PathBuf::from(p);
    assert_eq!(Compositor::Sway { socket: sock("/run/user/1000/sway.sock") }.ipc_socket(), sock("/run/user/1000/sway.sock"));
    assert_eq!(Compositor::Mango { socket: sock("/run/user/1000/mango-1.sock") }.ipc_socket(), sock("/run/user/1000/mango-1.sock"));
    assert_eq!(Compositor::Niri { socket: sock("/run/user/1000/niri.sock") }.ipc_socket(), sock("/run/user/1000/niri.sock"));
    assert_eq!(
        Compositor::Hyprland { directory: sock("/run/user/1000/hypr/abc") }.ipc_socket(),
        sock("/run/user/1000/hypr/abc/.socket.sock")
    );
}
