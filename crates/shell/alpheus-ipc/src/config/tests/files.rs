//! launcher.toml through core's bounded read.

use crate::config::terminals::launcher_terminals;
use alpheus_common::temp_path::{TempPath, mkfifo, promptly};

#[test]
fn the_terminals_of_a_fifo_launcher_toml_are_the_default() {
    let dir = TempPath::dir("terminals-fifo");
    let path = dir.join("launcher.toml");
    mkfifo(&path);
    let message = promptly(move || launcher_terminals(&path).1);
    assert_eq!(message.as_deref(), Some("launcher.toml: unreadable, defaults used"));
}
