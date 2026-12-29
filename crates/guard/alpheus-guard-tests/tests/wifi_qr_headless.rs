//! `alpheus-wifi-qr` on the isolated headless sway (`tests/common`): the card with its code at output
//! scale 1 and 2, Escape, and a refusal. The program's `nmcli` is a fake script (the only program on
//! its `PATH` besides coreutils): never a real nmcli, never the user's session.
//! `nix develop -c cargo test -p alpheus-guard-tests --test wifi_qr_headless -- --ignored`

mod common;

use common::polkit::{build_sibling, coreutils, fake_script};
use common::{GroupChild, Ppm, Sway, TempDir, wtype};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(10);
const OUTPUT: &str = "HEADLESS-1";
/// A wallpaper that is neither black nor white, so the code's white square stands out.
const WALLPAPER: &str = "output * bg #808080 solid_color";
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

fn binary() -> PathBuf {
    match std::env::var_os("ALPHEUS_WIFI_QR_UNDER_TEST") {
        Some(path) => PathBuf::from(path),
        None => build_sibling("alpheus-wifi-qr"),
    }
}

/// A fake `nmcli` answering the three steps with fictional data; `key_mgmt` is the profile's.
fn fake_nmcli(dir: &Path, key_mgmt: &str) {
    let body = format!(
        "case \"$*\" in\n*UUID,TYPE*) echo 'bbbb1111-2222-4333-8444-555555555555:802-11-wireless';;\n\
         *ssid*) printf 'Maison-Test\\nno\\n{key_mgmt}\\n0 (none)\\n\\n\\n';;\n\
         *-s*) echo 'fake-pass-1234';;\nesac"
    );
    fake_script(dir, "nmcli", &body);
}

fn start(sway: &Sway, bin: &Path) -> GroupChild {
    let path = format!("{}:{}", bin.display(), coreutils().display());
    let mut command = Command::new(binary());
    command
        .env_clear()
        .env("PATH", path)
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    // SAFETY: one prctl(2) between fork and exec: the card dies with the test even on a SIGKILL.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    GroupChild::spawn(&mut command)
}

/// The pixels equal to `rgb`: their first and last column and row.
fn bbox(s: &Ppm, rgb: [u8; 3]) -> Option<((u32, u32), (u32, u32))> {
    let hits = (0..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some(rgb));
    hits.fold(None, |acc, (x, y)| match acc {
        None => Some(((x, x), (y, y))),
        Some(((x0, x1), (y0, y1))) => Some(((x0.min(x), x1.max(x)), (y0.min(y), y1.max(y)))),
    })
}

/// Whether `s` holds a white square code: a quiet zone of 4 modules, black finder patterns in the
/// top-left, top-right and bottom-left corners, and the white all around them.
fn is_code(s: &Ppm) -> bool {
    let Some(((x0, x1), (y0, y1))) = bbox(s, WHITE) else { return false };
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    // The text of the card may be white too: the code is the white square, so the box must be one.
    if w != h || w < 29 + 8 {
        return false;
    }
    // The first dark row inside the square is the top finder's first row: 7 dark modules, whose run
    // gives the module side (a row lower the finder's ring is only 1 module wide).
    let Some((y, x)) = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (y, x))).find(|&(y, x)| s.at(x, y) == Some(BLACK)) else {
        return false;
    };
    let run = (x..=x1).take_while(|&x| s.at(x, y) == Some(BLACK)).count() as u32;
    let m = run / 7;
    if m < 3 || !run.is_multiple_of(7) || !w.is_multiple_of(m) {
        return false;
    }
    let n = w / m - 8;
    let at = |col: u32, row: u32| s.at(x0 + (4 + col) * m + m / 2, y0 + (4 + row) * m + m / 2);
    at(0, 0) == Some(BLACK) && at(n - 1, 0) == Some(BLACK) && at(0, n - 1) == Some(BLACK) && s.at(x0 + m, y0 + m) == Some(WHITE)
}

fn exit_code(card: &mut GroupChild) -> Option<i32> {
    let end = Instant::now() + WITHIN;
    while Instant::now() < end {
        if let Some(status) = card.try_wait().unwrap() {
            return status.code();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn session(name: &str, scale: u32, key_mgmt: &str) -> (Sway, TempDir) {
    let sway = Sway::start_with_config(name, 1, WALLPAPER);
    std::fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
    // 1280x720 logical at either scale: the 41-module code of the fake password is taller than the
    // 360 logical rows a 1280x720 output leaves at scale 2, and the card would be cut.
    sway.command(&format!("output {OUTPUT} resolution {}x{} scale {scale}", 1280 * scale, 720 * scale));
    let dir = TempDir::new(&format!("alpheus-wifi-qr-{name}"));
    fake_nmcli(&dir.0, key_mgmt);
    (sway, dir)
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn the_card_shows_the_code_at_scale_1_and_2() {
    for scale in [1, 2] {
        let (sway, dir) = session(&format!("code{scale}"), scale, "wpa-psk");
        let _keyboard = sway.keyboard();
        let mut card = start(&sway, &dir.0);
        assert!(sway.wait_for_screen(OUTPUT, is_code), "no code at scale {scale}");
        sway.command("kill");
        let _ = card.kill();
    }
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn escape_closes_it() {
    let (sway, dir) = session("escape", 1, "wpa-psk");
    let _keyboard = sway.keyboard();
    let mut card = start(&sway, &dir.0);
    assert!(sway.wait_for_screen(OUTPUT, is_code), "no code");
    assert!(wtype(&sway, &["-s", "200", "-k", "Escape"]).success());
    assert_eq!(exit_code(&mut card), Some(0));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn a_refused_network_shows_its_message_and_no_code() {
    let (sway, dir) = session("refused", 1, "wpa-eap");
    let _keyboard = sway.keyboard();
    let mut card = start(&sway, &dir.0);
    // The card is up when its panel colour shows: the white square is never drawn.
    std::thread::sleep(Duration::from_secs(2));
    let shot = sway.screenshot(OUTPUT).expect("a screenshot");
    assert_ne!(shot.at(640, 5), Some([0x80; 3]), "the dim is over the wallpaper: the card is up");
    assert!(bbox(&shot, WHITE).is_none() || !is_code(&shot), "no code for an enterprise network");
    assert!(wtype(&sway, &["-s", "200", "-k", "Escape"]).success());
    assert_eq!(exit_code(&mut card), Some(0));
}
