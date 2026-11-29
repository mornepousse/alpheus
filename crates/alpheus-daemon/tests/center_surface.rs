//! The control center as a layer-shell box, end to end: the real `alpheus` (no terminal, so the
//! surface) on a disposable headless sway, its keys sent by wtype, its clicks by the harness's
//! virtual pointer, its pixels read back with grim.
//!
//! Nothing touches the session: a temporary run directory, a cleared environment, and a PATH made of
//! this test's fake tools alone (`crates/alpheus/tests/support/fakes.rs`, the fixtures of
//! `alpheus-common`). The box is found on the screenshot by its theme: the colours file gives it a
//! `bg` the output never has. Build the programs first, and again after every edit of them
//! (the harness refuses stale ones): `cargo build -p alpheus -p alpheus-surface && cargo test -p
//! alpheus-daemon --test center_surface -- --include-ignored`.

mod common;

#[path = "../../alpheus/tests/support/fakes.rs"]
mod fakes;

use alpheus_common::config::font::bar_font;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::frame::Frame;
use alpheus_paint::overlay::box_size;
use common::{GroupChild, OUTPUT_SIZE, Ppm, Sway, center_binary, wtype};
use std::cell::Cell;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

const DELAY: Duration = Duration::from_secs(15);
/// The bar's default row height, logical px (`surface::window::ROW_HEIGHT`).
const ROW_HEIGHT: u32 = 22;
const CELLS: (u16, u16) = (87, 26);
/// The theme's `bg`, which no pixel of an empty output has.
const BG: [u8; 3] = [0x10, 0x20, 0x30];
const COLORS: &str = "bg = \"#102030\"\nfg = \"#e0e0e0\"\naccent = \"#ffaa00\"\nmuted = \"#808080\"\nsurface = \"#203040\"\nerror = \"#ff5555\"\nok = \"#55ff55\"\n";

/// The `fake-term` of the hand-over tests, on the private PATH: it records its argv, then its pid (so
/// the test ends it by that pid and no other), then becomes `sleep 600`, a terminal that stays open.
fn fake_terminal(bin: &Path) {
    let sleep = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join("sleep"))
        .find(|p| p.is_file())
        .expect("sleep on the test's PATH");
    let dir = bin.display();
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{dir}/fake-term.argv'\necho $$ > '{dir}/fake-term.pid'\nexec {} 600\n",
        sleep.display()
    );
    let path = bin.join("fake-term");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The pid the fake terminal wrote, once it ran.
fn fake_terminal_pid(sway: &Sway) -> u32 {
    let file = sway.runtime.join("bin/fake-term.pid");
    let t = Instant::now();
    while t.elapsed() < DELAY {
        if let Some(pid) = fs::read_to_string(&file).ok().and_then(|s| s.trim().parse().ok()) {
            return pid;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("the fake terminal never ran");
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// The fake terminal's pid, ended when this drops (a test that panics before its own end leaves no
/// `sleep 600` behind). Only a live `sleep` of that pid is signalled, by the pid alone.
struct Terminal(u32);

impl Drop for Terminal {
    fn drop(&mut self) {
        let comm = fs::read_to_string(format!("/proc/{}/comm", self.0)).unwrap_or_default();
        if comm.trim() == "sleep" {
            // SAFETY: kill(2) on the pid the fake terminal wrote itself, still a `sleep` of ours.
            unsafe { libc::kill(self.0 as i32, libc::SIGTERM) };
        }
    }
}

/// Ends the fake terminal by the pid it wrote (a process this test started, through the box), and
/// waits for it to be gone.
fn end_fake_terminal(pid: u32) {
    // SAFETY: kill(2) on the pid the fake terminal wrote itself, started by this test's program.
    unsafe { libc::kill(pid as i32, libc::SIGTERM) };
    let t = Instant::now();
    while alive(pid) && t.elapsed() < DELAY {
        thread::sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "the fake terminal ended");
}

/// Ctrl+P, "mixer", Enter: the palette's way to the per-app mixer, whatever the tab.
fn open_mixer(sway: &Sway) {
    keys_then_hold(sway, &["-M", "ctrl", "-k", "p", "-m", "ctrl", "-s", "300", "mixer", "-k", "Return"]);
}

/// The control center in its own process group, on `sway`; killed with the group on drop.
struct Center {
    child: GroupChild,
}

impl Center {
    fn start(sway: &Sway) -> Center {
        Center { child: GroupChild::spawn(&mut Center::command(sway)) }
    }

    /// Another start, with `args`: a second start sends its request to the first and exits.
    fn start_with(sway: &Sway, args: &[&str]) -> Center {
        Center { child: GroupChild::spawn(Center::command(sway).args(args)) }
    }

    /// The command, its environment cleared and made of this test's own directories.
    fn command(sway: &Sway) -> Command {
        Center::command_with(sway, Some(COLORS))
    }

    /// As `command`, with `colors` as the theme's colours file; None leaves the default theme.
    fn command_with(sway: &Sway, colors: Option<&str>) -> Command {
        let home = &sway.runtime;
        let config = home.join("config/alpheus");
        fs::create_dir_all(&config).unwrap();
        if let Some(colors) = colors {
            fs::write(config.join("colors.toml"), colors).unwrap();
        }
        let bin = home.join("bin");
        fakes::fake_tools(&bin);
        fake_terminal(&bin);
        fs::write(
            config.join("launcher.toml"),
            "terminal = [\"fake-term\", \"-e\"]\nterminal_hold = [\"fake-term\", \"--hold\", \"-e\"]\n",
        )
        .unwrap();
        let no_bus = format!("unix:path={}", home.join("no-bus").display());
        let mut command = Command::new(center_binary());
        command
            .env_clear()
            .env("PATH", &bin)
            .env("HOME", home)
            .env("XDG_RUNTIME_DIR", home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("WAYLAND_DISPLAY", &sway.wayland)
            .env("DBUS_SESSION_BUS_ADDRESS", &no_bus)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &no_bus)
            .env("ALPHEUS_POLICES", env::var_os("ALPHEUS_POLICES").unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        command
    }

    /// Waits for the process to end, 15 s at most; None if it is still there.
    fn exit(&mut self) -> Option<ExitStatus> {
        let t = Instant::now();
        while t.elapsed() < DELAY {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// Ends a test whose box is still open: the group is killed, and nothing of it may be left.
    fn end(self) {
        let pgid = self.child.id().to_string();
        drop(self.child);
        let left = Command::new("pgrep").args(["-g", &pgid]).stdout(Stdio::null()).status().unwrap().success();
        assert!(!left, "nothing of the control center's group is left");
    }

    /// Whether anything of this test's process group is left: `pgrep -g` on the group the child leads.
    fn group_is_empty(&self) -> bool {
        let pgid = self.child.id().to_string();
        !Command::new("pgrep").args(["-g", &pgid]).stdout(Stdio::null()).status().unwrap().success()
    }
}

/// What the box must be on a 1280 × 720 output at scale 1, from the same font the program loads.
struct Expected {
    size: (u32, u32),
    frame: Frame,
    advance: f32,
}

fn expected() -> Expected {
    let (mut fonts, _) = Fonts::load(&bar_font(Path::new("/nonexistent")).0, ROW_HEIGHT).expect("a monospace font");
    let frame = fonts.frame(1);
    let advance = fonts.advance(1);
    let size = box_size(CELLS.0, CELLS.1, advance, ROW_HEIGHT, 1, &frame);
    assert!(size.0 <= OUTPUT_SIZE.0 && size.1 <= OUTPUT_SIZE.1, "the output has room for the box: {size:?}");
    Expected { size, frame, advance }
}

/// The rectangle of the pixels that are not the empty output's black: (left, top, width, height).
fn bounds(s: &Ppm) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..s.height {
        for x in 0..s.width {
            if s.at(x, y) != Some([0, 0, 0]) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x0 != u32::MAX).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// Waits for the box, and returns its place.
fn wait_for_box(sway: &Sway, e: &Expected) -> (u32, u32) {
    let found = Cell::new(None);
    let shown = sway.wait_for_screen("HEADLESS-1", |s| {
        found.set(bounds(s).filter(|b| (b.2, b.3) == e.size));
        found.get().is_some()
    });
    assert!(shown, "the box never showed at {:?}", e.size);
    let (x, y, ..) = found.get().unwrap();
    (x, y)
}

/// The pixel at the middle of cell (`column`, `row`) of a box whose corner is at `origin`.
fn cell_xy(e: &Expected, origin: (u32, u32), column: u16, row: u16) -> (u32, u32) {
    let frame = e.frame.fitted(CELLS, e.advance, ROW_HEIGHT, e.size);
    let x = origin.0 + frame.side + (f32::from(column) * e.advance + e.advance / 2.0) as u32;
    let y = origin.1 + frame.top + u32::from(row) * ROW_HEIGHT + ROW_HEIGHT / 2;
    (x, y)
}

/// The rail's cell of the tab at `index` (one blank cell after its name, before its number).
fn rail_cell(index: u16) -> (u16, u16) {
    (12, 5 + 2 * index)
}

fn colour_at(sway: &Sway, at: (u32, u32)) -> [u8; 3] {
    sway.screenshot("HEADLESS-1").and_then(|s| s.at(at.0, at.1)).expect("a screenshot")
}

/// Sends `keys` to the box: the virtual keyboard exists only while wtype runs, and the box binds its own
/// as the capability appears, so the key waits a moment.
fn keys(sway: &Sway, args: &[&str]) {
    let mut all = vec!["-s", "400"];
    all.extend_from_slice(args);
    assert!(wtype(sway, &all).success(), "wtype");
}

/// `keys`, with wtype staying a while after the last key: its virtual keyboard, the box's only one,
/// is still there when the box closes, as it is when a person's keyboard is.
fn keys_then_hold(sway: &Sway, args: &[&str]) {
    let mut all = args.to_vec();
    all.extend(["-s", "2000"]);
    keys(sway, &all);
}

/// The Home tab is the active one at first: its rail entry has the `accent_container` fill, the
/// Network one has not; on `s` the two have swapped when Network is.
fn tabs_swapped(s: &Ppm, e: &Expected, origin: (u32, u32), before: ([u8; 3], [u8; 3])) -> bool {
    let home = cell_xy(e, origin, rail_cell(0).0, rail_cell(0).1);
    let network = cell_xy(e, origin, rail_cell(2).0, rail_cell(2).1);
    s.at(home.0, home.1) == Some(before.1) && s.at(network.0, network.1) == Some(before.0)
}

/// The Home and Network rail cells' colours as they are on the first screen.
fn rail_colours(sway: &Sway, e: &Expected, origin: (u32, u32)) -> ([u8; 3], [u8; 3]) {
    let home = cell_xy(e, origin, rail_cell(0).0, rail_cell(0).1);
    let network = cell_xy(e, origin, rail_cell(2).0, rail_cell(2).1);
    let colours = (colour_at(sway, home), colour_at(sway, network));
    assert_ne!(colours.0, colours.1, "the active tab is told from the others by its fill");
    colours
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_opens_centred_at_87_by_26_cells() {
    let sway = Sway::start("center-open", 1);
    let center = Center::start(&sway);
    let e = expected();
    let (x, y) = wait_for_box(&sway, &e);
    // The theme's bg is what the box is made of.
    let s = sway.screenshot("HEADLESS-1").unwrap();
    let inside = (x + e.size.0 / 2, y + e.size.1 - 3);
    assert!((0..e.size.0).any(|dx| s.at(x + dx, inside.1) == Some(BG)), "the box is painted in the theme's bg");
    let centre = (i64::from(x) * 2 + i64::from(e.size.0), i64::from(y) * 2 + i64::from(e.size.1));
    let output = (i64::from(OUTPUT_SIZE.0), i64::from(OUTPUT_SIZE.1));
    assert!((centre.0 - output.0).abs() <= 2 && (centre.1 - output.1).abs() <= 2, "centred: box at {x},{y} of {:?}", e.size);
    center.end();
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_key_switches_tab() {
    let sway = Sway::start("center-key", 1);
    let center = Center::start(&sway);
    let e = expected();
    let origin = wait_for_box(&sway, &e);
    let before = rail_colours(&sway, &e, origin);
    // "3" is the Network tab's own key.
    keys(&sway, &["3"]);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| tabs_swapped(s, &e, origin, before)), "the rail's fill never moved to Network");
    center.end();
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_click_on_the_rail_switches_tab() {
    let sway = Sway::start("center-click-rail", 1);
    let center = Center::start(&sway);
    let e = expected();
    let origin = wait_for_box(&sway, &e);
    let before = rail_colours(&sway, &e, origin);
    let (x, y) = cell_xy(&e, origin, 4, rail_cell(2).1);
    sway.click(x, y, "button1");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| tabs_swapped(s, &e, origin, before)), "the click on Network did nothing");
    center.end();
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_click_outside_closes() {
    let sway = Sway::start("center-click-outside", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    sway.click(5, 5, "button1");
    assert_eq!(center.exit().and_then(|s| s.code()), Some(0), "a click outside ends the process, successfully");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "nothing of the box is left on the screen");
    assert!(center.group_is_empty());
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_escape_closes() {
    let sway = Sway::start("center-escape", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    keys_then_hold(&sway, &["-k", "Escape"]);
    assert_eq!(center.exit().and_then(|s| s.code()), Some(0), "Esc on the root ends the process, successfully");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "nothing of the box is left on the screen");
    assert!(center.group_is_empty(), "nothing of the control center's group is left");
}

#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_no_process_remains() {
    let sway = Sway::start("center-no-process", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    assert!(!center.group_is_empty(), "the check sees the running process");
    keys_then_hold(&sway, &["q"]);
    assert_eq!(center.exit().and_then(|s| s.code()), Some(0));
    assert!(center.group_is_empty(), "nothing of the control center's group is left");
    // The harness's own file is gone with it: no socket left in the runtime directory.
    let socket = sway.runtime.join("alpheus/control-center.sock");
    assert!(!socket.exists(), "the socket is removed on close");
    assert!(fs::metadata(sway.runtime.join("alpheus")).is_ok_and(|m| m.permissions().mode() & 0o777 == 0o700));
}

/// A keyboard that goes (wtype's virtual one ends with each call) and comes back is bound again,
/// and the box still closes cleanly with the last one in place.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_keyboard_that_comes_back_still_types() {
    let sway = Sway::start("center-keyboard-back", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    let origin = wait_for_box(&sway, &e);
    let first = rail_colours(&sway, &e, origin);
    // Held past the key repeat's delay, so the keyboard goes with its repeat timer long gone: the
    // compositor's `delete_id` then reads the last reference inside the loop's dispatch (`Window::retire`).
    keys_then_hold(&sway, &["3"]);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| tabs_swapped(s, &e, origin, first)), "the first keyboard's key did nothing");
    keys_then_hold(&sway, &["1"]);
    let home = cell_xy(&e, origin, rail_cell(0).0, rail_cell(0).1);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(home.0, home.1) == Some(first.0)), "the second keyboard's key did nothing");
    keys_then_hold(&sway, &["q"]);
    assert_eq!(center.exit().and_then(|s| s.code()), Some(0), "closed with the third keyboard still there");
    assert!(center.group_is_empty(), "nothing of the control center's group is left");
}

/// A second start closes the box it finds, and exits successfully as well.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_second_start_closes_the_first() {
    let sway = Sway::start("center-second-closes", 1);
    let mut first = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    let mut second = Center::start_with(&sway, &[]);
    assert_eq!(second.exit().and_then(|s| s.code()), Some(0), "the second start exits successfully");
    assert_eq!(first.exit().and_then(|s| s.code()), Some(0), "the first closes, successfully");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "nothing of the box is left on the screen");
    assert!(first.group_is_empty() && second.group_is_empty());
}

/// `alpheus --tab sound` while the box is open on Home: still open, on Sound.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_second_start_with_a_tab_switches_it() {
    let sway = Sway::start("center-second-tab", 1);
    let mut first = Center::start(&sway);
    let e = expected();
    let origin = wait_for_box(&sway, &e);
    let before = rail_colours(&sway, &e, origin);
    let mut second = Center::start_with(&sway, &["--tab", "sound"]);
    assert_eq!(second.exit().and_then(|s| s.code()), Some(0), "the second start exits successfully");
    let home = cell_xy(&e, origin, rail_cell(0).0, rail_cell(0).1);
    let sound = cell_xy(&e, origin, rail_cell(1).0, rail_cell(1).1);
    let switched = |s: &Ppm| s.at(home.0, home.1) == Some(before.1) && s.at(sound.0, sound.1) == Some(before.0);
    assert!(sway.wait_for_screen("HEADLESS-1", switched), "the rail's fill never moved to Sound");
    assert!(first.child.try_wait().unwrap().is_none(), "the box is still open");
    assert!(second.group_is_empty());
    first.end();
}

/// A crashed instance leaves its socket and its lock file; the next start opens a box.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_crashed_instance_does_not_block_the_next() {
    let sway = Sway::start("center-crashed", 1);
    let mut first = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    // The process this test started, by its own handle.
    first.child.kill().unwrap();
    first.child.wait().unwrap();
    assert!(sway.runtime.join("alpheus/control-center.sock").exists(), "the crash left its socket");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "the dead box is gone");
    let again = Center::start(&sway);
    wait_for_box(&sway, &e);
    again.end();
}

/// Esc held on a sub-tab goes back to Home; the repeats that follow leave the box open, as the
/// terminal keeps Home open for the same hold (only a fresh press on Home closes).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_held_escape_goes_home_and_does_not_close() {
    let sway = Sway::start("center-held-escape", 1);
    let mut center = Center::start_with(&sway, &["--tab", "sound"]);
    let e = expected();
    let origin = wait_for_box(&sway, &e);
    let home = cell_xy(&e, origin, rail_cell(0).0, rail_cell(0).1);
    let sound = cell_xy(&e, origin, rail_cell(1).0, rail_cell(1).1);
    let (sound_fill, home_idle) = (colour_at(&sway, sound), colour_at(&sway, home));
    assert_ne!(sound_fill, home_idle, "Sound is the active tab at first");
    // Held 1.5 s: far past the repeat delay, so repeats arrive on Home.
    assert!(wtype(&sway, &["-s", "400", "-P", "Escape", "-s", "1500", "-p", "Escape", "-s", "1000"]).success(), "wtype");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(home.0, home.1) == Some(sound_fill)), "Esc went back to Home");
    assert!(center.child.try_wait().unwrap().is_none(), "the repeats did not close the box");
    center.end();
}

/// A tool that needs a terminal opens in the configured one and the box goes while it runs; when the
/// terminal ends the box comes back.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_tool_hides_the_box_and_its_exit_brings_it_back() {
    let sway = Sway::start("center-tool", 1);
    let center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    open_mixer(&sway);
    let pid = fake_terminal_pid(&sway);
    let _terminal = Terminal(pid);
    let argv = fs::read_to_string(sway.runtime.join("bin/fake-term.argv")).unwrap();
    assert_eq!(argv, "-e\nwiremix\n", "the configured terminal, then the tool");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "the box is hidden while the tool runs");
    assert!(alive(pid), "and the tool runs");
    end_fake_terminal(pid);
    wait_for_box(&sway, &e);
    center.end();
}

/// Super+A while the box is hidden: the box shows again and the tool is left running.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_super_a_while_hidden_shows_the_box_and_leaves_the_tool() {
    let sway = Sway::start("center-tool-back", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    open_mixer(&sway);
    let pid = fake_terminal_pid(&sway);
    let _terminal = Terminal(pid);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "the box is hidden while the tool runs");
    let mut second = Center::start_with(&sway, &[]);
    assert_eq!(second.exit().and_then(|s| s.code()), Some(0), "the second start exits successfully");
    wait_for_box(&sway, &e);
    assert!(alive(pid), "the tool still runs");
    assert!(center.child.try_wait().unwrap().is_none(), "the surface is still there");
    end_fake_terminal(pid);
    // The tool's end with the box shown changes nothing on screen: still one box.
    wait_for_box(&sway, &e);
    assert!(center.child.try_wait().unwrap().is_none());
    center.end();
}

/// Hidden, the loop sleeps without a timer: a stop signal must still end it (the signal interrupts
/// the wait) with the same close, the tool's terminal left as it is.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_stop_while_hidden_ends_the_surface() {
    let sway = Sway::start("center-stop-hidden", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    open_mixer(&sway);
    let pid = fake_terminal_pid(&sway);
    let _terminal = Terminal(pid);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "the box is hidden while the tool runs");
    // SAFETY: SIGTERM to the pid of the program this test started (`Child::id`), not yet reaped.
    unsafe { libc::kill(center.child.id() as i32, libc::SIGTERM) };
    // A handled stop is a clean close: exit 0 (a stop guard dropped early would die by the signal).
    assert_eq!(center.exit().and_then(|s| s.code()), Some(0), "the hidden surface ends on a stop, successfully");
    assert!(alive(pid), "and the tool's terminal stays open");
    end_fake_terminal(pid);
}

/// The owner's decision: the tool survives the box. Closing the box while the terminal runs leaves
/// the terminal running, as one opened by hand; the test ends it by the pid it wrote.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_closing_the_box_leaves_the_tool_running() {
    let sway = Sway::start("center-tool-survives", 1);
    let mut center = Center::start(&sway);
    let e = expected();
    wait_for_box(&sway, &e);
    open_mixer(&sway);
    let pid = fake_terminal_pid(&sway);
    let _terminal = Terminal(pid);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "the box is hidden while the tool runs");
    // Super+A brings the box back over the tool, then `q` closes it.
    let mut second = Center::start_with(&sway, &[]);
    assert_eq!(second.exit().and_then(|s| s.code()), Some(0));
    wait_for_box(&sway, &e);
    keys_then_hold(&sway, &["q"]);
    assert_eq!(center.exit().and_then(|s| s.code()), Some(0), "the box closes");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| bounds(s).is_none()), "nothing of the box is left");
    assert!(alive(pid), "the tool's terminal is still open");
    end_fake_terminal(pid);
}

/// A pointer drag on a slider, end to end: the press sets the volume where it lands, the motion with
/// the button down follows the pointer (`Pointer::Motion` becomes `Drag(Left)`), the release lets go.
/// The Home tab's first row is the volume slider (columns 20 to 36 of row 13 at 87 by 26 cells); the
/// fake `wpctl` refuses every write and records it, so each volume the box asks for is a line of
/// `bin/unexpected`.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_pointer_drag_follows_the_slider() {
    let sway = Sway::start("center-drag", 1);
    let center = Center::start(&sway);
    let e = expected();
    let origin = wait_for_box(&sway, &e);
    thread::sleep(Duration::from_millis(1500)); // the first refresh answered: the slider is there
    let (from, to) = (cell_xy(&e, origin, 22, 13), cell_xy(&e, origin, 34, 13));
    sway.drag(from, to, false);
    let writes = || -> Vec<String> {
        let log = fs::read_to_string(sway.runtime.join("bin/unexpected")).unwrap_or_default();
        log.lines().filter(|l| l.starts_with("wpctl set-volume")).map(String::from).collect()
    };
    let t = Instant::now();
    while writes().len() < 3 && t.elapsed() < DELAY {
        thread::sleep(Duration::from_millis(50));
    }
    let writes = writes();
    // Down, the middle of the drag, its end: three different volumes, rising with the pointer.
    assert!(writes.len() >= 3, "the press and the drag each asked for a volume: {writes:?}");
    let volume = |l: &String| l.rsplit(' ').next().and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).expect("a volume");
    let levels: Vec<f32> = writes.iter().map(volume).collect();
    assert!(levels.windows(2).all(|w| w[0] <= w[1]) && levels[0] < levels[levels.len() - 1], "rising with the pointer: {writes:?}");
    center.end();
}

/// The picture of the box for the docs (`docs/images/control-center-surface.png`): the default
/// theme, the fake tools' anonymised data, nothing of the session. It always writes the PNG into the
/// test's own run directory and checks it; with `ALPHEUS_DOCS_IMAGE=<file>` it also copies it there.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn center_a_picture_of_the_box_for_the_docs() {
    let sway = Sway::start("center-picture", 1);
    let center = Center { child: GroupChild::spawn(&mut Center::command_with(&sway, None)) };
    let e = expected();
    let (x, y) = wait_for_box(&sway, &e);
    let picture = sway.runtime.join("center.png");
    let region = format!("{x},{y} {}x{}", e.size.0, e.size.1);
    let grim = Command::new("grim")
        .env_clear()
        .env("PATH", env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .args(["-t", "png", "-g", &region])
        .arg(&picture)
        .status()
        .unwrap();
    assert!(grim.success(), "grim wrote the picture");
    let png = fs::read(&picture).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), e.size.0, "the picture is the box's width");
    if let Some(to) = env::var_os("ALPHEUS_DOCS_IMAGE") {
        fs::copy(&picture, to).unwrap();
    }
    center.end();
}
