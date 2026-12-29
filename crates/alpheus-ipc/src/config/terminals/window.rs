//! The managed window's command line: the terminal given an app id and, where it takes them, the theme's colours.

use alpheus_common::exec::argv::Argv;
use alpheus_common::theme::rgb::Rgb;
use std::path::Path;

/// The app id of the managed control-center window: a fixed word (`docs/decisions.md`).
pub const APP_ID: &str = "alpheus";

/// The colours a terminal that takes them is started with, so the window wears the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermColors {
    pub background: Rgb,
    pub foreground: Rgb,
    pub selection: Rgb,
}

/// A known emulator: its program's file name, how it is given an app id, whether it takes colours.
struct Emulator {
    name: &'static str,
    app_id: &'static [&'static str],
    colors: bool,
}

/// `footclient` is not here on purpose: it shares one server process, so a window of its own
/// would not carry the id (the docs ask for `foot`).
const EMULATORS: [Emulator; 3] = [
    Emulator { name: "foot", app_id: &["--app-id=alpheus"], colors: true },
    Emulator { name: "kitty", app_id: &["--class", "alpheus"], colors: false },
    Emulator { name: "alacritty", app_id: &["--class", "alpheus"], colors: false },
];

/// The argv that opens the managed window: `terminal[0]`, then the known emulator's app-id and
/// colour options, then `terminal[1..]` (the user's own flags and the run-this flag), then
/// `command`. An unknown terminal is left as is: it may lose the app id or the theme, never the
/// function. foot gets `colors-dark.*`: its `[colors]` section is deprecated (a warning line at
/// the top of each window) and later removed, so a foot older than `[colors-dark]` is not served.
pub fn window_argv(terminal: &Argv, colors: Option<&TermColors>, command: &Argv) -> Argv {
    let program = terminal.program();
    let file = Path::new(program).file_name().and_then(|f| f.to_str()).unwrap_or(program);
    let mut options: Vec<String> = Vec::new();
    if let Some(known) = EMULATORS.iter().find(|e| e.name == file) {
        options.extend(known.app_id.iter().map(|a| a.to_string()));
        if let (true, Some(c)) = (known.colors, colors) {
            let hex = |Rgb(r, g, b): Rgb| format!("{r:02x}{g:02x}{b:02x}");
            for (key, v) in [("background", c.background), ("foreground", c.foreground), ("selection-background", c.selection)] {
                options.push("-o".into());
                options.push(format!("colors-dark.{key}={}", hex(v)));
            }
        }
    }
    command.after(&terminal.with_options(options))
}
