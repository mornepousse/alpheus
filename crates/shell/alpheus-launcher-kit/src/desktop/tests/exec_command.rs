//! Tests of `exec_command`: an Exec that is no command is a bad Exec.

use crate::desktop::bad_exec::BadExec;
use crate::desktop::exec_context::{ExecContext, exec_command};
use std::path::Path;

#[test]
fn an_exec_that_is_no_command_is_refused() {
    let ctx = ExecContext { name: "Example", icon: None, path: Path::new("/apps/example.desktop") };
    assert_eq!(exec_command("example-app --x", &ctx).map(|a| a.as_slice().join("|")), Ok("example-app|--x".into()));
    let refused = |exec| exec_command(exec, &ctx).map_err(|BadExec(m)| m).err();
    assert_eq!(refused("\"  \""), Some("a command's program is blank".into()));
    assert_eq!(refused("example-app a\0b"), Some("an argument of a command holds a NUL".into()));
}
