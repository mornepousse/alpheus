//! The launcher's recent files and Quick Look: what an open box with `~report` typed costs over a
//! closed one (the xbel read, 500 `stat`s, the rows), what the preview of a thumbnailed file costs
//! (the decode of a 256 px PNG on the short-lived loader thread), nothing left behind once they are
//! gone, and no wake-up at rest after file opens, an Open folder and a preview.
//!
//! The fixtures are written at run time under the harness's runtime directory, never the machine's:
//! a synthetic 500-entry `recently-used.xbel` in the daemon's `XDG_DATA_HOME`, the files it names
//! (empty, under `<runtime>/Documents/`: an entry whose file is gone is greyed and refused, so the
//! rows would not be the ones a real desktop has), a 256 px thumbnail for `report-1.pdf` in
//! `$HOME/.cache/thumbnails/large/`, and stubs of `gdbus` (exits 1: the Open folder falls back) and
//! `xdg-open` (records its arguments) first on the daemon's PATH.

use super::small_features::{BoxBounds, OpenBound, typed_box_pss_with};
use super::*;
use std::fmt::Write as _;

const ENTRIES: usize = 500;
/// The preview is the one of `report-1`, the newest entry: the first row of `~report-1`.
const PREVIEWED: usize = 1;

/// A `file://` href of the n-th report under `dir`.
fn href(dir: &Path, n: usize) -> String {
    format!("file://{}/report-{n}.pdf", dir.display())
}

/// The xbel text: report-1 the newest, each next one a minute older, on 2026-12-14.
fn xbel(dir: &Path) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"\n      xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n      xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\">\n",
    );
    for n in 1..=ENTRIES {
        let minute = 1439 - n;
        let date = format!("2026-12-14T{:02}:{:02}:00Z", minute / 60, minute % 60);
        let _ = write!(
            text,
            "  <bookmark href=\"{}\" added=\"{date}\" modified=\"{date}\" visited=\"{date}\">\n    <info>\n      <metadata owner=\"http://freedesktop.org\">\n        <mime:mime-type type=\"application/pdf\"/>\n      </metadata>\n    </info>\n  </bookmark>\n",
            href(dir, n)
        );
    }
    text.push_str("</xbel>\n");
    text
}

/// The md5 of `text`, in hex, by coreutils' `md5sum`: the thumbnail's file name (the daemon has its own).
fn md5_hex(text: &str) -> String {
    let mut child = std::process::Command::new("md5sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("md5sum");
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap().split_whitespace().next().unwrap().to_string()
}

/// A 256 px RGBA PNG stamped `Thumb::MTime` `mtime`, a gradient (not a flat colour: a flat one
/// would deflate to nothing and decode cheaper than a real thumbnail).
fn thumbnail(mtime: i64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 256, 256);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.add_text_chunk("Thumb::MTime".into(), mtime.to_string()).unwrap();
    let mut writer = encoder.write_header().unwrap();
    let pixels: Vec<u8> = (0..256u32 * 256).flat_map(|i| [(i % 256) as u8, (i / 256) as u8, ((i * 7) % 251) as u8, 255]).collect();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    out
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

/// Everything the recent files need, under `runtime` and before the daemon starts.
pub(super) fn write_fixtures(runtime: &Path) {
    let docs = runtime.join("Documents");
    std::fs::create_dir_all(&docs).unwrap();
    for n in 1..=ENTRIES {
        std::fs::write(docs.join(format!("report-{n}.pdf")), "").unwrap();
    }
    std::fs::create_dir_all(runtime.join("data")).unwrap();
    std::fs::write(runtime.join("data/recently-used.xbel"), xbel(&docs)).unwrap();
    let mtime = std::os::unix::fs::MetadataExt::mtime(&std::fs::metadata(docs.join(format!("report-{PREVIEWED}.pdf"))).unwrap());
    let thumbs = runtime.join(".cache/thumbnails/large");
    std::fs::create_dir_all(&thumbs).unwrap();
    std::fs::write(thumbs.join(format!("{}.png", md5_hex(&href(&docs, PREVIEWED)))), thumbnail(mtime)).unwrap();
    let bin = runtime.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    script(&bin.join("gdbus"), &format!("echo gdbus >> '{}'\nexit 1", runtime.join("opened.log").display()));
    script(&bin.join("xdg-open"), &format!("echo xdg-open >> '{}'\nexit 0", runtime.join("opened.log").display()));
}

/// The lines of the stubs' record.
fn opened(runtime: &Path) -> Vec<String> {
    std::fs::read_to_string(runtime.join("opened.log")).unwrap_or_default().lines().map(String::from).collect()
}

/// `~report` typed in a box, then closed: the cost of the rows over the closed daemon, and nothing
/// kept after (one warm-up cycle first, as for the calculator).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_files_pss_open_and_closed() {
    typed_box_pss_with(
        "files-cost",
        "recent files",
        &Request::Toggle,
        "~report",
        None,
        // The open bound, 3072 KB: owner's figure, 2026-12-16, measured ~2.5 MB locally.
        &BoxBounds { warm_up: None, open: OpenBound::Total(3072), again: 256 },
        true,
    );
}

/// `~report-1` typed, Ctrl+Space (the preview of a thumbnailed file), then Escape twice (the preview,
/// then the box). The loader thread is sampled from the test while the preview loads: it must be
/// gone again at rest, and the PSS closed again must not keep the 256 KB pixels.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn launcher_preview_pss_open_and_closed() {
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("preview-cost");
    let (sway, _hypr, d) = start_launcher_with("preview-cost", &bus, None, &many_apps(), None, true);
    std::thread::sleep(Duration::from_secs(3));
    let (cold, threads) = (d.pss_kb(), d.threads());
    let keys = [
        "-s",
        "300",
        "~report-1",
        "-s",
        "500",
        "-M",
        "ctrl",
        "-k",
        "space",
        "-m",
        "ctrl",
        "-s",
        "3000",
        "-k",
        "Escape",
        "-s",
        "300",
        "-k",
        "Escape",
    ];
    // Two cycles: the first warms the code, the fonts and the glyphs; the second is the measure.
    let mut figures = Vec::new();
    for n in 1..=2 {
        let before = d.pss_kb();
        assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
        assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
        let typing = wtype_spawn(&sway, &keys);
        let (mut peak, t) = (d.threads(), Instant::now());
        while t.elapsed() < Duration::from_millis(1800) {
            peak = peak.max(d.threads());
            std::thread::sleep(Duration::from_millis(2));
        }
        let open = d.pss_kb();
        assert_eq!(d.count("launcher closed ("), n - 1, "closed before the open reading: {:?}", d.log());
        assert!(typing.wait().unwrap().success());
        assert!(d.wait_for_count("launcher closed (escape)", n, DELAY), "{:?}", d.log());
        std::thread::sleep(Duration::from_secs(2));
        figures.push((before, open, peak, d.pss_kb(), d.threads()));
    }
    // The thumbnail's 256 KB of pixels must not stay behind when the box closes while it loads, or when
    // the selection leaves it: 10 cycles of each, anonymous memory read before and after.
    let anon = d.anon_kb();
    let leaving: [&[&str]; 2] = [
        &["-s", "300", "~report-1", "-s", "300", "-M", "ctrl", "-k", "space", "-m", "ctrl", "-k", "Escape", "-s", "100", "-k", "Escape"],
        &[
            "-s",
            "300",
            "~report-1",
            "-s",
            "300",
            "-M",
            "ctrl",
            "-k",
            "space",
            "-m",
            "ctrl",
            "-s",
            "600",
            "-k",
            "Down",
            "-s",
            "300",
            "-k",
            "Escape",
            "-s",
            "200",
            "-k",
            "Escape",
        ],
    ];
    let mut n = 2;
    for _ in 0..10 {
        for keys in leaving {
            n += 1;
            assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
            assert!(d.wait_for_count("launcher shown on", n, DELAY), "{:?}", d.log());
            assert!(wtype(&sway, keys).success());
            assert!(d.wait_for_count("launcher closed (", n, DELAY), "{:?}", d.log());
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    std::thread::sleep(Duration::from_secs(2));
    let (anon_end, rest_end) = (d.anon_kb(), d.threads());
    eprintln!(
        "preview anonymous memory (KB): {anon} before 20 closes during a load or after leaving the thumbnail, {anon_end} after; threads {rest_end}"
    );
    assert!(anon_end <= anon + 512, "anonymous memory grew {anon} -> {anon_end} KB over 20 previews left early");
    assert_eq!(rest_end, threads, "the loader thread outlived a preview left early");
    let [(closed1, open1, peak1, _, _), (closed2, open2, peak2, again, rest)] = figures[..] else { unreachable!() };
    eprintln!(
        "preview PSS (KB): cold {cold}, first open {open1} over {closed1}, second open {open2} over {closed2} (+{}), closed again {again}; threads at start {threads}, peak sampled {peak1}/{peak2}, at rest after {rest}",
        open2.saturating_sub(closed2)
    );
    assert_eq!(rest, threads, "the loader thread outlived the preview");
    // 4096 KB: owner's figure, 2026-12-16, measured ~2.5 MB locally.
    assert!(open2.saturating_sub(closed2) <= 4096, "preview open costs more than 4 MB — report, never raise");
    assert!(again <= closed2 + 256, "closed again {again} KB vs {closed2} KB before: more than 256 KB kept");
}

/// File opens, an Open folder (`gdbus` exits 1: the fallback opens the parent) and a preview, each in
/// its own box, then 5 s of rest: the loop-thread wake-ups stay at 0 and no thread is left.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn at_rest_no_wakeups_after_launcher_files() {
    const REST: Duration = Duration::from_secs(5);
    require_release(cfg!(debug_assertions));
    let bus = PrivateBus::start("files-rest");
    let (sway, _hypr, d) = start_launcher_with("files-rest", &bus, Some(AT_REST_NO_RESOURCES), &[], None, true);
    std::thread::sleep(Duration::from_secs(2));
    let threads = d.threads();
    let boxes: [&[&str]; 4] = [
        &["-s", "300", "~report-1", "-s", "300", "-k", "Return"],
        &["-s", "300", "~report-2", "-s", "300", "-k", "Return"],
        &["-s", "300", "~report-1", "-s", "300", "-M", "ctrl", "-k", "Return", "-m", "ctrl"],
        &[
            "-s",
            "300",
            "~report-1",
            "-s",
            "500",
            "-M",
            "ctrl",
            "-k",
            "space",
            "-m",
            "ctrl",
            "-s",
            "1500",
            "-k",
            "Escape",
            "-s",
            "300",
            "-k",
            "Escape",
        ],
    ];
    for (n, keys) in boxes.iter().enumerate() {
        assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
        assert!(d.wait_for_count("launcher shown on", n + 1, DELAY), "{:?}", d.log());
        assert!(wtype(&sway, keys).success());
        assert!(d.wait_for_count("launcher closed (", n + 1, DELAY), "{:?}", d.log());
        std::thread::sleep(Duration::from_millis(500)); // past the debounce of the next open
    }
    // Two opens, then the folder: gdbus failed, the parent opened by the fallback.
    let record = opened(&sway.runtime);
    assert_eq!(record.iter().filter(|l| *l == "xdg-open").count(), 3, "two opens and the fallback: {record:?}");
    assert_eq!(record.iter().filter(|l| *l == "gdbus").count(), 1, "{record:?}");
    // Past the key repeat's one firing, the scan and loader threads.
    std::thread::sleep(Duration::from_secs(3));
    away_from_the_minute(REST);
    let (main_before, ticks) = (d.main_thread_wakeups(), d.cpu_ticks());
    std::thread::sleep(REST);
    assert_no_spin(d.cpu_ticks() - ticks, REST, "after the recent files' use");
    let main_delta = d.main_thread_wakeups().saturating_sub(main_before);
    eprintln!("loop-thread wake-ups at rest after the recent files (5 s): {main_delta}; threads {} -> {}", threads, d.threads());
    assert_eq!(main_delta, 0, "{main_delta} loop-thread wake-ups in 5 s after the recent files");
    assert_eq!(d.threads(), threads, "a thread outlived the files' work");
}
