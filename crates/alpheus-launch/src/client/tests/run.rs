//! The program against no daemon.

use super::support::args;
use crate::EXIT_UNREACHABLE;
use crate::client::run::run;

/// The daemon unreachable is exit 3 for `--osd` too (the caller's fallback is to
/// show nothing).
#[test]
fn osd_against_no_daemon_exits_3() {
    let socket = std::env::temp_dir().join(format!("alpheus-launch-{}-no-daemon.sock", std::process::id()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(&["--osd", "brightness"]), &socket, &mut std::io::empty(), &mut out, &mut err);
    assert_eq!(code, EXIT_UNREACHABLE, "{}", String::from_utf8_lossy(&err));
}
