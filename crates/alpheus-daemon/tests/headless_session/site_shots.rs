//! The website's screenshots (`site/images/`): each test stages one view on the disposable sway, in
//! the Ink theme (dark) at output scale 2, with fixture data only, and writes the whole output as a
//! PNG into `$ALPHEUS_SITE_SHOTS` (an absolute folder of the caller's, never under the repository),
//! to be cropped and run through oxipng by hand. Without that variable each test says so and does
//! nothing: they are a tool for the site, not a check of behaviour. Never a real network, program,
//! bus or session.
//!
//! `ALPHEUS_SITE_SHOTS=/tmp/shots nice -n 19 nix develop -c cargo test -q -p alpheus-daemon --test headless_session -- --ignored site_shots`

use super::*;
use alpheus_common::polkit_request::{HelperPaths, Identity, Request as PolkitRequest, encode};
use common::polkit::{build_sibling, coreutils, fake_script};
use common::skip;
use std::os::unix::process::CommandExt;

const OUTPUT: &str = "HEADLESS-1";
/// The page's own background behind the cards and the lock (Ink dark's `bar_bg`).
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

/// The Ink theme in this sway's configuration folder.
fn ink(sway: &Sway) {
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), INK).unwrap();
}

/// 1280x720 logical at scale 2: every picture is drawn for a 2x screen and shown at half size.
fn scale_2(sway: &Sway) {
    sway.command(&format!("output {OUTPUT} resolution 2560x1440 scale 2"));
    thread::sleep(Duration::from_millis(800));
}

/// A sway with a plain wallpaper, Ink and scale 2, before anything draws on it.
fn stage(name: &str) -> Sway {
    let sway = Sway::start_with_config(name, 1, WALLPAPER);
    ink(&sway);
    scale_2(&sway);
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

/// The daemon on `sway` (the fake Hyprland its backend reads), with `o`, ready.
fn daemon_on(sway: &Sway, o: &DaemonOptions) -> (FakeHyprland, Daemon) {
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let d = start_daemon_with(sway, o);
    ready(&d);
    thread::sleep(Duration::from_millis(500));
    (hypr, d)
}

const APPS: [(&str, &str); 3] = [
    ("alpheus-editor.desktop", "[Desktop Entry]\nType=Application\nName=Editor\nComment=Edit text files\nExec=true\n"),
    ("alpheus-files.desktop", "[Desktop Entry]\nType=Application\nName=Files\nComment=Browse folders and files\nExec=true\n"),
    ("alpheus-notes.desktop", "[Desktop Entry]\nType=Application\nName=Notebook\nComment=Write notes\nExec=true\n"),
];

/// Recent files under `~/Documents` (the runtime folder is the daemon's HOME), newest first, and a
/// text head for the preview. Every name and line is invented.
fn recent_files(sway: &Sway) {
    let docs = sway.runtime.join("Documents");
    std::fs::create_dir_all(&docs).unwrap();
    let files = [
        (
            "notes-meeting.md",
            "text/markdown",
            "# Meeting, Thursday\n\n- move the release to Monday\n- test the lock on two screens\n- ask about the printer\n",
        ),
        ("notes-reading.md", "text/markdown", "# To read\n\n- the Wayland book, chapter 7\n- the calloop examples\n"),
        ("notes-recipes.txt", "text/plain", "Lentil soup\n\n200 g lentils, one onion, two carrots.\n"),
        ("invoice-2026-11.pdf", "application/pdf", ""),
    ];
    let mut xbel = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"\n      xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n      xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\">\n",
    );
    for (i, (name, mime, text)) in files.iter().enumerate() {
        std::fs::write(docs.join(name), text).unwrap();
        let date = format!("2026-12-14T1{}:00:00Z", 5 - i);
        xbel.push_str(&format!(
            "  <bookmark href=\"file://{}/{name}\" added=\"{date}\" modified=\"{date}\" visited=\"{date}\">\n    <info>\n      <metadata owner=\"http://freedesktop.org\">\n        <mime:mime-type type=\"{mime}\"/>\n      </metadata>\n    </info>\n  </bookmark>\n",
            docs.display()
        ));
    }
    xbel.push_str("</xbel>\n");
    std::fs::create_dir_all(sway.runtime.join("data")).unwrap();
    std::fs::write(sway.runtime.join("data/recently-used.xbel"), xbel).unwrap();
}

/// The launcher typed `keys` into (wtype's keyboard lives while the picture is taken).
fn launcher_shot(name: &str, prepare: impl FnOnce(&Sway), keys: &[&str], settle: Duration) {
    let Some(dir) = shots(name) else { return };
    let sway = stage(name);
    prepare(&sway);
    let (_hypr, d) = daemon_on(&sway, &DaemonOptions { desktop_files: &APPS, ..DaemonOptions::default() });
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    let mut args = vec!["-s", "300"];
    args.extend_from_slice(keys);
    args.extend_from_slice(&["-s", "8000", "-k", "Escape"]);
    let typing = wtype_spawn(&sway, &args);
    thread::sleep(settle);
    grab(&sway, &dir, name);
    drop(typing);
}

/// The Files tab (`~notes`) with the preview of the newest file (Ctrl+Space).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop); a tool for the site"]
fn site_shots_launcher_files() {
    let keys = ["~notes", "-s", "700", "-M", "ctrl", "-k", "space", "-m", "ctrl"];
    launcher_shot("launcher-files", recent_files, &keys, Duration::from_millis(2500));
}

/// The symbol picker (`:arrow`).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop); a tool for the site"]
fn site_shots_symbols() {
    launcher_shot("symbols", |_| {}, &[":arrow"], Duration::from_millis(1800));
}

/// The notepad with three tabs, on the second.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop); a tool for the site"]
fn site_shots_notes() {
    let Some(dir) = shots("notes") else { return };
    let sway = stage("site-notes");
    let state = sway.runtime.join("state/alpheus");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let pads = [
        ("notes.txt", "Call the garage before noon\nBuy stamps\n"),
        ("notes-2.txt", "Release checklist\n\n[x] changelog\n[x] measurements\n[ ] tag\n[ ] packages\n"),
        ("notes-3.txt", "Bread: 500 g flour, 350 g water, 10 g salt, a little yeast.\n"),
    ];
    for (name, text) in pads {
        let file = state.join(name);
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    std::fs::write(state.join("notes-tab"), "2\n").unwrap();
    let (_hypr, d) = daemon_on(&sway, &DaemonOptions::default());
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    // The pad closes when its keyboard goes: wtype's own lives while the picture is taken.
    let typing = wtype_spawn(&sway, &["-s", "8000", "-k", "Escape"]);
    thread::sleep(Duration::from_millis(1500));
    grab(&sway, &dir, "notes");
    drop(typing);
}

/// The reading pill, the second sentence playing at ×1.5.
#[test]
#[ignore = "headless sway and grim (nix develop); a tool for the site"]
fn site_shots_voice() {
    let Some(dir) = shots("voice") else { return };
    let sway = stage("site-voice");
    tools_script(
        &sway,
        "fed-engine",
        "d=$2\nk=0\nwhile IFS= read -r line; do\n printf 'RIFF' > \"$d/$k.wav\"\n printf '%s\\n' \"$d/$k.wav\"\n k=$((k+1))\ndone",
    );
    // The first sentence ends at once, the second plays long enough for the picture.
    tools_script(&sway, "stub-play", "case \"$1\" in *0.wav) exit 0;; esac\nexec sleep 20");
    let voice = "[voice]\ntts = [\"fed-engine\", \"--dir\", \"{dir}\"]\nplayer = [\"stub-play\", \"{file}\", \"{speed}\"]\nspeed = 1.5\n";
    let options = DaemonOptions { backend: Backend::Sway, bar_toml: Some(voice), ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    ready(&d);
    let _selection = clip_copy(&sway, "A text to read aloud. It has three sentences. This is the third.", false);
    assert_eq!(launcher(&sway, &Request::Read(alpheus_common::launcher_ipc::ReadVerb::Selection)), Reply::Done);
    thread::sleep(Duration::from_millis(2000));
    grab(&sway, &dir, "voice");
    assert_eq!(launcher(&sway, &Request::Read(alpheus_common::launcher_ipc::ReadVerb::Stop)), Reply::Done);
    assert!(wait_until(|| d.count("voice: pill gone") == 1), "{:?}", d.log());
}

/// The quick panel on its Wi-Fi detail (the fake NetworkManager's three invented networks).
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop); a tool for the site"]
fn site_shots_quick_wifi() {
    let Some(dir) = shots("quick-wifi") else { return };
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("site-quick-wifi");
    ink(&sway);
    scale_2(&sway);
    assert_eq!(quick_verb(&sway, &["--quick", "wifi"]), EXIT_OK);
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(wait_for_the_detail(&nm), "{:?}", nm.calls());
    thread::sleep(Duration::from_millis(500));
    grab(&sway, &dir, "quick-wifi");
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
