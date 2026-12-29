//! The website's screenshots of the guard group's cards (`site/images/`): each test stages one card
//! on the disposable sway, in the Ink theme (dark) at output scale 2, with fixture data only, and
//! writes the whole output as a PNG into `$ALPHEUS_SITE_SHOTS` (an absolute folder of the caller's,
//! never under the repository), to be cropped and run through oxipng by hand. Without that variable
//! each test says so and does nothing: they are a tool for the site, not a check of behaviour. Never
//! a real network, program, bus or session.
//!
//! `ALPHEUS_SITE_SHOTS=/tmp/shots nice -n 19 nix develop -c cargo test -q -p alpheus-guard-tests --test site_shots -- --ignored`

mod common;

use alpheus_polkit_request::request::{Request as PolkitRequest, encode};
use alpheus_polkit_request::{identity::Identity, probe::HelperPaths};
use common::polkit::{build_sibling, coreutils, fake_script};
use common::{GroupChild, Sway, TempDir, skip, wtype_spawn};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const OUTPUT: &str = "HEADLESS-1";
/// The page's own background behind the cards (Ink dark's `bar_bg`).
const WALLPAPER: &str = "output * bg #101010 solid_color";
/// Ink, dark: the palette the site wears.
const INK: &str = "theme = \"ink\"\nmode = \"dark\"\n";

/// The folder the PNGs go to, or None (the test is skipped).
fn shots(test: &str) -> Option<PathBuf> {
    match std::env::var_os("ALPHEUS_SITE_SHOTS") {
        Some(dir) if Path::new(&dir).is_absolute() => {
            std::fs::create_dir_all(&dir).unwrap();
            Some(PathBuf::from(dir))
        }
        _ => {
            skip(test, "ALPHEUS_SITE_SHOTS is not an absolute folder");
            None
        }
    }
}

/// A sway with a plain wallpaper, Ink and 1280x720 logical at scale 2, before anything draws on it.
fn stage(name: &str) -> Sway {
    let sway = Sway::start_with_config(name, 1, WALLPAPER);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), INK).unwrap();
    sway.command(&format!("output {OUTPUT} resolution 2560x1440 scale 2"));
    thread::sleep(Duration::from_millis(800));
    sway
}

/// The whole output, written as `<dir>/<name>.png` by grim (this sway only).
fn grab(sway: &Sway, dir: &Path, name: &str) {
    let to = dir.join(format!("{name}.png"));
    let status = Command::new("grim")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .args(["-t", "png", "-o", OUTPUT])
        .arg(&to)
        .status()
        .unwrap();
    assert!(status.success(), "grim wrote {name}");
    let png = std::fs::read(&to).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}

/// A program of this workspace started on `sway` with a cleared environment, `bin` first on its PATH,
/// killed with the test.
fn card(sway: &Sway, program: &Path, bin: &Path, stdin: Option<&[u8]>) -> GroupChild {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("PATH", format!("{}:{}", bin.display(), coreutils().display()))
        .env("HOME", &sway.runtime)
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null());
    // SAFETY: one prctl(2) between fork and exec: the card dies with the test even on a SIGKILL.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = GroupChild::spawn(&mut command);
    if let Some(bytes) = stdin {
        let _ = child.stdin.take().unwrap().write_all(bytes);
    }
    child
}

/// `alpheus-wifi-qr` on an invented network, read through a fake `nmcli`.
#[test]
#[ignore = "headless sway and grim (nix develop); a tool for the site"]
fn site_shots_wifi_qr() {
    let Some(dir) = shots("wifi-qr") else { return };
    let sway = stage("site-wifi-qr");
    let _keyboard = sway.keyboard();
    let bin = TempDir::new("alpheus-site-wifi-qr");
    let body = "case \"$*\" in\n*UUID,TYPE*) echo 'bbbb1111-2222-4333-8444-555555555555:802-11-wireless';;\n\
                *ssid*) printf 'Maison-Test\\nno\\nwpa-psk\\n0 (none)\\n\\n\\n';;\n*-s*) echo 'fake-pass-1234';;\nesac";
    fake_script(&bin.0, "nmcli", body);
    let mut qr = card(&sway, &build_sibling("alpheus-wifi-qr"), &bin.0, None);
    thread::sleep(Duration::from_millis(1500));
    grab(&sway, &dir, "wifi-qr");
    let _ = qr.kill();
}

/// The polkit card for an invented action, asked for `nobody` (never the user running the test).
#[test]
#[ignore = "headless sway and grim (nix develop); a tool for the site"]
fn site_shots_polkit() {
    let Some(dir) = shots("polkit") else { return };
    let sway = stage("site-polkit");
    let _keyboard = sway.keyboard();
    let bin = TempDir::new("alpheus-site-polkit");
    let helper = fake_script(&bin.0, "helper", "read cookie\nprintf '%s\\n' 'PAM_PROMPT_ECHO_OFF Password: '\nread answer\necho FAILURE");
    let request = PolkitRequest {
        cookie: "cookie-for-the-site".into(),
        message: "Authentication is needed to change the system's time zone".into(),
        identities: vec![Identity::User(65534)],
        helper: HelperPaths { socket: None, setuid: Some(helper) },
    };
    let mut prompt = card(&sway, &build_sibling("alpheus-polkit-prompt"), &bin.0, Some(&encode(&request)));
    thread::sleep(Duration::from_millis(1500));
    // A few typed characters show as dots; nothing is ever sent.
    let typing = wtype_spawn(&sway, &["-s", "300", "abcdefgh", "-s", "8000"]);
    thread::sleep(Duration::from_millis(1500));
    grab(&sway, &dir, "polkit");
    drop(typing);
    let _ = prompt.kill();
}
