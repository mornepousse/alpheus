//! The outside pieces, measured in the disposable sway and never budgeted (they are not ours):
//! the wallpaper setters on one 4K image here, hyprlock below. The figures go to
//! `docs/features/wallpaper.md` and `docs/superpowers/audits/2026-12-01-cpu-spikes.md`.
//! A tool that is not on the PATH skips the test, never fails it.

use super::*;
use common::{Sway, skip};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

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
            .stdout(Stdio::null())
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
        libc::wait4(pid, &mut status, 0, &mut usage);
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
        let client_cpu = client_cpu.map_or(String::new(), |c| format!(", client {:.1} ms", c.as_secs_f64() * 1e3));
        eprintln!(
            "cpu setter {name}: cpu {:.1} ms, burst {:.1} ms{client_cpu}, PSS {pss} KB at rest, image shown {shown}",
            g.cpu.as_secs_f64() * 1e3,
            g.burst.as_secs_f64() * 1e3
        );
    }
}
