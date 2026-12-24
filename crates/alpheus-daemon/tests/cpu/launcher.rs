use super::*;
use alpheus_common::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::socket::socket_path;
use common::{GroupChild, launcher, wtype_spawn};
use std::fmt::Write as _;
use std::process::{Command, Stdio};
use std::time::Instant;

/// Total CPU of opening a 2,000-line dmenu.
const DMENU_OPEN_CPU_MAX: Duration = Duration::from_millis(24); // median 3.5 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 7.5 ms on the X230t (2026-12-03)

/// Total CPU of typing `entry-1999` into it, ten keys.
const DMENU_TYPING_CPU_MAX: Duration = Duration::from_millis(28); // median 7.2 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 23.5 ms on the X230t (2026-12-03)

/// Total CPU of the `alpheus-launch --dmenu` client, from its spawn to the open menu.
const CLIENT_CPU_MAX: Duration = Duration::from_millis(21); // median 0.8 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 2.5 ms on the X230t (2026-12-03)

/// Total CPU of typing `:smile` into the launcher.
const EMOJI_CPU_MAX: Duration = Duration::from_millis(27); // median 6.3 ms of three runs on pc-simu (2026-12-01), twice it or +20 ms: catches a doubling, not noise; 26.6 ms on the X230t (2026-12-03)

const LINES: usize = 2_000;

/// The launcher up on a one-output headless sway, nothing typed.
fn start(name: &str) -> (Sway, FakeHyprland, common::Daemon, PrivateBus) {
    let bus = PrivateBus::start(name);
    let (sway, hypr, d) = common::drive::start(name, 1, &bus, None, None, PwDump::Silent);
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_secs(2));
    (sway, hypr, d, bus)
}

/// This tree's release `alpheus-launch` (as `launch_memory.rs` builds it): cargo does not build a
/// dev-dependency's binary.
fn launch_binary() -> std::path::PathBuf {
    if let Some(path) = std::env::var_os("ALPHEUS_LAUNCH_UNDER_TEST") {
        return path.into();
    }
    let ok = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--release", "-p", "alpheus-launch", "--bin", "alpheus-launch"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo")
        .success();
    assert!(ok, "cargo build --release -p alpheus-launch failed");
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_alpheus-demon")).with_file_name("alpheus-launch")
}

/// A dmenu of 2,000 lines through the library client on a thread, opened, then `entry-1999` typed
/// (the matching entry among 2,000), then Escape. Open and typing are two gestures; the typing is
/// one `wtype` run (a second would find the keyboard unbound), its Escape coming after the window.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_dmenu_2000_lines_cpu() {
    require_release(cfg!(debug_assertions));
    let (sway, _hypr, d, _bus) = start("cpu-dmenu");
    let socket = socket_path(&sway.runtime);
    let lines: Vec<String> = (0..LINES).map(|i| format!("entry-{i}")).collect();
    let sampler = common::cpu::Sampler::start(d.pid());
    let t0 = Instant::now();
    let menu = std::thread::spawn(move || {
        alpheus_launch::client::client_error::exchange(&socket, &Request::Dmenu { prompt: None, lines, flags: DmenuFlags::default() })
    });
    let wait = d.wait_for_since("launcher shown on", t0, DELAY);
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500)); // ranked and drawn
    let g = sampler.stop();
    report("launcher dmenu open, 2000 lines", &g, wait);
    check("launcher dmenu open, 2000 lines", &g, DMENU_OPEN_CPU_MAX);

    let sampler = common::cpu::Sampler::start(d.pid());
    let typing = wtype_spawn(&sway, &["-s", "300", "-d", "30", "entry-1999", "-s", "1200", "-k", "Escape"]);
    std::thread::sleep(Duration::from_millis(300 + 10 * 30 + 500));
    let g = sampler.stop();
    report("launcher dmenu typing entry-1999, 2000 lines", &g, None);
    check("launcher dmenu typing entry-1999, 2000 lines", &g, DMENU_TYPING_CPU_MAX);
    assert!(typing.wait().unwrap().success(), "wtype");
    assert_eq!(menu.join().unwrap(), Ok(Reply::Cancelled));
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
}

/// The `alpheus-launch --dmenu` client's own CPU on 2,000 lines read from a file, from its spawn
/// to the open menu (it waits for the choice, so it is still alive to be read). Its run time is
/// the bridge's whole cost: connect, encode 2,000 lines, send.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_dmenu_client_cpu() {
    require_release(cfg!(debug_assertions));
    let (sway, _hypr, d, _bus) = start("cpu-dmenu-client");
    let binary = launch_binary();
    let input = sway.runtime.join("dmenu-lines");
    std::fs::write(
        &input,
        (0..LINES).fold(String::new(), |mut out, i| {
            let _ = writeln!(out, "entry-{i}");
            out
        }),
    )
    .unwrap();
    let mut command = Command::new(&binary);
    command
        .arg("--dmenu")
        .env_clear()
        .env("PATH", "")
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .stdin(std::fs::File::open(&input).unwrap())
        .stdout(Stdio::null());
    let t0 = Instant::now();
    let client = GroupChild::spawn(&mut command);
    let sampler = common::cpu::Sampler::start_at_spawn(client.id());
    let wait = d.wait_for_since("launcher shown on", t0, DELAY);
    assert!(wait.is_some(), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let g = sampler.stop();
    report("alpheus-launch --dmenu client, 2000 lines", &g, wait);
    check_threads("alpheus-launch --dmenu client, 2000 lines", &g, CLIENT_CPU_MAX, 1);
    // Escape, then the client exits on its own (reaped by the guard's drop otherwise).
    assert!(common::wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
}

/// `:smile` typed into the open launcher: the emoji table filtered at each key. One gesture.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_emoji_typing_cpu() {
    require_release(cfg!(debug_assertions));
    let (sway, _hypr, d, _bus) = start("cpu-emoji");
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for("launcher shown on", DELAY), "{:?}", d.log());
    std::thread::sleep(Duration::from_millis(500));
    let sampler = common::cpu::Sampler::start(d.pid());
    let typing = wtype_spawn(&sway, &["-s", "300", "-d", "30", ":smile", "-s", "1200", "-k", "Escape"]);
    std::thread::sleep(Duration::from_millis(300 + 6 * 30 + 500));
    let g = sampler.stop();
    report("launcher emoji typing :smile", &g, None);
    check("launcher emoji typing :smile", &g, EMOJI_CPU_MAX);
    assert!(typing.wait().unwrap().success(), "wtype");
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
}
