//! The drawn wallpaper's cost: anonymous memory at rest against the same session without
//! `[wallpaper]`, no growth over repeated sets, and the peak while one is decoded and scaled. The
//! images are generated here (a 4K PNG, 4K JPEGs, a progressive JPEG), never a committed photo.
//!
//! The peak reads `VmHWM`, which counts the shm buffer the compositor displays (`w * h * 4`, one
//! at a time: each pool is dropped right after its commit; every client needs it) and the file
//! pages the decode touches. So the bound is on the growth of the peak over the daemon's resident
//! size just before the set (`clear_refs` 5 on the daemon's own PID resets the peak), less the
//! largest shm frame: at most the decoded image + one frame + 4 MB. A baseline JPEG holds its
//! planes and the converted output at once (`2 * decoded`, at the IDCT scale the decoder picks);
//! a progressive one also its coefficients.

use super::*;
use alpheus_common::launcher_ipc::socket_path;
use std::ffi::OsString;

const MB: u64 = 1024 * 1024;
/// `MAX_COEFFICIENTS` is 32 MB at 2 bytes per coefficient and every component at full size.
/// A 3840 x 2160 JPEG on a 1920 x 1080 output is decoded at half scale (`jpeg_target` in
/// `src/wallpaper/decode.rs`, not reachable from here): 1920 x 1080 pixels.
const HALF_4K: u64 = 1920 * 1080;
const PROGRESSIVE_SIZE: (u32, u32) = (3072, 1728);

/// A `w * h` RGB test pattern: smooth with a little structure, so every codec has work to do.
fn pattern(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let n = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503) ^ seed.wrapping_mul(97)) >> 28;
            data.extend_from_slice(&[((x * 255 / w) + n) as u8, ((y * 255 / h) + n) as u8, (((x + y + seed * 37) >> 3) & 0xff) as u8]);
        }
    }
    data
}

/// A 64 x 32 PNG: the small image the other suites' remembered wallpaper is.
pub(super) fn small_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 64, 32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&pattern(64, 32, 5)).unwrap();
    out
}

fn png_4k() -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 3840, 2160);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&pattern(3840, 2160, 1)).unwrap();
    out
}

fn jpeg(w: u32, h: u32, seed: u32, progressive: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut out, 85);
    e.set_progressive(progressive);
    if progressive {
        // Full-size chroma, so the coefficient bound below is exact (quality 85 would pick 4:2:0).
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    }
    e.encode(&pattern(w, h, seed), w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    out
}

/// `files` in a folder of the harness's runtime, the daemon started on it with `[wallpaper]`
/// (`wallpaper` false: no `[wallpaper]` at all, the comparison session). Outputs of `sizes`, HEADLESS-1 first.
fn start_session(name: &str, sizes: &[(u32, u32)], files: &[(&str, &[u8])], wallpaper: bool) -> (Sway, FakeHyprland, Daemon) {
    let sway = Sway::start(name, sizes.len() as u32);
    for (i, (w, h)) in sizes.iter().enumerate() {
        sway.command(&format!("output HEADLESS-{} mode --custom {w}x{h}", i + 1));
    }
    let hypr = FakeHyprland::start(&sway.runtime, SIGNATURE);
    let walls = sway.runtime.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    for (n, bytes) in files {
        std::fs::write(walls.join(n), bytes).unwrap();
    }
    let toml = format!("[wallpaper]\ndir = {:?}\n", walls.display().to_string());
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(AT_REST_NO_RESOURCES),
            launcher_toml: wallpaper.then_some(toml.as_str()),
            pw_dump: PwDump::Silent,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    std::thread::sleep(TRAY_SETTLE);
    (sway, hypr, d)
}

/// `--wallpaper next`, then waits for the `n`th `wallpaper: applied`.
fn next(sway: &Sway, d: &Daemon, n: usize) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = [OsString::from("--wallpaper"), OsString::from("next")];
    let code = alpheus_launch::run(&args, &socket_path(&sway.runtime), &mut std::io::empty(), &mut out, &mut err);
    assert_eq!(code, 0, "{:?}", d.log());
    assert!(d.wait_for_count("wallpaper: applied", n, DELAY), "{:?}", d.log());
}

/// A `Kb` field of the daemon's own `/proc/<pid>/status`.
fn status_kb(d: &Daemon, key: &str) -> u64 {
    let t = std::fs::read_to_string(format!("/proc/{}/status", d.pid())).unwrap();
    t.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.split_whitespace().next()).unwrap().parse().unwrap()
}

/// The daemon's peak resident size reset to its current one (`clear_refs` 5), on the PID the
/// harness started and no other.
fn reset_peak(d: &Daemon) {
    std::fs::write(format!("/proc/{}/clear_refs", d.pid()), "5").unwrap();
    let (hwm, rss) = (status_kb(d, "VmHWM:"), status_kb(d, "VmRSS:"));
    assert!(hwm <= rss + 64, "the peak was not reset: VmHWM {hwm} KB, VmRSS {rss} KB");
}

fn rest_without_wallpaper(name: &str, size: (u32, u32)) -> u64 {
    let (_sway, _hypr, d) = start_session(name, &[size], &[], false);
    d.anonymous_kb()
}

/// Anonymous KB of a session with `files` and `sets` sets (the last bound only on what rests).
fn rest_after(name: &str, size: (u32, u32), files: &[(&str, &[u8])], sets: usize) -> (u64, u64) {
    let (sway, _hypr, d) = start_session(name, &[size], files, true);
    for n in 1..=sets {
        next(&sway, &d, n);
    }
    std::thread::sleep(Duration::from_secs(3));
    assert!(d.thread_wakeups("alpheus-wallpap").is_none(), "a decode thread left behind");
    (d.anonymous_kb(), d.pss_kb())
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn anonymous_at_rest_with_a_wallpaper() {
    require_release(cfg!(debug_assertions));
    let png = png_4k();
    let base = rest_without_wallpaper("wall-rest-base", (1920, 1080));
    let (with, _) = rest_after("wall-rest", (1920, 1080), &[("a.png", &png)], 1);
    eprintln!("wallpaper at rest (KB anonymous): {with} drawn against {base} without");
    assert!(with <= base + 512, "{with} KB vs {base} KB anonymous: more than 512 KB at rest with a wallpaper");
}

/// Alternating PNG and JPEG. The first of each format warms the allocator up (the first JPEG
/// settles the arenas of jpeg-decoder's worker threads: +172 KB, then +56 and +24 over the next
/// two), so the reference is taken after one set of each, the PNG then the JPEG; the bound is on
/// what the eighteen others keep. A leak grows with every set, the warm-up stops by the tenth.
#[test]
#[ignore = "headless sway (nix develop)"]
fn twenty_sets_do_not_grow() {
    require_release(cfg!(debug_assertions));
    let (png, jpg) = (png_4k(), jpeg(3840, 2160, 2, false));
    let (sway, _hypr, d) = start_session("wall-twenty", &[(1920, 1080)], &[("a.png", &png), ("b.jpg", &jpg)], true);
    let mut series = Vec::new();
    for n in 1..=20 {
        next(&sway, &d, n);
        std::thread::sleep(Duration::from_millis(300));
        series.push(d.anonymous_kb());
    }
    std::thread::sleep(Duration::from_secs(3));
    let last = d.anonymous_kb();
    eprintln!("wallpaper, twenty sets (KB anonymous) after each: {series:?}, rested {last}");
    assert!(last <= series[1] + 128, "{last} KB after twenty sets vs {} KB after a PNG and a JPEG: more than 128 KB kept", series[1]);
    assert!(last <= series[9] + 64, "{last} KB after twenty sets vs {} KB after ten: still growing", series[9]);
}

/// One set on outputs of `sizes`: the growth of the daemon's peak resident size over its size
/// before, less the largest shm frame, in KB.
fn peak_growth(name: &str, sizes: &[(u32, u32)], image: (&str, &[u8])) -> (u64, u64) {
    let (sway, _hypr, d) = start_session(name, sizes, &[image], true);
    let before = status_kb(&d, "VmRSS:");
    reset_peak(&d);
    next(&sway, &d, 1);
    std::thread::sleep(Duration::from_millis(500));
    let mut distinct = sizes.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    // One RawPool is mapped at a time (dropped after its commit): only the largest frame is in the peak.
    let frames_kb: u64 = distinct.iter().map(|(w, h)| u64::from(w * h * 4) / 1024).max().unwrap_or(0);
    let hwm = status_kb(&d, "VmHWM:");
    (hwm.saturating_sub(before).saturating_sub(frames_kb), frames_kb)
}

fn assert_peak(what: &str, growth_kb: u64, bound_bytes: u64) {
    eprintln!("wallpaper peak, {what} (KB over rest, shm frames apart): {growth_kb}, bound {}", bound_bytes / 1024);
    assert!(growth_kb * 1024 <= bound_bytes, "{what}: peak grew by {growth_kb} KB, more than {} KB", bound_bytes / 1024);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn peak_while_setting_one_output() {
    require_release(cfg!(debug_assertions));
    let png = png_4k();
    let (growth, _) = peak_growth("wall-peak-one", &[(1920, 1080)], ("a.png", &png));
    assert_peak("4K PNG on one output", growth, 3840 * 2160 * 3 + 1920 * 1080 * 4 + 4 * MB);
    let jpg = jpeg(3840, 2160, 2, false);
    let (growth, _) = peak_growth("wall-peak-one-jpeg", &[(1920, 1080)], ("a.jpg", &jpg));
    assert_peak("4K baseline JPEG on one output", growth, 2 * HALF_4K * 3 + 1920 * 1080 * 4 + 4 * MB);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn peak_while_setting_two_sizes() {
    require_release(cfg!(debug_assertions));
    let png = png_4k();
    let sizes = [(1920, 1080), (1366, 768)];
    let (growth, _) = peak_growth("wall-peak-two", &sizes, ("a.png", &png));
    assert_peak("4K PNG on two sizes", growth, 3840 * 2160 * 3 + 1920 * 1080 * 4 + 4 * MB);
    let jpg = jpeg(3840, 2160, 2, false);
    let (growth, _) = peak_growth("wall-peak-two-jpeg", &sizes, ("a.jpg", &jpg));
    assert_peak("4K baseline JPEG on two sizes", growth, 2 * HALF_4K * 3 + 1920 * 1080 * 4 + 4 * MB);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn peak_while_setting_a_progressive_jpeg() {
    require_release(cfg!(debug_assertions));
    let (w, h) = PROGRESSIVE_SIZE;
    let jpg = jpeg(w, h, 3, true);
    let decoded = u64::from(w * h * 3);
    // The decoder's own bound: 8 x 8 blocks of 64 two-byte coefficients, three components.
    let coefficients = u64::from(w.div_ceil(8)) * u64::from(h.div_ceil(8)) * 64 * 2 * 3;
    assert!(coefficients <= 32 * MB, "the fixture is over the decoder's coefficient budget");
    let (growth, _) = peak_growth("wall-peak-progressive", &[(1920, 1080)], ("a.jpg", &jpg));
    assert_peak("progressive JPEG on one output", growth, 2 * decoded + coefficients + 1920 * 1080 * 4 + 4 * MB);
}

/// jpeg-decoder starts a short detached thread per component: ten sets must leave no arena behind.
#[test]
#[ignore = "headless sway (nix develop)"]
fn anonymous_at_rest_after_jpeg_sets() {
    require_release(cfg!(debug_assertions));
    let (a, b) = (jpeg(3840, 2160, 2, false), jpeg(3840, 2160, 4, false));
    let base = rest_without_wallpaper("wall-jpeg-base", (1920, 1080));
    let (with, _) = rest_after("wall-jpeg-rest", (1920, 1080), &[("a.jpg", &a), ("b.jpg", &b)], 10);
    eprintln!("wallpaper at rest after ten JPEG sets (KB anonymous): {with} against {base} without");
    assert!(with <= base + 512, "{with} KB vs {base} KB anonymous after ten JPEG sets: more than 512 KB — report to the owner");
}
