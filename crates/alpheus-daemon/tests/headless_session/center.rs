//! The managed control-center window: the daemon starts, focuses, closes and forgets one terminal
//! on a real headless sway (`alpheus-launch --center`, here the same request on the socket).
//!
//! The terminal is a real `foot` (the dev shell has it) running a stub `alpheus` that only sleeps;
//! the focus command is a stub that reaches THIS sway's own socket. Nothing here touches the
//! user's session: the environment is the harness's, the kill list's `proc_dir` is the test's own.

use super::*;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;

/// The first program called `name` on the test's own PATH (the dev shell's), as an absolute path.
fn on_path(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} not found: run these tests inside `nix develop`"))
}

/// The `app_id`s of the tree's windows, and the focused one's.
fn windows(sway: &Sway) -> (Vec<String>, Option<String>) {
    fn walk(v: &serde_json::Value, all: &mut Vec<String>, focused: &mut Option<String>) {
        if let Some(app) = v.get("app_id").and_then(|a| a.as_str()) {
            all.push(app.to_string());
            if v.get("focused").and_then(|f| f.as_bool()) == Some(true) {
                *focused = Some(app.to_string());
            }
        }
        for k in ["nodes", "floating_nodes"] {
            for c in v.get(k).and_then(|n| n.as_array()).into_iter().flatten() {
                walk(c, all, focused);
            }
        }
    }
    let tree: serde_json::Value = serde_json::from_slice(&sway.ipc_raw(4, b"")).unwrap();
    let (mut all, mut focused) = (Vec::new(), None);
    walk(&tree, &mut all, &mut focused);
    (all, focused)
}

fn ours(sway: &Sway) -> usize {
    windows(sway).0.iter().filter(|a| *a == "alpheus").count()
}

fn press(sway: &Sway) {
    assert_eq!(launcher(sway, &Request::Center(CenterAsk::default())), Reply::Done);
}

/// Sets `terminal` in launcher.toml: read again at each press, with the focus stub and a `proc_dir`
/// of the test's own (the kill list is never the machine's `/proc`).
fn configure(sway: &Sway, terminal: &Path, focus: &Path) {
    let proc_dir = sway.runtime.join("proc");
    std::fs::create_dir_all(&proc_dir).unwrap();
    let toml = format!(
        "terminal = [{:?}, \"-e\"]\nfocus = [{:?}, \"{{window}}\"]\nproc_dir = {:?}\n",
        terminal.display().to_string(),
        focus.display().to_string(),
        proc_dir.display().to_string()
    );
    std::fs::write(sway.runtime.join("config/alpheus/launcher.toml"), toml).unwrap();
}

/// The PIDs the stub `alpheus` recorded (its own and its parent's, the foot that runs it): the only
/// processes this test started that outlive the daemon's bookkeeping. On drop, even while a failed
/// assert unwinds, those still alive are killed by PID (never by a pattern).
struct Started(PathBuf);

impl Started {
    fn pids(&self) -> Vec<i32> {
        std::fs::read_to_string(&self.0).unwrap_or_default().split_whitespace().filter_map(|p| p.parse().ok()).collect()
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        for pid in self.pids().into_iter().filter(|p| *p > 1 && process_alive(*p)) {
            // SAFETY: kill(2) of a PID this test's own stub recorded a moment ago.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
}

/// One press opens a window of app id `alpheus`; a press with it unfocused brings it to the front
/// (it is not closed); a press with it focused closes it; the next opens a new one. A terminal that
/// exits at once (as `footclient` does) is forgotten: two presses, no error, no window kept, and the
/// daemon still answers.
#[test]
#[ignore = "headless sway and foot (nix develop)"]
fn center_opens_focuses_and_closes_one_window() {
    let sway = Sway::start("center-window", 1);
    let swaymsg = on_path("swaymsg");
    // The stub `alpheus` the terminal runs: it only waits, as the control center would.
    let started = Started(sway.runtime.join("center-pids"));
    tools_script(&sway, "alpheus", &format!("echo \"$$ $PPID\" >> '{}'\nexec sleep 300", started.0.display()));
    let focus = tools_script(
        &sway,
        "center-focus",
        &format!("exec '{}' -s '{}' \"[con_id=${{1#id:}}] focus\"", swaymsg.display(), sway.ipc_path().display()),
    );
    let foot = on_path("foot");
    std::fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
    configure(&sway, &foot, &focus);
    let mut d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);

    press(&sway);
    assert!(wait_until(|| ours(&sway) == 1), "one window of app id alpheus: {:?} {:?}", windows(&sway), d.log());
    assert!(d.wait_for("center: opened", DELAY), "{:?}", d.log());
    // Another window takes the focus: the press brings ours back instead of closing it.
    let _other = TestWindow::open(&sway, "alpheus-other", "Other");
    assert!(wait_until(|| windows(&sway).1.as_deref() == Some("alpheus-other")), "{:?}", windows(&sway));
    // The daemon reads the focus change from sway's window event: give it its moment, as a person's press would.
    thread::sleep(Duration::from_millis(500));
    press(&sway);
    assert!(wait_until(|| windows(&sway).1.as_deref() == Some("alpheus")), "focused again: {:?} {:?}", windows(&sway), d.log());
    assert_eq!(ours(&sway), 1, "focusing never closes");
    // Focused now: the next press closes it, the one after opens a new one.
    press(&sway);
    assert!(wait_until(|| ours(&sway) == 0), "closed: {:?} {:?}", windows(&sway), d.log());
    assert!(d.wait_for("center: ended", DELAY), "{:?}", d.log());
    press(&sway);
    assert!(wait_until(|| ours(&sway) == 1), "a new window: {:?} {:?}", windows(&sway), d.log());
    press(&sway);
    assert!(wait_until(|| ours(&sway) == 0), "{:?}", windows(&sway));

    // A terminal that exits at once: no window, no error, the daemon answers.
    let quick = tools_script(&sway, "quick-term", "exit 0");
    configure(&sway, &quick, &focus);
    for _ in 0..2 {
        press(&sway);
        thread::sleep(Duration::from_millis(300));
    }
    assert_eq!(ours(&sway), 0);
    assert_eq!(d.count("center: terminal not started"), 0, "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
    assert_eq!(launcher(&sway, &Request::Center(CenterAsk::default())), Reply::Done);
    // Nothing of the test remains: every stub and foot it started is gone (the windows were closed).
    let pids = started.pids();
    assert!(pids.len() >= 4, "two windows, each a stub and its foot: {pids:?}");
    assert!(
        wait_until(|| pids.iter().all(|p| !process_alive(*p))),
        "still alive: {:?}",
        pids.iter().filter(|p| process_alive(**p)).collect::<Vec<_>>()
    );
}
