//! How a `Launcher` is opened: one constructor per kind of box.

use crate::state::launcher::*;

/// Bytes reserved for a password's query at open (`for_dmenu`).
const PASSWORD_ROOM: usize = 256;

impl Launcher {
    /// The app launcher: windows at once, apps and commands once the scan
    /// delivers its catalog (`set_catalog`).
    pub fn for_apps(config: LauncherConfig, windows: Vec<Toplevel>, history: History, now: u64) -> Launcher {
        let mut l = Launcher::new(config, Mode::All);
        l.origin = Origin::Apps;
        l.windows = windows;
        l.history = history;
        l.now = now;
        l.refilter();
        l
    }

    /// The window switcher: windows only, in the backends' order, no history and no catalog; the
    /// selection starts on the previous window (the first one).
    pub fn for_windows(config: LauncherConfig, windows: Vec<Toplevel>) -> Launcher {
        let mut l = Launcher::new(config, Mode::Windows);
        l.switcher = true;
        l.windows = windows;
        l.refilter();
        l
    }

    /// The dmenu menu: the client's lines, its prompt, no modes, no history.
    pub fn for_script(config: LauncherConfig, prompt: Option<String>, lines: Vec<String>) -> Launcher {
        Launcher::for_dmenu(config, prompt, lines, DmenuFlags::default())
    }

    /// `for_script` with the client's flags. `password`: the lines are dropped (no list), and
    /// the query gets room up front, so typing a usual password never reallocates (each
    /// reallocation would leave a copy behind in freed memory that the drop cannot wipe).
    pub fn for_dmenu(config: LauncherConfig, prompt: Option<String>, lines: Vec<String>, flags: DmenuFlags) -> Launcher {
        let mut l = Launcher::new(config, Mode::Script);
        l.prompt = prompt;
        l.index = flags.index;
        l.password = flags.password;
        if flags.password {
            l.query = String::with_capacity(PASSWORD_ROOM);
        } else {
            l.lines = lines;
        }
        l.visible = if flags.password { None } else { flags.visible };
        l.columns = flags.columns;
        l.refilter();
        l
    }

    /// A script's line `i` as drawn: its title, and with `--columns` its second field (the
    /// description; any further field is only answered back with the line).
    pub(crate) fn line_columns(&self, i: usize) -> (&str, &str) {
        let line = self.lines.get(i).map_or("", String::as_str);
        if !self.columns {
            return (line, "");
        }
        let mut fields = line.split('\t');
        (fields.next().unwrap_or_default(), fields.next().unwrap_or_default())
    }

    /// The calculator alone (`--calc`): no windows, no history, no catalog, no modes.
    pub fn for_calc(config: LauncherConfig) -> Launcher {
        let mut l = Launcher::new(config, Mode::Calc);
        l.refilter();
        l
    }

    /// The history alone (`alpheus-launch --clipboard`): its rows, no modes row, no catalog.
    pub fn for_clipboard(config: LauncherConfig, rows: Vec<ClipRow>) -> Launcher {
        let mut l = Launcher::new(config, Mode::Clipboard);
        l.clips = rows;
        l.refilter();
        l
    }

    /// The kill list (`alpheus-launch --kill`): `rows` in their order, no modes row, no catalog.
    pub fn for_processes(config: LauncherConfig, rows: Vec<ProcRow>) -> Launcher {
        let mut l = Launcher::new(config, Mode::Processes);
        l.procs = rows;
        l.refilter();
        l
    }
}
