//! The outside pieces, measured in the disposable sway and never budgeted (they are not ours):
//! the wallpaper setters on one 4K image here, hyprlock below. The figures go to
//! `docs/features/wallpaper.md` and `docs/superpowers/audits/2026-12-01-cpu-spikes.md`.
//! A tool that is not on the PATH skips the test, never fails it.

use super::*;
use common::{Sway, skip};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// The wallpaper fixture's size: a 4K panel's.
const IMAGE: (u32, u32) = (3840, 2160);

/// Where `program` is on `path`, if anywhere (the first executable file of that name).
fn find_in_path(program: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    std::env::split_paths(path).map(|dir| dir.join(program)).find(|p| p.is_file())
}

fn on_path(program: &str) -> bool {
    find_in_path(program, &std::env::var_os("PATH").unwrap_or_default()).is_some()
}

/// A process this test started on THIS sway: its own group, killed with the test (PDEATHSIG), and
/// killed and reaped by its own PID on drop. The environment is cleared, the display is the sway's.
struct Outside {
    child: Child,
}

impl Outside {
    fn start(sway: &Sway, program: &str, args: &[&std::ffi::OsStr]) -> Outside {
        assert!(sway.runtime.join(&sway.wayland).exists(), "this test's compositor socket is not there");
        let err = std::fs::File::create(sway.runtime.join(format!("{program}.err"))).expect("the stderr file");
        let mut command = Command::new(program);
        command
            .args(args)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &sway.runtime)
            .env("XDG_RUNTIME_DIR", &sway.runtime)
            .env("WAYLAND_DISPLAY", &sway.wayland)
            .stdin(Stdio::null())
            .stdout(err.try_clone().expect("the stdout file"))
            .stderr(err)
            .process_group(0);
        // SAFETY: the closure runs in the child between fork and exec and makes one async-signal-safe
        // syscall (prctl), as the sway harness does: the tool dies with the test.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        Outside { child: command.spawn().unwrap_or_else(|e| panic!("{program}: {e}")) }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }

    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn pss_kb(pid: u32) -> u64 {
    let t = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).expect("smaps_rollup of the tool");
    t.lines().find_map(|l| l.strip_prefix("Pss:")).and_then(|v| v.split_whitespace().next()).and_then(|n| n.parse().ok()).expect("Pss")
}

fn crc32(chunks: &[&[u8]]) -> u32 {
    let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
    !chunks.iter().flat_map(|c| c.iter()).fold(!0u32, |c, b| table[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8))
}

/// A `w` × `h` RGB PNG: a diagonal gradient, written with no dependency. The filter byte of every
/// row is 0, and the deflate stream is one fixed-Huffman block of literals only (no match): a
/// stored block would make the setter's decoder a memcpy, this one makes it decode every byte
/// like a real file's inflate does, at a worse ratio than a photo's. The fixture is generated
/// into the runtime directory; no image is committed.
fn png_fixture(w: u32, h: u32) -> Vec<u8> {
    let mut raw = Vec::with_capacity((h * (w * 3 + 1)) as usize);
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            raw.extend_from_slice(&[(x * 255 / (w - 1).max(1)) as u8, (y * 255 / (h - 1).max(1)) as u8, ((x + y) & 0xff) as u8]);
        }
    }
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in raw.chunks(5552) {
        for byte in chunk {
            a += u32::from(*byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    // Deflate: BFINAL = 1, BTYPE = 01 (LSB first), then each literal's fixed code, Huffman codes
    // sent most significant bit first, so reversed into the LSB-first stream.
    let code = |lit: u8| -> (u32, u32) {
        let (c, len) = if lit < 144 { (0x30 + u32::from(lit), 8) } else { (0x190 + u32::from(lit) - 144, 9) };
        (c.reverse_bits() >> (32 - len), len)
    };
    let table: Vec<(u32, u32)> = (0..=255u8).map(code).collect();
    let mut z = vec![0x78, 0x01];
    let (mut acc, mut bits) = (0b011u64, 3u32);
    for byte in &raw {
        let (c, len) = table[*byte as usize];
        acc |= u64::from(c) << bits;
        bits += len;
        while bits >= 8 {
            z.push(acc as u8);
            acc >>= 8;
            bits -= 8;
        }
    }
    // End of block: 256, seven zero bits.
    bits += 7;
    while bits > 0 {
        z.push(acc as u8);
        acc >>= 8;
        bits = bits.saturating_sub(8);
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        png.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    png
}

#[test]
fn png_fixture_is_well_formed() {
    let png = png_fixture(8, 4);
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let mut at = 8;
    let mut kinds = Vec::new();
    while at < png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
        let (kind, data) = (&png[at + 4..at + 8], &png[at + 8..at + 8 + len]);
        let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
        assert_eq!(crc, crc32(&[kind, data]), "CRC of {:?}", String::from_utf8_lossy(kind));
        kinds.push(String::from_utf8_lossy(kind).into_owned());
        if kind == b"IHDR" {
            assert_eq!(&data[..8], &[0, 0, 0, 8, 0, 0, 0, 4]);
        }
        at += 12 + len;
    }
    assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
    // CRC-32 of "123456789" is the standard check value.
    assert_eq!(crc32(&[b"12345", b"6789"]), 0xcbf4_3926);
}

#[test]
fn a_tool_off_the_path_is_not_found() {
    assert!(find_in_path("alpheus-no-such-tool", &std::env::var_os("PATH").unwrap_or_default()).is_none());
    assert!(find_in_path("sh", std::ffi::OsStr::new("/nonexistent")).is_none());
}

/// CPU time of a child that has exited, from `wait4`'s rusage (user + system): the one way to read
/// a short-lived client's cost, its `/proc` entry being gone.
fn wait_cpu(mut child: Child) -> Duration {
    let pid = child.id() as libc::pid_t;
    let mut status = 0;
    // SAFETY: a zeroed rusage is a valid out-parameter; `pid` is our own child, waited for here
    // and nowhere else (`child` is forgotten below, never waited twice).
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        let waited = libc::wait4(pid, &mut status, 0, &mut usage);
        assert_eq!(waited, pid, "wait4 did not reap the client: its CPU would read 0");
        usage
    };
    let _ = child.stdin.take();
    std::mem::forget(child);
    let tv = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
    tv(usage.ru_utime) + tv(usage.ru_stime)
}

/// Setting a 4K image with each setter on a fresh sway: the CPU from the spawn to two seconds
/// after (swww: from the daemon's spawn to two seconds after its `img` client exited, the client's
/// own CPU apart), then the resident memory three seconds later. One line per setter
/// (`grep '^cpu setter'`); no budget. The sway's own screen is read once to prove the image was
/// decoded and shown (a setter that refuses the fixture would leave black).
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_setters_compared() {
    require_release(cfg!(debug_assertions));
    // (name, daemon program, args before the image, client program that sets it)
    const SETTERS: &[(&str, &str, &[&str], Option<&str>)] =
        &[("swaybg", "swaybg", &["-m", "fill", "-i"], None), ("wbg", "wbg", &[], None), ("swww", "awww-daemon", &[], Some("awww"))];
    for (name, program, args, client) in SETTERS {
        let wanted: Vec<&str> = std::iter::once(program).chain(client.iter()).copied().collect();
        if let Some(missing) = wanted.iter().find(|p| !on_path(p)) {
            skip("wallpaper_setters_compared", &format!("{name}: {missing} is not on the PATH"));
            continue;
        }
        let sway = Sway::start(&format!("cpu-setter-{name}"), 1);
        let image = sway.runtime.join("wall.png");
        std::fs::write(&image, png_fixture(IMAGE.0, IMAGE.1)).expect("the fixture");
        let image_arg = image.as_os_str();
        let mut setter = if client.is_some() {
            Outside::start(&sway, program, &[])
        } else {
            let mut all: Vec<&std::ffi::OsStr> = args.iter().map(std::ffi::OsStr::new).collect();
            all.push(image_arg);
            Outside::start(&sway, program, &all)
        };
        let sampler = common::cpu::Sampler::start_at_spawn(setter.pid());
        let client_cpu = client.map(|c| {
            std::thread::sleep(Duration::from_secs(1));
            let out = Command::new(c)
                .args(["img"])
                .arg(image_arg)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap_or_default())
                .env("HOME", &sway.runtime)
                .env("XDG_RUNTIME_DIR", &sway.runtime)
                .env("WAYLAND_DISPLAY", &sway.wayland)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap_or_else(|e| panic!("{c}: {e}"));
            wait_cpu(out)
        });
        std::thread::sleep(Duration::from_secs(2));
        let g = sampler.stop();
        std::thread::sleep(Duration::from_secs(3));
        assert!(setter.alive(), "{name} exited: {:?}", std::fs::read_to_string(sway.runtime.join(format!("{program}.err"))));
        let pss = pss_kb(setter.pid());
        let shown = sway.screenshot("HEADLESS-1").and_then(|s| s.at(640, 360)).is_some_and(|p| p != [0, 0, 0]);
        assert!(shown, "{name}: the image was not on the screen (the setter refused the fixture)");
        let client_cpu = client_cpu.map_or(String::new(), |c| format!(", client {:.1} ms", c.as_secs_f64() * 1e3));
        eprintln!(
            "cpu setter {name}: cpu {:.1} ms, burst {:.1} ms{client_cpu}, PSS {pss} KB at rest, image shown",
            g.cpu.as_secs_f64() * 1e3,
            g.burst.as_secs_f64() * 1e3
        );
    }
}

/// swaybg on the images the daemon's own `wallpaper_set_4k_png` and `wallpaper_set_4k_jpeg` set
/// (`common::images`, a 1920 x 1080 output): the comparison the drawn wallpaper is kept against.
/// Its CPU from the spawn to two seconds later; one `cpu swaybg` line each, no budget.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_swaybg_on_the_drawn_images() {
    require_release(cfg!(debug_assertions));
    if !on_path("swaybg") {
        skip("wallpaper_swaybg_on_the_drawn_images", "swaybg is not on the PATH");
        return;
    }
    let images = [("PNG", "wall.png", common::images::png_4k()), ("JPEG", "wall.jpg", common::images::jpeg(3840, 2160, 2, false))];
    for (what, file, bytes) in images {
        let sway = Sway::start(&format!("cpu-swaybg-{what}"), 1);
        sway.command("output HEADLESS-1 mode --custom 1920x1080");
        let image = sway.runtime.join(file);
        std::fs::write(&image, bytes).expect("the fixture");
        let mut setter = Outside::start(&sway, "swaybg", &[std::ffi::OsStr::new("-m"), "fill".as_ref(), "-i".as_ref(), image.as_os_str()]);
        let sampler = common::cpu::Sampler::start_at_spawn(setter.pid());
        std::thread::sleep(Duration::from_secs(2));
        let g = sampler.stop();
        assert!(setter.alive(), "swaybg exited: {:?}", std::fs::read_to_string(sway.runtime.join("swaybg.err")));
        let shown = sway.screenshot("HEADLESS-1").and_then(|s| s.at(960, 540)).is_some_and(|p| p != [0, 0, 0]);
        assert!(shown, "swaybg {what}: the image was not on the screen");
        eprintln!("cpu swaybg {what}: cpu {:.1} ms, burst {:.1} ms", g.cpu.as_secs_f64() * 1e3, g.burst.as_secs_f64() * 1e3);
    }
}

/// A copy of the owner's hyprlock configuration for the test's runtime directory: every
/// `path =` value that names a file becomes `image` (the owner's pictures stay on his disk;
/// `screenshot` is a keyword, not a file, and stays), every value holding a `cmd[...]` becomes a
/// fixed string (a label never runs a host command), `auth { fingerprint { enabled = false } }`
/// is appended (no fprintd on the real system bus), and every `source =` target is copied next
/// to the copy, read-only for the source, and the line points at that copy. `~` in a `source`
/// is `home` (None: unknown, so the fallback), a relative one is relative to `dir` (the original's
/// folder); a target missing there is looked up by file name in `dir`. An unreadable target, a
/// glob or a loop of sources is an `Err` (the reason). hyprlock's own PAM stack is still the
/// host's: nothing is ever typed into the lock screen.
fn hyprlock_conf_copy(conf: &str, dir: &Path, home: Option<&Path>, into: &Path, image: &Path) -> Result<String, String> {
    let mut out = copy_conf(conf, dir, home, into, image, &mut Vec::new(), &mut 0)?;
    out.push_str("auth {\n    fingerprint {\n        enabled = false\n    }\n}\n");
    Ok(out)
}

/// `hyprlock_conf_copy`'s walk: `stack` holds the files being copied (a loop is a source already
/// in it), `count` numbers the copies.
fn copy_conf(
    conf: &str,
    dir: &Path,
    home: Option<&Path>,
    into: &Path,
    image: &Path,
    stack: &mut Vec<PathBuf>,
    count: &mut u32,
) -> Result<String, String> {
    let mut out = String::new();
    for line in conf.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        let key_value = trimmed.split_once('=').map(|(k, v)| (k.trim(), v.trim()));
        match key_value {
            Some((key, value)) if value.contains("cmd[") => out.push_str(&format!("{indent}{key} = fixed text\n")),
            Some(("path", value)) if value != "screenshot" => out.push_str(&format!("{indent}path = {}\n", image.display())),
            Some(("source", value)) => {
                if value.contains(['*', '?', '[']) {
                    return Err("a sourced file is a glob".into());
                }
                let named = match (value.strip_prefix("~/"), home) {
                    (Some(rest), Some(home)) => home.join(rest),
                    (Some(_), None) => PathBuf::new(),
                    (None, _) => dir.join(value),
                };
                // Copied to another machine, the configuration has no `~/.config/hypr` there: the
                // file of that name beside the copy stands in.
                let beside = dir.join(Path::new(value).file_name().unwrap_or_default());
                let original = if named.is_file() { named } else { beside };
                let canonical = original.canonicalize().map_err(|_| "a sourced file is unreadable".to_string())?;
                if stack.contains(&canonical) {
                    return Err("the sourced files loop".into());
                }
                let text = std::fs::read_to_string(&canonical).map_err(|_| "a sourced file is unreadable".to_string())?;
                *count += 1;
                let copy = into.join(format!("source-{count}.conf"));
                stack.push(canonical.clone());
                // A sourced file holds no picture path or command of the owner's either.
                let inner = copy_conf(&text, canonical.parent().unwrap_or(dir), home, into, image, stack, count)?;
                stack.pop();
                std::fs::write(&copy, inner).map_err(|_| "the copy cannot be written".to_string())?;
                out.push_str(&format!("source = {}\n", copy.display()));
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    Ok(out)
}

#[test]
fn hyprlock_conf_copy_replaces_pictures_and_follows_sources() {
    let tmp = std::env::temp_dir().join(format!("alpheus-it-{}-conf-copy", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let (home, into) = (tmp.join("home"), tmp.join("into"));
    std::fs::create_dir_all(home.join(".config/hypr")).unwrap();
    std::fs::create_dir_all(&into).unwrap();
    std::fs::write(home.join(".config/hypr/colors.conf"), "$accent = rgba(10, 20, 30, 1.0)\n").unwrap();
    let conf = "source = ~/.config/hypr/colors.conf\nbackground {\n    path = /nowhere/private.png\n    blur_passes = 3\n}\nbackground {\n    path = screenshot\n}\nlabel {\n    text = cmd[update:60000] touch /nowhere/ran\n}\n";
    let image = Path::new("/run/fixture.png");
    let copy = hyprlock_conf_copy(conf, &home, Some(&home), &into, image).unwrap();
    assert!(copy.contains("    path = /run/fixture.png\n"), "{copy}");
    assert!(!copy.contains("private.png"), "{copy}");
    assert!(copy.contains("    path = screenshot\n") && copy.contains("blur_passes = 3"), "{copy}");
    assert!(!copy.contains("cmd[") && !copy.contains("touch") && copy.contains("    text = fixed text\n"), "{copy}");
    assert!(copy.ends_with("auth {\n    fingerprint {\n        enabled = false\n    }\n}\n"), "{copy}");
    let sourced = copy.lines().next().unwrap().strip_prefix("source = ").unwrap();
    assert!(Path::new(sourced).starts_with(&into), "the source points into the copy: {copy}");
    assert_eq!(std::fs::read_to_string(sourced).unwrap(), "$accent = rgba(10, 20, 30, 1.0)\n");
    // On another machine the sourced file sits beside the configuration, `home` has nothing; with
    // no home at all (HOME unset or empty) `~/x` is never resolved against the working directory.
    std::fs::write(home.join("colors.conf"), "$accent = beside\n").unwrap();
    for home in [Some(tmp.join("nohome")), None] {
        let copy = hyprlock_conf_copy(conf, &home_dir(&tmp), home.as_deref(), &into, image).unwrap();
        let sourced = copy.lines().next().unwrap().strip_prefix("source = ").unwrap();
        assert_eq!(std::fs::read_to_string(sourced).unwrap(), "$accent = beside\n");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

fn home_dir(tmp: &Path) -> PathBuf {
    tmp.join("home")
}

#[test]
fn hyprlock_conf_copy_refuses_loops_globs_and_missing_sources() {
    let tmp = std::env::temp_dir().join(format!("alpheus-it-{}-conf-loop", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let (dir, into) = (tmp.join("dir"), tmp.join("into"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&into).unwrap();
    let image = Path::new("/run/fixture.png");
    let copy = |conf: &str| hyprlock_conf_copy(conf, &dir, None, &into, image);
    std::fs::write(dir.join("self.conf"), "source = self.conf\n").unwrap();
    std::fs::write(dir.join("a.conf"), "source = b.conf\n").unwrap();
    std::fs::write(dir.join("b.conf"), "source = a.conf\n").unwrap();
    assert!(copy("source = self.conf\n").unwrap_err().contains("loop"));
    assert!(copy("source = a.conf\n").unwrap_err().contains("loop"));
    assert!(copy("source = missing.conf\n").unwrap_err().contains("unreadable"));
    assert!(copy("source = *.conf\n").unwrap_err().contains("glob"));
    // The same file sourced twice, not nested, is no loop.
    std::fs::write(dir.join("c.conf"), "x = 1\n").unwrap();
    assert!(copy("source = c.conf\nsource = c.conf\n").is_ok());
    let _ = std::fs::remove_dir_all(&tmp);
}

/// hyprlock locking the headless sway and unlocking by SIGUSR1, with the owner's own
/// configuration (`ALPHEUS_HYPRLOCK_CONF`, copied into the runtime directory, never edited,
/// its pictures replaced, see `hyprlock_conf_copy`; without it the test skips). Printed, never
/// budgeted: the CPU from the spawn to "locked" (the wait is the owner's), the PSS and the CPU
/// over two seconds of the locked screen, the CPU of the unlock. Skipped when hyprlock is absent,
/// the sway lacks `ext_session_lock_manager_v1`, or hyprlock cannot lock here (it draws with EGL).
#[test]
#[ignore = "headless sway (nix develop)"]
fn hyprlock_lock_and_unlock() {
    require_release(cfg!(debug_assertions));
    const NAME: &str = "hyprlock_lock_and_unlock";
    let Some(conf) = std::env::var_os("ALPHEUS_HYPRLOCK_CONF").map(PathBuf::from).filter(|p| p.is_file()) else {
        return skip(NAME, "ALPHEUS_HYPRLOCK_CONF names no readable file");
    };
    if !on_path("hyprlock") {
        return skip(NAME, "hyprlock is not on the PATH");
    }
    let sway = Sway::start("cpu-hyprlock", 1);
    if !sway.offers("ext_session_lock_manager_v1") {
        return skip(NAME, "this sway does not offer ext_session_lock_manager_v1");
    }
    let image = sway.runtime.join("wall.png");
    std::fs::write(&image, png_fixture(IMAGE.0, IMAGE.1)).expect("the fixture");
    let text = std::fs::read_to_string(&conf).expect("the configuration");
    let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| !h.as_os_str().is_empty());
    let copy = sway.runtime.join("hyprlock.conf");
    let dir = conf.parent().unwrap_or(Path::new("."));
    match hyprlock_conf_copy(&text, dir, home.as_deref(), &sway.runtime, &image) {
        Ok(copied) => std::fs::write(&copy, copied).expect("the copy"),
        Err(reason) => return skip(NAME, &reason),
    }
    let err = sway.runtime.join("hyprlock.err");
    let mut lock = Outside::start(&sway, "hyprlock", &[std::ffi::OsStr::new("-v"), std::ffi::OsStr::new("-c"), copy.as_os_str()]);
    let sampler = common::cpu::Sampler::start_at_spawn(lock.pid());
    let t0 = Instant::now();
    // hyprlock's own log (never printed: with `-v` it names the pictures): the line it writes when
    // the compositor confirms the lock.
    let locked = || std::fs::read_to_string(&err).is_ok_and(|t| t.contains("onLockLocked called"));
    let wait = loop {
        if locked() {
            break Some(t0.elapsed());
        }
        if !lock.alive() || t0.elapsed() > DELAY {
            break None;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    let to_lock = sampler.stop();
    let Some(wait) = wait else {
        return skip(NAME, "hyprlock did not lock the headless sway (no EGL here?)");
    };
    let at_rest = common::cpu::Sampler::start(lock.pid());
    std::thread::sleep(Duration::from_secs(2));
    let at_rest = at_rest.stop();
    let pss = pss_kb(lock.pid());

    let unlock = common::cpu::Sampler::start(lock.pid());
    let t1 = Instant::now();
    // SAFETY: SIGUSR1 to our own child by its PID, hyprlock's documented unlock signal.
    assert_eq!(unsafe { libc::kill(lock.pid() as libc::pid_t, libc::SIGUSR1) }, 0);
    while lock.alive() && t1.elapsed() < DELAY {
        std::thread::sleep(Duration::from_millis(1));
    }
    let gone = !lock.alive();
    let unlock_wait = t1.elapsed();
    let unlock = unlock.stop();
    assert!(gone, "hyprlock still runs {DELAY:?} after SIGUSR1");
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    eprintln!(
        "cpu hyprlock: lock {:.1} ms of CPU (burst {:.1} ms) in {:.0} ms, locked {:.1} ms of CPU per 2 s, PSS {pss} KB, unlock {:.1} ms of CPU (burst {:.1} ms) in {:.0} ms",
        ms(to_lock.cpu),
        ms(to_lock.burst),
        ms(wait),
        ms(at_rest.cpu),
        ms(unlock.cpu),
        ms(unlock.burst),
        ms(unlock_wait)
    );
}
