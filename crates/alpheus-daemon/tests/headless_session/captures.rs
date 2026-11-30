//! Screenshots, recordings, the area selector and the colour picker.

use super::*;

const SELECTOR_SHOWN: &str = "capture: selector shown";

fn selector_daemon(name: &str) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    // The pointer exists on the seat before the surface does.
    sway.hover(50, 50);
    (sway, d)
}

/// Sends the verb and waits for the selector's surface to be drawn.
fn open_selector(sway: &Sway, d: &Daemon, nth: usize) {
    assert_eq!(script(sway, &["--capture", "select"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for_count(SELECTOR_SHOWN, nth, DELAY), "{:?}", d.log());
    // A motion over the new surface, so the pointer has entered it.
    sway.hover(60, 60);
}

/// Dragging with the left button selects, and the release closes the selector with an area.
#[test]
#[ignore = "headless sway (nix develop)"]
fn area_capture_by_drag_selects_the_area() {
    let (sway, d) = selector_daemon("select-drag");
    open_selector(&sway, &d, 1);
    sway.drag((100, 100), (300, 250), false);
    assert!(d.wait_for("capture: selector closed (done)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("capture: area selected", DELAY), "{:?}", d.log());
    assert_eq!(d.count("capture: nothing selected"), 0, "{:?}", d.log());
}

/// A click without a drag, and a click of the right button, select nothing.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_click_without_a_drag_and_a_right_click_cancel() {
    let (sway, d) = selector_daemon("select-click");
    open_selector(&sway, &d, 1);
    sway.hover(100, 100);
    sway.command("seat - cursor press button1");
    sway.command("seat - cursor release button1");
    assert!(d.wait_for("capture: selector closed (cancelled)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("capture: nothing selected", DELAY), "{:?}", d.log());
    open_selector(&sway, &d, 2);
    sway.hover(120, 120);
    sway.click(120, 120, "button3");
    assert!(d.wait_for_count("capture: selector closed (cancelled)", 2, DELAY), "{:?}", d.log());
    assert_eq!(d.count("capture: area selected"), 0, "{:?}", d.log());
}

/// Escape cancels with nothing selected, and the clipboard is left as it was.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn esc_cancels_silently_and_leaves_the_clipboard() {
    let (sway, d) = selector_daemon("select-esc");
    let _selection = wl_copy(&sway, "kept text 31", None, false);
    let t = Instant::now();
    while wl_paste(&sway).as_deref() != Some("kept text 31") {
        assert!(t.elapsed() < DELAY, "the clipboard never held the text");
        thread::sleep(Duration::from_millis(20));
    }
    open_selector(&sway, &d, 1);
    sway.drag((100, 100), (220, 180), true);
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("capture: selector closed (cancelled)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("capture: nothing selected", DELAY), "{:?}", d.log());
    sway.release_drag();
    assert_eq!(wl_paste(&sway).as_deref(), Some("kept text 31"), "a cancel never touches the clipboard: {:?}", d.log());
}

/// Enter confirms the rectangle while the button is still down.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn enter_confirms_the_rectangle_being_dragged() {
    let (sway, d) = selector_daemon("select-enter");
    open_selector(&sway, &d, 1);
    // One continuous wtype: its keyboard leaving would close the selector as `focus lost`.
    let keys = wtype_spawn(&sway, &["-s", "1800", "-k", "Return"]);
    sway.drag((100, 100), (260, 200), true);
    assert!(d.wait_for("capture: selector closed (done)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("capture: area selected", DELAY), "{:?}", d.log());
    sway.release_drag();
    assert!(keys.wait().unwrap().success());
}

/// The verb a second time cancels the open selector; the launcher and the pad give way to it, and
/// it to them: one box at a time.
#[test]
#[ignore = "headless sway (nix develop)"]
fn the_selector_is_one_box_at_a_time() {
    let (sway, d) = selector_daemon("select-exclusive");
    open_selector(&sway, &d, 1);
    assert_eq!(script(&sway, &["--capture", "select"], "").join().unwrap().0, 0);
    assert!(d.wait_for("capture: selector closed (cancelled)", DELAY), "{:?}", d.log());
    // The pad replaces an open selector.
    open_selector(&sway, &d, 2);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for("capture: selector closed (replaced)", DELAY), "{:?}", d.log());
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    // The selector replaces an open launcher box: its dmenu client is cancelled.
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(script(&sway, &["--notes"], "").join().unwrap().0, 0);
    assert!(d.wait_for("notes closed (toggle)", DELAY), "{:?}", d.log());
    let menu = script(&sway, &["--dmenu"], "a\nb\n");
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert_eq!(script(&sway, &["--capture", "select"], "").join().unwrap().0, 0);
    assert_eq!(menu.join().unwrap().0, 1, "the dmenu client is cancelled");
    assert!(d.wait_for("launcher closed (replaced)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count(SELECTOR_SHOWN, 3, DELAY), "{:?}", d.log());
}

// The captures end to end, on the Sway backend and the harness's own sway only: `--capture full`
// copies the output through a fake `copy` that records its standard input, `area-save` writes the
// area into a temporary `[captures] dir`. The output's background is a known colour, so a pixel of
// the PNG says whether the selector's dim was in it. Nothing here touches a real clipboard.

/// The background the harness's output is painted with, and what a capture of it must hold.
const CAPTURE_BG: [u8; 4] = [0x33, 0x66, 0x99, 0xFF];

/// A daemon on the harness's sway with the `copy` of launcher.toml being a fake that records its
/// standard input (`fake-copy`), the captures' folder `<runtime>/shots`, and the notifications module
/// when `bus` is given. Returns the sway, the daemon and the folder.
fn capture_session(name: &str, bus: Option<&PrivateBus>) -> (Sway, Daemon, PathBuf) {
    capture_session_with(name, bus, false, "", |_| {})
}

/// `capture_session`, with the `privacy` module when `privacy`, `captures` (lines of `[captures]`) in
/// bar.toml, and `before` run once sway is up, before the daemon starts (to write the fake tools).
fn capture_session_with(
    name: &str,
    bus: Option<&PrivateBus>,
    privacy: bool,
    captures: &str,
    before: impl FnOnce(&Sway),
) -> (Sway, Daemon, PathBuf) {
    let sway = Sway::start(name, 1);
    sway.command("output * bg #336699 solid_color");
    fake_stdin_recorder(&sway, "fake-copy");
    before(&sway);
    let shots = sway.runtime.join("shots");
    let modules = if privacy { "\"notifications\", \"clock\", \"privacy\"" } else { "\"notifications\", \"clock\"" };
    let bar = format!("modules = [{modules}]\n[captures]\ndir = \"{}\"\n{captures}", shots.display());
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(&bar),
            launcher_toml: Some("copy = [\"fake-copy\"]\n"),
            session_bus: bus.map(|b| b.address.as_str()),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    ready(&d);
    // The background is drawn before the first capture, as in the screencopy tests.
    thread::sleep(Duration::from_millis(300));
    sway.hover(50, 50);
    (sway, d, shots)
}

/// `png` decoded to (width, height, RGBA rows).
fn decode_png(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().expect("a PNG");
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).expect("a PNG frame");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// The pixel (x, y) of an RGBA image `width` wide.
fn rgba_at(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

/// The one file of `dir`, once it is there.
fn the_one_file(dir: &Path) -> PathBuf {
    let t = Instant::now();
    loop {
        let files: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default();
        if let [only] = files.as_slice() {
            return only.clone();
        }
        assert!(t.elapsed() < DELAY, "{} never held exactly one file: {files:?}", dir.display());
        thread::sleep(Duration::from_millis(20));
    }
}

/// Sends `--capture <verb>` and waits for the selector to be drawn, the pointer over it.
fn open_capture_selector(sway: &Sway, d: &Daemon, verb: &str, nth: usize) {
    assert_eq!(script(sway, &["--capture", verb], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for_count(SELECTOR_SHOWN, nth, DELAY), "{:?}", d.log());
    sway.hover(60, 60);
}

/// The whole output is captured and copied: a PNG of the output's size, the background colour in it.
#[test]
#[ignore = "headless sway (nix develop)"]
fn capture_full_writes_a_png_of_the_output() {
    let (sway, d, _shots) = capture_session("capture-full-png", None);
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for("capture: copied", DELAY), "{:?}", d.log());
    let t = Instant::now();
    while recorded_stdin(&sway, "fake-copy").is_empty() {
        assert!(t.elapsed() < DELAY, "the copy command never read the image");
        thread::sleep(Duration::from_millis(20));
    }
    let (w, h, rgba) = decode_png(&recorded_stdin(&sway, "fake-copy"));
    assert_eq!((w, h), OUTPUT_SIZE, "the output's own size");
    // The bar covers the top rows: the middle and the bottom corner are the background.
    assert_eq!(rgba_at(&rgba, w, w / 2, h / 2), CAPTURE_BG);
    assert_eq!(rgba_at(&rgba, w, w - 1, h - 1), CAPTURE_BG);
    // The daemon's private file is gone once the copy took it.
    let left: Vec<_> = std::fs::read_dir(sway.runtime.join("alpheus")).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
    assert!(left.iter().all(|n| !n.to_string_lossy().contains("capture.png")), "{left:?}");
}

/// A whole-screen capture is copied once, through the configured command, and says so: one notice
/// bubble, never "not serving".
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn capture_full_copies_and_notifies() {
    let bus = PrivateBus::start("capture-full-notify");
    let (sway, d, _shots) = capture_session("capture-full-notify", Some(&bus));
    wait_for_the_server(&bus);
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for("capture: copied", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "the success notice: {:?}", d.log());
    assert_eq!(recorded(&sway, "fake-copy").len(), 1, "the copy command ran once");
    let png = recorded_stdin(&sway, "fake-copy");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "a PNG on its standard input");
    assert_eq!(d.count("capture: no notification"), 0, "{:?}", d.log());
    assert_eq!(d.count("capture: failed") + d.count("capture: copy failed"), 0, "{:?}", d.log());
}

/// The area is saved under the dated name in the configured folder, holds exactly the background:
/// the selector's dim is not in it (the frame is asked once the compositor has dealt with the
/// selector's removal), nor its border.
#[test]
#[ignore = "headless sway (nix develop)"]
fn an_area_capture_has_no_dim_tint() {
    let (sway, d, shots) = capture_session("capture-area-dim", None);
    open_capture_selector(&sway, &d, "area-save", 1);
    sway.drag((100, 100), (500, 400), false);
    assert!(d.wait_for("capture: saved", DELAY), "{:?}", d.log());
    let file = the_one_file(&shots);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    assert!(
        name.len() == 19 && name.ends_with(".png") && digits(&name[..8]) && &name[8..9] == "-" && digits(&name[9..15]),
        "a dated name: {name}"
    );
    let (w, h, rgba) = decode_png(&std::fs::read(&file).unwrap());
    assert_eq!((w, h), (400, 300), "the selected area");
    for (x, y) in [(0, 0), (399, 0), (0, 299), (399, 299), (200, 150), (10, 290)] {
        assert_eq!(rgba_at(&rgba, w, x, y), CAPTURE_BG, "({x}, {y}) is the output's own colour, not dimmed");
    }
    assert!(rgba.as_chunks::<4>().0.iter().all(|p| *p == CAPTURE_BG), "every pixel of the area is the background");
    // A save copies nothing.
    assert!(recorded(&sway, "fake-copy").is_empty(), "{:?}", d.log());
}

/// A cancelled selection is silent: nothing is copied, nothing saved, no notice, the clipboard is as
/// it was.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_cancelled_capture_is_silent_and_copies_nothing() {
    let bus = PrivateBus::start("capture-cancel");
    let (sway, d, shots) = capture_session("capture-cancel", Some(&bus));
    wait_for_the_server(&bus);
    open_capture_selector(&sway, &d, "area", 1);
    sway.click(120, 120, "button3");
    assert!(d.wait_for("capture: cancelled", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert!(recorded(&sway, "fake-copy").is_empty(), "no copy: {:?}", d.log());
    assert!(!shots.exists(), "no save");
    assert_eq!(d.count("bubbles shown"), 0, "no notice: {:?}", d.log());
    assert_eq!(d.count("capture: copied"), 0, "{:?}", d.log());
}

/// One capture at a time: a verb sent while the selector is open is ignored with a log word, and the
/// capture still finishes as asked.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_second_capture_while_one_runs_is_ignored() {
    let (sway, d, _shots) = capture_session("capture-busy", None);
    open_capture_selector(&sway, &d, "area", 1);
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap().0, 0, "ignored, not an error");
    assert_eq!(script(&sway, &["--capture", "area-save"], "").join().unwrap().0, 0);
    // The debug selector is not toggled under a capture's selector either.
    assert_eq!(script(&sway, &["--capture", "select"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count("capture: busy", 3, DELAY), "{:?}", d.log());
    assert_eq!(d.count(SELECTOR_SHOWN), 1, "no second selector: {:?}", d.log());
    sway.drag((100, 100), (300, 250), false);
    assert!(d.wait_for("capture: copied", DELAY), "the first capture goes on as asked: {:?}", d.log());
    assert_eq!(d.count("capture: copied"), 1, "{:?}", d.log());
    // Free again: the next one runs.
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count("capture: copied", 2, DELAY), "{:?}", d.log());
}

/// A tool set to `[]` refuses its verbs with a fixed message and exit 2, and `stop` with nothing
/// recording does too; nothing starts.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_capture_tool_set_to_nothing_and_a_stop_with_nothing_recording_exit_2() {
    let (sway, d, _shots) = capture_session_with("capture-notool", None, false, "annotate = []\nocr = []\nrecord = []\n", |_| {});
    for verb in ["annotate", "ocr", "record", "record-area"] {
        let (code, out, err) = script(&sway, &["--capture", verb], "").join().unwrap();
        assert_eq!((code, out.as_str()), (2, ""), "{verb}");
        assert!(err.contains("no tool configured"), "{verb}: {err}");
    }
    let (code, _, err) = script(&sway, &["--capture", "stop"], "").join().unwrap();
    assert_eq!(code, 2);
    assert!(err.contains("no recording is running"), "{err}");
    assert_eq!(d.count("capture: busy") + d.count("capture: selector shown"), 0, "{:?}", d.log());
}

/// A fake external tool `<runtime>/bin/<name>`: records its arguments to `<runtime>/calls-<name>`,
/// then runs `body` (sh). Never a real tool: the daemon's PATH is the runtime's `bin` and coreutils.
fn fake_capture_tool(sway: &Sway, name: &str, body: &str) {
    let bin = sway.runtime.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let calls = sway.runtime.join(format!("calls-{name}"));
    let script = format!(
        "#!/bin/sh\n# Fake {name} of the capture tests: records its arguments, then plays the tool.\nprintf '%s\\n' \"{name} $*\" >> '{}'\n{body}\n",
        calls.display()
    );
    let path = bin.join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The names in the daemon's private folder.
fn private_files(sway: &Sway) -> Vec<String> {
    std::fs::read_dir(sway.runtime.join("alpheus"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// An annotation: the selected area goes to the tool as a private PNG (`{file}`), the tool writes its
/// result to `{out}` (here a copy of what it got), and alpheus copies that image through `copy` and
/// says so; the private files are gone afterwards.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn annotate_copies_what_the_tool_wrote() {
    let bus = PrivateBus::start("capture-annotate");
    let tool = "annotate = [\"fake-annotate\", \"--in\", \"{file}\", \"--out\", \"{out}\"]\n";
    let (sway, d, shots) = capture_session_with("capture-annotate", Some(&bus), false, tool, |sway| {
        fake_capture_tool(sway, "fake-annotate", "cp \"$2\" \"$4\"");
    });
    wait_for_the_server(&bus);
    open_capture_selector(&sway, &d, "annotate", 1);
    sway.drag((100, 100), (500, 400), false);
    assert!(d.wait_for("capture: annotated image copied", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "the notice: {:?}", d.log());
    let calls = recorded(&sway, "fake-annotate");
    let private = sway.runtime.join("alpheus");
    assert_eq!(calls.len(), 1, "{calls:?}");
    let input = private.join("capture-1.png");
    let output = private.join("capture-1-out.png");
    assert_eq!(calls[0], format!("fake-annotate --in {} --out {}", input.display(), output.display()));
    assert_eq!(recorded(&sway, "fake-copy"), ["fake-copy "], "the custom copy, as written");
    let (w, h, rgba) = decode_png(&recorded_stdin(&sway, "fake-copy"));
    assert_eq!((w, h), (400, 300), "the tool's image: the selected area");
    assert!(rgba.as_chunks::<4>().0.iter().all(|p| *p == CAPTURE_BG));
    assert!(private_files(&sway).iter().all(|n| !n.starts_with("capture")), "{:?}", private_files(&sway));
    assert!(!shots.exists(), "nothing saved");
    assert!(d.log().iter().all(|l| !l.contains("capture-1")), "no path in the log: {:?}", d.log());
}

/// A text recognition: the tool's standard output, trimmed, is copied as text; the text is never in
/// the log. A tool that prints nothing is a silent cancel, and one that fails is critical; neither
/// copies.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn ocr_copies_the_text_the_tool_printed() {
    let bus = PrivateBus::start("capture-ocr");
    let tool = "ocr = [\"fake-ocr\", \"{file}\"]\n";
    let (sway, d, _shots) = capture_session_with("capture-ocr", Some(&bus), false, tool, |sway| {
        // The first run prints a text, the second nothing, the third fails.
        let count = sway.runtime.join("ocr-runs");
        fake_capture_tool(
            sway,
            "fake-ocr",
            &format!(
                "n=$(cat '{0}' 2>/dev/null || echo 0); n=$((n + 1)); echo $n > '{0}'\ncase $n in 1) printf '  Hello from the area\\n' ;; 2) ;; *) exit 3 ;; esac",
                count.display()
            ),
        );
    });
    wait_for_the_server(&bus);
    open_capture_selector(&sway, &d, "ocr", 1);
    sway.drag((100, 100), (500, 400), false);
    assert!(d.wait_for("capture: text copied", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "{:?}", d.log());
    assert_eq!(recorded_stdin(&sway, "fake-copy"), b"Hello from the area", "trimmed, as text");
    assert_eq!(recorded(&sway, "fake-ocr")[0], format!("fake-ocr {}", sway.runtime.join("alpheus/capture-1.png").display()));
    open_capture_selector(&sway, &d, "ocr", 2);
    sway.drag((100, 100), (500, 400), false);
    assert!(d.wait_for("capture: cancelled", DELAY), "{:?}", d.log());
    open_capture_selector(&sway, &d, "ocr", 3);
    sway.drag((100, 100), (500, 400), false);
    assert!(d.wait_for("capture: tool failed", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 2", DELAY), "the failure's critical notice: {:?}", d.log());
    assert_eq!(recorded(&sway, "fake-copy").len(), 1, "only the text was copied: {:?}", d.log());
    assert!(private_files(&sway).iter().all(|n| !n.starts_with("capture") && n != "ocr.txt"), "{:?}", private_files(&sway));
    assert!(d.log().iter().all(|l| !l.contains("Hello")), "the text is never logged: {:?}", d.log());
}

/// The fake recorder: writes its pid next to its calls, records until SIGINT, then writes the file
/// given after `-f` and exits 0, as wf-recorder finishes its file.
const FAKE_RECORD: &str = "out=''; prev=''\nfor a in \"$@\"; do [ \"$prev\" = -f ] && out=$a; prev=$a; done\n\
trap 'printf frames > \"$out\"; exit 0' INT\necho $$ > \"$0.pid\"\nwhile :; do sleep 0.1; done";

/// A recording of the screen: the recorder gets the whole output's geometry and a dated file in the
/// videos folder; `stop` interrupts it, and once it finished its file the notice says it is saved,
/// naming the file (the log never does). One recording at a time; a second stop has nothing to stop.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn record_then_stop_notifies_saved() {
    let bus = PrivateBus::start("capture-record");
    let tool = "record = [\"fake-record\", \"-g\", \"{geometry}\", \"-f\", \"{out}\"]\n";
    let (sway, d, _shots) = capture_session_with("capture-record", Some(&bus), false, tool, |sway| {
        fake_capture_tool(sway, "fake-record", FAKE_RECORD);
    });
    wait_for_the_server(&bus);
    assert_eq!(script(&sway, &["--capture", "record"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for("capture: recording started", DELAY), "{:?}", d.log());
    let calls = recorded(&sway, "fake-record");
    let videos = sway.runtime.join("Videos");
    let (w, h) = OUTPUT_SIZE;
    let prefix = format!("fake-record -g 0,0 {w}x{h} -f {}/screenrecord-", videos.display());
    assert!(calls.len() == 1 && calls[0].starts_with(&prefix) && calls[0].ends_with(".mp4"), "{calls:?}");
    // One at a time: a second recording is ignored; a screenshot is not.
    assert_eq!(script(&sway, &["--capture", "record"], "").join().unwrap().0, 0);
    assert!(d.wait_for("capture: already recording", DELAY), "{:?}", d.log());
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap().0, 0);
    assert!(d.wait_for("capture: copied", DELAY), "a screenshot while it records: {:?}", d.log());
    assert_eq!(script(&sway, &["--capture", "stop"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for("capture: recording saved", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 2", DELAY), "the screenshot's and the recording's notices: {:?}", d.log());
    let file = the_one_file(&videos);
    assert_eq!(std::fs::read(&file).unwrap(), b"frames", "the recorder finished its file");
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(d.log().iter().all(|l| !l.contains(&name) && !l.contains("Videos")), "no file in the log: {:?}", d.log());
    let (code, _, err) = script(&sway, &["--capture", "stop"], "").join().unwrap();
    assert!(code == 2 && err.contains("no recording is running"), "{code} {err}");
    // An area recording gets the area, in the layout's logical pixels.
    open_capture_selector(&sway, &d, "record-area", 1);
    sway.drag((100, 100), (500, 400), false);
    assert!(d.wait_for_count("capture: recording started", 2, DELAY), "{:?}", d.log());
    assert!(recorded(&sway, "fake-record")[1].starts_with("fake-record -g 100,100 400x300 -f "), "{:?}", recorded(&sway, "fake-record"));
    assert_eq!(script(&sway, &["--capture", "stop"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count("capture: recording saved", 2, DELAY), "{:?}", d.log());
    assert_eq!(std::fs::read_dir(&videos).unwrap().count(), 2, "a second file, never over the first");
}

/// While alpheus records, the privacy module's screen glyph is lit in red; it goes once the recording
/// ends.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn recording_lights_the_privacy_screen_glyph_on_the_bar() {
    let tool = "[captures]\nrecord = [\"fake-record\", \"-g\", \"{geometry}\", \"-f\", \"{out}\"]\n";
    let (sway, _hypr, d) = privacy_daemon_before("capture-record-privacy", PRIVACY_REST_BAR, tool, &[privacy_red()], |sway| {
        fake_capture_tool(sway, "fake-record", FAKE_RECORD);
    });
    assert_eq!(launcher(&sway, &Request::Capture(CaptureVerb::Record)), Reply::Done);
    assert!(d.wait_for("capture: recording started", DELAY), "{:?}", d.log());
    wait_for_the_glyph(&sway, &d, privacy_red());
    let stopped = Instant::now();
    assert_eq!(launcher(&sway, &Request::Capture(CaptureVerb::Stop)), Reply::Done);
    assert!(d.wait_for("capture: recording saved", DELAY), "{:?}", d.log());
    assert!(glyph_gone_after(&sway, privacy_red(), stopped).is_some(), "the glyph goes with the recording: {:?}", d.log());
}

/// The daemon asked to stop while it records: the recorder gets SIGINT and finishes its file before
/// the daemon exits (well within its grace), and the recording ends as saved.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_recording_running_at_the_daemon_stop_is_finished() {
    let tool = "record = [\"fake-record\", \"-g\", \"{geometry}\", \"-f\", \"{out}\"]\n";
    let (sway, mut d, _shots) = capture_session_with("capture-record-stop", None, false, tool, |sway| {
        fake_capture_tool(sway, "fake-record", FAKE_RECORD);
    });
    assert_eq!(script(&sway, &["--capture", "record"], "").join().unwrap().0, 0);
    assert!(d.wait_for("capture: recording started", DELAY), "{:?}", d.log());
    let pid: i32 = {
        let pid_file = sway.runtime.join("bin/fake-record.pid");
        let t = Instant::now();
        loop {
            if let Some(p) = std::fs::read_to_string(&pid_file).ok().and_then(|s| s.trim().parse().ok()) {
                break p;
            }
            assert!(t.elapsed() < DELAY, "the recorder never wrote its pid");
            thread::sleep(Duration::from_millis(20));
        }
    };
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_secs(5)), Some(0), "a clean stop: {:?}", d.log());
    let log = d.log();
    let saved = log.iter().position(|l| l.contains("capture: recording saved")).expect("the recording ended as saved");
    let down = log.iter().position(|l| l.contains("shutdown")).expect("then the shutdown");
    assert!(saved < down, "{log:?}");
    let file = the_one_file(&sway.runtime.join("Videos"));
    assert_eq!(std::fs::read(&file).unwrap(), b"frames", "the recorder finished its file");
    assert!(!Path::new(&format!("/proc/{pid}")).exists(), "the recorder is gone");
}

/// A daemon killed between writing the copy's private file and removing it leaves `capture.png`
/// (or the writer's `.capture.png.<pid>`) in `$XDG_RUNTIME_DIR/alpheus`: the next start clears
/// those, and leaves every other file of the folder alone.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_start_clears_the_capture_files_a_killed_daemon_left() {
    let sway = Sway::start("capture-stale", 1);
    let private = sway.runtime.join("alpheus");
    std::fs::create_dir_all(&private).unwrap();
    std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["capture.png", ".capture.png.4242", "kept.png"] {
        std::fs::write(private.join(name), b"stale").unwrap();
    }
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert!(!private.join("capture.png").exists(), "{:?}", d.log());
    assert!(!private.join(".capture.png.4242").exists());
    assert!(private.join("kept.png").exists(), "only the capture's own files are cleared");
}

/// An area capture asked while the debug selector is open replaces it: the debug selector's close
/// is not the capture's answer, so the new selector's drag is captured and copied.
#[test]
#[ignore = "headless sway (nix develop)"]
fn an_area_capture_replaces_the_debug_selector_and_still_copies() {
    let (sway, d, _shots) = capture_session("capture-over-debug", None);
    open_capture_selector(&sway, &d, "select", 1);
    open_capture_selector(&sway, &d, "area", 2);
    assert!(d.wait_for("capture: selector closed (replaced)", DELAY), "{:?}", d.log());
    sway.drag((100, 100), (300, 250), false);
    assert!(d.wait_for("capture: copied", DELAY), "the capture's own selector answers: {:?}", d.log());
    assert_eq!(d.count("capture: cancelled"), 0, "{:?}", d.log());
}

const PICKER_SHOWN: &str = "capture: picker shown";

/// Sends `--capture pick` and waits for the picker to be drawn over the frozen output.
fn open_picker(sway: &Sway, d: &Daemon, nth: usize) {
    assert_eq!(script(sway, &["--capture", "pick"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for_count(PICKER_SHOWN, nth, DELAY), "{:?}", d.log());
}

/// The colour picker copies the pixel under the pointer as `#RRGGBB`: the output's background is a
/// known colour, the copy command (a fake that records its standard input) gets that value as text,
/// with no image type, and one notice says it; no private file is left.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn colour_picker_copies_the_pixel_under_the_pointer() {
    let bus = PrivateBus::start("capture-pick");
    let (sway, d, shots) = capture_session("capture-pick", Some(&bus));
    wait_for_the_server(&bus);
    // A background with letters in its value, so the case of the hex is seen.
    let bg = [0x2B, 0x4C, 0x9E];
    sway.command("output * bg #2b4c9e solid_color");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(100, 600) == Some(bg)), "the new background: {:?}", d.log());
    open_picker(&sway, &d, 1);
    sway.hover(400, 300);
    // The frozen output shows, and the lens beside the pointer: past the 24 px gap, its centre cell
    // (cells of 10 px) holds the background, outlined in white since the background is dark.
    assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(100, 600) == Some(bg)), "the frame is shown: {:?}", d.log());
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| s.at(469, 369) == Some(bg) && s.at(464, 369) == Some([255, 255, 255])),
        "the lens: {:?}",
        d.log()
    );
    // The lens's and the swatch's frames are both 2 px, outside them: the lens's left edge at x 424,
    // the swatch's below it (from y 420), so x 422 is frame for both.
    let screen = sway.screenshot("HEADLESS-1").expect("a screenshot");
    let frame = screen.at(422, 360);
    assert_ne!(frame, Some(bg), "the lens's frame");
    assert_eq!(screen.at(422, 430), frame, "the swatch's frame, as wide as the lens's");
    assert_eq!(screen.at(421, 430), Some(bg), "and no wider");
    sway.click(400, 300, "button1");
    assert!(d.wait_for("capture: colour copied", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bubbles shown: 1", DELAY), "the notice: {:?}", d.log());
    assert_eq!(recorded(&sway, "fake-copy"), ["fake-copy "], "the copy command as written: no image type");
    assert_eq!(recorded_stdin(&sway, "fake-copy"), b"#2B4C9E", "the background's value, as text, in upper case");
    assert!(d.wait_for("capture: picker closed (picked)", DELAY), "{:?}", d.log());
    assert!(!shots.exists(), "a pick saves nothing");
    let left: Vec<_> = std::fs::read_dir(sway.runtime.join("alpheus")).into_iter().flatten().flatten().map(|e| e.file_name()).collect();
    assert!(left.iter().all(|n| !n.to_string_lossy().contains("pick.txt")), "{left:?}");
    assert_eq!(d.count("capture: failed") + d.count("capture: copy failed"), 0, "{:?}", d.log());
    // The value is the notice's alone: never in the log.
    assert!(d.log().iter().all(|l| !l.to_ascii_uppercase().contains("2B4C9E")), "{:?}", d.log());
}

/// Escape ends the picker with nothing picked: nothing is copied, no notice, and the slot is free
/// for the next capture.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn a_cancelled_pick_is_silent_and_copies_nothing() {
    let bus = PrivateBus::start("capture-pick-cancel");
    let (sway, d, _shots) = capture_session("capture-pick-cancel", Some(&bus));
    wait_for_the_server(&bus);
    open_picker(&sway, &d, 1);
    sway.hover(300, 300);
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("capture: cancelled", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert!(recorded(&sway, "fake-copy").is_empty(), "no copy: {:?}", d.log());
    assert_eq!(d.count("bubbles shown"), 0, "no notice: {:?}", d.log());
    // A right click cancels too, and one capture at a time holds while the picker is open.
    open_picker(&sway, &d, 2);
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap().0, 0, "ignored, not an error");
    assert!(d.wait_for("capture: busy", DELAY), "{:?}", d.log());
    sway.click(300, 300, "button3");
    assert!(d.wait_for_count("capture: cancelled", 2, DELAY), "{:?}", d.log());
    assert!(recorded(&sway, "fake-copy").is_empty(), "{:?}", d.log());
    // Free again.
    assert_eq!(script(&sway, &["--capture", "full"], "").join().unwrap().0, 0);
    assert!(d.wait_for("capture: copied", DELAY), "{:?}", d.log());
}

/// The picker's two buffers alternate: what the screen shows is the last committed one, so each
/// draw damages the lens it wipes in the buffer it draws into, the lens on screen now (drawn in the
/// other buffer) and the new one. With only the first and the last, the middle lens stayed on the
/// screen of a compositor that uploads only the damaged region of a buffer.
#[test]
#[ignore = "headless sway (nix develop)"]
fn the_picker_leaves_no_old_lens_on_the_screen() {
    let (sway, d, _shots) = capture_session("capture-pick-damage", None);
    open_picker(&sway, &d, 1);
    let bg = [0x33, 0x66, 0x99];
    let white = Some([255, 255, 255]);
    // The centre cell's white outline sits 24 + 40 px right and below the pointer.
    let mark = |(x, y): (u32, u32)| (x + 64, y + 69);
    let points = [(200, 200), (700, 200), (200, 450), (700, 450), (400, 300)];
    for p in points {
        sway.hover(p.0, p.1);
        let (mx, my) = mark(p);
        assert!(sway.wait_for_screen("HEADLESS-1", |s| s.at(mx, my) == white), "the lens at {p:?}: {:?}", d.log());
    }
    // Every lens but the last is gone from the screen.
    let screen = sway.screenshot("HEADLESS-1").expect("a screenshot");
    for p in &points[..points.len() - 1] {
        let (mx, my) = mark(*p);
        assert_eq!(screen.at(mx, my), Some(bg), "the lens at {p:?} is still on the screen");
    }
    // The seat has no keyboard until wtype's virtual one exists: a key sent at once can be gone
    // before the picker's wl_keyboard is bound (sway 1.9), so the 300 ms every wtype test waits.
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("capture: cancelled", DELAY), "{:?}", d.log());
}
