//! The layer-surface golden (harness §3.3): the daemon's own layer-shell requests, read from
//! `WAYLAND_DEBUG=client` on its stderr (sway's `get_tree` lists no layer surface), per scenario:
//! the bar at start, the launcher, a popup, the OSD, the capture selector. Each surface is named
//! by its order of creation (`s1`, `s2`…) and each output likewise (`o1`…), so the golden keeps
//! the order of the requests (a scrim made after its box) and nothing that changes per run.
//! Compared with `crates/alpheus-daemon/tests/goldens/data/layer-requests.txt`; recorded as the socket goldens are
//! (`goldens/io.rs`). Only this binary's daemon gets `WAYLAND_DEBUG`: the log-word checks never
//! see that stderr. `cargo test -p alpheus-daemon --test layer_golden -- --ignored`.

mod common;
#[path = "goldens/io.rs"]
mod io;

use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_common::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use common::*;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(10);
/// How long a scenario's requests are gathered after its gesture.
const SETTLE: Duration = Duration::from_millis(1500);

/// The layer-shell requests this golden keeps.
const KEPT: [&str; 7] =
    ["get_layer_surface", "set_anchor", "set_exclusive_zone", "set_keyboard_interactivity", "set_size", "set_margin", "set_layer"];

/// The ids of the surfaces and outputs, by order of first appearance.
#[derive(Default)]
struct Names {
    surfaces: BTreeMap<String, usize>,
    outputs: BTreeMap<String, usize>,
}

impl Names {
    fn of(map: &mut BTreeMap<String, usize>, id: &str, prefix: &str) -> String {
        let n = map.len() + 1;
        format!("{prefix}{}", map.entry(id.to_string()).or_insert(n))
    }
}

/// One `WAYLAND_DEBUG` request line (`[time] -> iface@id.request(args)`) of a layer surface, as
/// the golden writes it; None for every other line.
fn request(line: &str, names: &mut Names) -> Option<String> {
    let sent = line.split_once(" -> ")?.1.trim();
    let (target, rest) = sent.split_once('.')?;
    let (method, args) = rest.split_once('(')?;
    let args: Vec<&str> = args.strip_suffix(')')?.split(", ").map(|a| a.trim_start_matches("new id ")).collect();
    if target.starts_with("zwlr_layer_shell_v1@") && method == "get_layer_surface" {
        let surface = Names::of(&mut names.surfaces, args.first()?, "s");
        let output = match args.get(2) {
            Some(o) if o.starts_with("wl_output@") => Names::of(&mut names.outputs, o, "o"),
            _ => "any".into(),
        };
        return Some(format!("{surface} get_layer_surface output={output} layer={} namespace={}", args.get(3)?, namespace(args.get(4)?)));
    }
    if !target.starts_with("zwlr_layer_surface_v1@") || !(KEPT.contains(&method) || method == "destroy") {
        return None;
    }
    let surface = Names::of(&mut names.surfaces, target, "s");
    Some(format!("{surface} {method}({})", args.join(", ")))
}

/// A namespace argument as the golden writes it: quoted, without the `Some(…)` of an optional string.
fn namespace(arg: &str) -> &str {
    arg.strip_prefix("Some(").and_then(|a| a.strip_suffix(')')).unwrap_or(arg)
}

/// The kept requests of `lines`, consecutive repeats folded.
fn requests(lines: &[String], names: &mut Names) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in lines.iter().filter_map(|l| request(l, names)) {
        if out.last() != Some(&r) {
            out.push(r);
        }
    }
    out
}

/// A daemon that runs the binary under test with `WAYLAND_DEBUG=client`: a wrapper put as
/// `ALPHEUS_DEMON_UNDER_TEST` (this binary has one daemon test, set before any daemon starts). The
/// wrapper never starts the daemon outside a harness runtime directory (under the temporary
/// folder, never `/run/user`), and its probe (`ALPHEUS_WRAPPER_PROBE=1`) starts nothing:
/// `wait_until_executable` would run the real daemon in this process's own environment.
fn debug_wrapper(dir: &Path) -> PathBuf {
    wrapper_of(dir, &daemon_binary())
}

/// The wrapper of `target` in `dir`.
fn wrapper_of(dir: &Path, target: &Path) -> PathBuf {
    let wrapper = dir.join("alpheus-demon-wayland-debug");
    let script = format!(
        "#!/bin/sh\n[ \"$ALPHEUS_WRAPPER_PROBE\" = 1 ] && exit 0\n\
         case \"$XDG_RUNTIME_DIR\" in '{}'/*) ;; *) exit 97 ;; esac\n\
         WAYLAND_DEBUG=client exec '{}' \"$@\"\n",
        std::env::temp_dir().display(),
        target.display()
    );
    std::fs::write(&wrapper, script).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    probe(&wrapper);
    wrapper
}

/// Runs the wrapper's probe until it is no longer busy (a fork elsewhere may still hold its write
/// descriptor: `wait_until_executable` says why), in a cleared environment.
fn probe(wrapper: &Path) {
    let t = std::time::Instant::now();
    loop {
        let status = std::process::Command::new(wrapper).env_clear().env("ALPHEUS_WRAPPER_PROBE", "1").status();
        match status {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) && t.elapsed() < DELAY => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => panic!("the wrapper cannot run: {e}"),
            Ok(s) => return assert!(s.success(), "the wrapper's probe: {s}"),
        }
    }
}

fn bar(backlight: &Path) -> String {
    format!(
        "modules = [\"launcher\", \"workspaces\", \"window\", \"osd\", \"clock\"]\n[osd]\ntimeout_ms = 5000\nbacklight_dir = {:?}\n",
        backlight.display().to_string()
    )
}

/// The gestures, each with the log line that says it is done.
fn gestures() -> Vec<(&'static str, Request)> {
    vec![
        ("launcher", Request::Toggle),
        ("launcher closed", Request::Close),
        ("popup", Request::Popup(PopupVerb::Clock)),
        ("popup closed", Request::Popup(PopupVerb::Clock)),
        ("osd", Request::Osd(OsdVerb::Brightness)),
        ("capture selector", Request::Capture(CaptureVerb::Area)),
    ]
}

/// One run: the requests per scenario, under `# scenario` headers.
fn run() -> String {
    let backlight = drive::fake_backlight("layer-backlight");
    let sway = Sway::start("layer-golden", 1);
    let _hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let text = bar(&backlight.0);
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&text), ..DaemonOptions::default() });
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(SETTLE);
    let mut names = Names::default();
    let mut seen = d.log().len();
    let mut out = format!("# start\n{}\n", requests(&d.log(), &mut names).join("\n"));
    for (scenario, gesture) in gestures() {
        assert_eq!(launcher(&sway, &gesture), Reply::Done, "{scenario}");
        std::thread::sleep(SETTLE);
        let log = d.log();
        let _ = write!(out, "# {scenario}\n{}\n", requests(&log[seen..], &mut names).join("\n"));
        seen = log.len();
    }
    out
}

#[test]
#[ignore = "headless sway (nix develop); pc-simu"]
fn the_layer_requests_are_golden() {
    let scratch = TempDir::new("layer-golden-wrapper");
    // SAFETY: this binary's one daemon test sets it before any thread of its own reads the
    // environment; the other test of the binary reads none.
    unsafe { std::env::set_var("ALPHEUS_DEMON_UNDER_TEST", debug_wrapper(&scratch.0)) };
    let got = run();
    assert!(got.contains("get_layer_surface"), "WAYLAND_DEBUG gave no layer request:\n{got}");
    if io::recording() {
        let again = run();
        assert_eq!(io::diff("layer-requests", &got, &again), None, "two runs differ: nothing recorded");
    }
    let fault = io::record_or_compare("layer-requests.txt", &got);
    assert!(fault.is_none(), "{}", fault.unwrap_or_default());
}

#[test]
fn the_request_parser_names_surfaces_and_outputs_by_order() {
    let mut names = Names::default();
    let lines: Vec<String> = [
        "[ 1.000] -> wl_surface@40.commit()",
        "[ 1.001] -> zwlr_layer_shell_v1@9.get_layer_surface(zwlr_layer_surface_v1@41, wl_surface@40, wl_output@7, 2, \"alpheus-bar\")",
        "[ 1.002] -> zwlr_layer_surface_v1@41.set_anchor(13)",
        "[ 1.003] -> zwlr_layer_surface_v1@41.set_anchor(13)",
        "[ 1.004]  -> zwlr_layer_shell_v1@9.get_layer_surface(new id zwlr_layer_surface_v1@52, wl_surface@50, nil, 3, Some(\"alpheus-launcher\"))",
        "[ 1.005] -> zwlr_layer_surface_v1@52.set_keyboard_interactivity(1)",
        "[ 1.006] <- zwlr_layer_surface_v1@52.configure(1, 640, 480)",
    ]
    .map(String::from)
    .into();
    assert_eq!(
        requests(&lines, &mut names),
        [
            "s1 get_layer_surface output=o1 layer=2 namespace=\"alpheus-bar\"",
            "s1 set_anchor(13)",
            "s2 get_layer_surface output=any layer=3 namespace=\"alpheus-launcher\"",
            "s2 set_keyboard_interactivity(1)",
        ]
    );
}

#[test]
fn the_wrapper_starts_nothing_outside_a_harness_runtime() {
    let scratch = TempDir::new("layer-wrapper-guard");
    let marker = scratch.0.join("started");
    let target = scratch.0.join("target");
    std::fs::write(&target, format!("#!/bin/sh\n: > '{}'\n", marker.display())).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
    let wrapper = wrapper_of(&scratch.0, &target);
    let run = |runtime: &str| std::process::Command::new(&wrapper).env_clear().env("XDG_RUNTIME_DIR", runtime).status().unwrap();
    assert_eq!(run("/run/user/1000").code(), Some(97), "a session's runtime directory is refused");
    assert!(!marker.exists(), "nothing started for the session");
    assert!(run(&scratch.0.display().to_string()).success());
    assert!(marker.exists(), "started in a harness runtime directory");
}
