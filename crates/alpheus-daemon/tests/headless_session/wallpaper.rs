//! The wallpaper the daemon draws: a background layer surface per output, the colour under the
//! image, a pick or `--wallpaper next` painting it, and what the outputs do meanwhile (plugged,
//! unplugged, resized, scaled). The pixels are read through grim (the compositor's own
//! screencopy), at 25 % and 75 % of each output's width, 60 % of its height (below the bar).
//! Every `then` is a recorder (`fake-then`), never matugen.

use super::*;

/// The folder's fixtures, listed in this order: a split PNG, a one-colour JPEG, a text file.
pub(crate) const SPLIT: &str = "1-split.png";
pub(crate) const GREEN: &str = "2-green.jpg";
pub(crate) const BAD: &str = "3-bad.png";
/// `[wallpaper] color`, and the same as pixels.
pub(crate) const COLOR: &str = "#102030";
const COLOR_RGB: [u8; 3] = [0x10, 0x20, 0x30];
const LEFT: [u8; 3] = [0xc8, 0x3c, 0x1e];
const RIGHT: [u8; 3] = [0x1e, 0x64, 0xc8];
const GREEN_RGB: [u8; 3] = [0x30, 0xa0, 0x50];

/// A 64 x 32 PNG, its left half `LEFT` and its right half `RIGHT`.
pub(crate) fn split_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 64, 32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let row: Vec<u8> = (0..64).flat_map(|x| if x < 32 { LEFT } else { RIGHT }).collect();
    let data: Vec<u8> = (0..32).flat_map(|_| row.clone()).collect();
    e.write_header().unwrap().write_image_data(&data).unwrap();
    out
}

/// A 3840 x 2160 PNG, `RIGHT` on the left half and `LEFT` on the right (the split image mirrored,
/// so it differs from `SPLIT`). Flat colours: cheap to make and to encode, and a debug daemon still
/// takes a moment to decode and scale it, which is the time a plug or an unplug lands in.
fn big_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 3840, 2160);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let row: Vec<u8> = (0..3840).flat_map(|x| if x < 1920 { RIGHT } else { LEFT }).collect();
    let data = row.repeat(2160);
    e.write_header().unwrap().write_image_data(&data).unwrap();
    out
}

/// A 64 x 32 JPEG of the one colour `GREEN_RGB`.
pub(crate) fn green_jpeg() -> Vec<u8> {
    let data: Vec<u8> = (0..64 * 32).flat_map(|_| GREEN_RGB).collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 95).encode(&data, 64, 32, jpeg_encoder::ColorType::Rgb).unwrap();
    out
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 6)
}

/// The pixels at 25 % and 75 % across, 60 % down.
fn probes(s: &Ppm) -> Option<([u8; 3], [u8; 3])> {
    let y = s.height * 60 / 100;
    Some((s.at(s.width * 25 / 100, y)?, s.at(s.width * 75 / 100, y)?))
}

/// Waits until `output` shows `left` and `right` at the two probes.
fn shows(sway: &Sway, output: &str, left: [u8; 3], right: [u8; 3]) -> bool {
    sway.wait_for_screen(output, |s| probes(s).is_some_and(|(l, r)| near(l, left) && near(r, right)))
}

fn shows_split(sway: &Sway, output: &str) -> bool {
    shows(sway, output, LEFT, RIGHT)
}

fn shows_green(sway: &Sway, output: &str) -> bool {
    shows(sway, output, GREEN_RGB, GREEN_RGB)
}

fn shows_colour(sway: &Sway, output: &str) -> bool {
    shows(sway, output, COLOR_RGB, COLOR_RGB)
}

/// The probes now, for "nothing changed" checks.
fn now(sway: &Sway, output: &str) -> ([u8; 3], [u8; 3]) {
    probes(&sway.screenshot(output).expect("grim read the output")).expect("the probes are inside the output")
}

/// What the compositor sees at the probes of `output`, panicking with the daemon's log.
fn expect(ok: bool, what: &str, d: &Daemon) {
    assert!(ok, "{what}: {:?}", d.log());
}

/// A harness sway of `outputs` outputs (`before` shapes them: modes, scales), `remembered` saved in
/// the harness's own state directory, the daemon started with `[wallpaper]` on the fixtures folder,
/// `extra` keys and `then` the `fake-then` recorder.
fn start(name: &str, outputs: u32, remembered: Option<&str>, extra: &str, before: impl FnOnce(&Sway)) -> (Sway, FakeHyprland, Daemon) {
    let (sway, hypr) = compositor(name, outputs);
    before(&sway);
    fake_argv_recorder(&sway, "fake-then");
    let toml = wallpaper_setup(&sway, &format!("then = [\"fake-then\", \"{{file}}\"]\n{extra}"));
    if let Some(name) = remembered {
        alpheus_base::files::state_file::save_wallpaper(&sway.runtime.join("state/alpheus"), name).unwrap();
    }
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    (sway, hypr, d)
}

fn next(sway: &Sway) -> i32 {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = [OsString::from("--wallpaper"), OsString::from("next")];
    run(&args, &socket_path(&sway.runtime), &mut std::io::empty(), &mut out, &mut err)
}

/// The Wallpaper tool of the Tools box (the `n`th opening of the test), the file picked by its name.
fn pick(sway: &Sway, d: &Daemon, n: usize, stem: &str) {
    tools_open_and_type(sway, d, n, &["/wall", "-k", "Return", "-s", "800", stem, "-k", "Return"]);
}

fn remembered_name(sway: &Sway) -> Option<String> {
    std::fs::read_to_string(sway.runtime.join("state/alpheus/wallpaper")).ok().map(|t| t.trim().to_string())
}

fn thens(sway: &Sway) -> Vec<Vec<String>> {
    recorded_argv(sway, "fake-then")
}

fn file(sway: &Sway, name: &str) -> String {
    sway.runtime.join("walls").join(name).display().to_string()
}

/// No `alpheus-wallpaper` thread in the daemon the harness started (its own `/proc/<pid>/task`; the
/// name is `comm`'s 15 characters).
fn no_decode_thread(d: &Daemon) -> bool {
    d.thread_wakeups("alpheus-wallpap").is_none()
}

fn never_names(d: &Daemon) {
    let log = d.log();
    assert!(log.iter().all(|l| !l.contains("split") && !l.contains("green") && !l.contains("walls") && !l.contains(COLOR)), "{log:?}");
}

fn size_of(sway: &Sway, output: &str) -> (u32, u32) {
    let s = sway.screenshot(output).expect("grim read the output");
    (s.width, s.height)
}

/// Nothing remembered: every output shows the colour, and the surface does not move the bar's
/// reserved zone. Exclusive -1 is read where the `wings` bar is transparent, its right end, which
/// shows the colour only if the surface runs under the bar. The keyboard (`None`) is not
/// observable here: sway gives a background layer no keyboard focus whatever it asks.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn the_colour_shows_at_start() {
    let wings = |s: &Sway| {
        std::fs::create_dir_all(s.runtime.join("config/alpheus")).unwrap();
        std::fs::write(s.runtime.join("config/alpheus/theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nstyle = \"wings\"\n")
            .unwrap();
    };
    let (sway, _hypr, d) = start("wall-colour", 2, None, "", wings);
    for output in ["HEADLESS-1", "HEADLESS-2"] {
        expect(shows_colour(&sway, output), "the colour never showed", &d);
        let under_the_bar = |s: &Ppm| s.at(s.width - 20, MIDDLE).is_some_and(|p| near(p, COLOR_RGB));
        assert!(sway.wait_for_screen(output, under_the_bar), "the surface does not run under the bar: {:?}", d.log());
    }
    assert!(wait_until(|| sway.workspace_y().is_some_and(|y| y > 0 && y <= 40)), "the bar reserves its zone: {:?}", sway.workspace_y());
    assert_eq!(d.count("wallpaper: applied"), 0, "{:?}", d.log());
    assert!(thens(&sway).is_empty());
    assert!(no_decode_thread(&d));
}

/// `dir` empty: the feature is absent, nothing is drawn under the bar. Written in later, the first
/// `--wallpaper next` creates the surfaces: the colour and the first image.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn off_draws_nothing_and_enabling_it_later_creates_the_surfaces() {
    let (sway, _hypr) = compositor("wall-off", 1);
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(CLOCK_BAR),
            launcher_toml: Some("[wallpaper]\ndir = \"\"\ncolor = \"#102030\"\n"),
            ..DaemonOptions::default()
        },
    );
    ready(&d);
    thread::sleep(Duration::from_millis(500));
    assert!(!near(now(&sway, "HEADLESS-1").0, COLOR_RGB), "off: the colour is not drawn");
    assert_eq!(next(&sway), EXIT_ERROR, "off: next is refused: {:?}", d.log());
    let toml = wallpaper_setup(&sway, "");
    std::fs::write(sway.runtime.join("config/alpheus/launcher.toml"), toml).unwrap();
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    expect(shows_split(&sway, "HEADLESS-1"), "the first pick never drew", &d);
    assert!(wait_until(|| no_decode_thread(&d)), "the thread is gone");
}

/// A pick of the Tools box draws the image on two outputs of different sizes; `then` runs once with
/// the file, the name is saved, the log has `wallpaper: applied` and never a name.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn a_pick_draws_the_image_on_two_outputs_of_different_sizes() {
    let (sway, _hypr, d) = start("wall-pick", 2, None, "", |s| s.command("output HEADLESS-2 mode --custom 800x600"));
    assert_eq!(size_of(&sway, "HEADLESS-2"), (800, 600));
    pick(&sway, &d, 1, "split");
    for output in ["HEADLESS-1", "HEADLESS-2"] {
        expect(shows_split(&sway, output), "the image never showed", &d);
    }
    assert!(d.wait_for("wallpaper: applied", DELAY), "{:?}", d.log());
    assert!(wait_until(|| thens(&sway).len() == 1), "{:?}", d.log());
    assert_eq!(thens(&sway), [vec![file(&sway, SPLIT)]]);
    assert_eq!(remembered_name(&sway).as_deref(), Some(SPLIT));
    never_names(&d);
    assert!(wait_until(|| no_decode_thread(&d)), "no alpheus-wallpaper thread left after a set");
}

/// The remembered image at start, no `then`: on two outputs of different sizes (one frame each),
/// and on two of the same size (one frame for both).
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn the_remembered_image_at_start_on_outputs_of_different_and_equal_sizes() {
    let (sway, _hypr, d) = start("wall-start-two", 2, Some(SPLIT), "", |s| s.command("output HEADLESS-2 mode --custom 800x600"));
    for output in ["HEADLESS-1", "HEADLESS-2"] {
        expect(shows_split(&sway, output), "different sizes: the image never showed", &d);
    }
    thread::sleep(Duration::from_millis(300));
    assert!(thens(&sway).is_empty(), "then ran at start: {:?}", d.log());
    assert_eq!(d.count("wallpaper: applied"), 1, "{:?}", d.log());
    never_names(&d);
    assert!(wait_until(|| no_decode_thread(&d)));
    drop(d);
    let (sway, _hypr, d) = start("wall-start-equal", 2, Some(SPLIT), "", |_| {});
    for output in ["HEADLESS-1", "HEADLESS-2"] {
        expect(shows_split(&sway, output), "equal sizes: the image never showed", &d);
    }
    assert!(thens(&sway).is_empty());
}

/// A new output gets the colour then the image; one plugged right after a set of a 4K PNG was asked
/// (its decode and scaling in flight: a debug daemon takes a while on 3840 x 2160) ends with it too,
/// and an output unplugged right after the next set leaves the daemon standing and the others with
/// the image. `2-big.png` sorts between the split PNG and the green JPEG, so the first `next` from
/// the split reaches it and the second reaches the JPEG.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn hot_plugged_output_gets_the_wallpaper() {
    let (sway, _hypr, d) = start("wall-plug", 1, Some(SPLIT), "", |_| {});
    expect(shows_split(&sway, "HEADLESS-1"), "the first output", &d);
    sway.command("create_output");
    expect(shows_split(&sway, "HEADLESS-2"), "the new output never got the image", &d);
    std::fs::write(sway.runtime.join("walls/2-big.png"), big_png()).unwrap();
    // During a decode: the set asked, the plug straight after.
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    sway.command("create_output");
    for output in ["HEADLESS-1", "HEADLESS-2", "HEADLESS-3"] {
        expect(shows(&sway, output, RIGHT, LEFT), "after a plug during a set", &d);
    }
    // Unplugged straight after the next set (the small JPEG: it may already be done), then once settled.
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    sway.command("output HEADLESS-3 disable");
    expect(shows_green(&sway, "HEADLESS-1"), "the remaining output", &d);
    sway.command("output HEADLESS-2 disable");
    thread::sleep(Duration::from_millis(300));
    assert!(survives_now(&d), "{:?}", d.log());
    sway.command("output HEADLESS-2 enable");
    // The name is saved when the loop handles the decode thread's last mail, which can come after
    // the thread is gone: wait for the save itself.
    assert!(wait_until(|| remembered_name(&sway).as_deref() == Some(GREEN)), "{:?} {:?}", remembered_name(&sway), d.log());
    assert!(wait_until(|| no_decode_thread(&d)));
    for output in ["HEADLESS-1", "HEADLESS-2"] {
        expect(shows_green(&sway, output), "the outputs that remain show the last set", &d);
    }
}

fn survives_now(d: &Daemon) -> bool {
    std::fs::read_to_string(format!("/proc/{}/stat", d.pid())).is_ok_and(|s| !s.contains(") Z "))
}

/// A resolution change repaints the image at the new size; so does `output scale 2`: the
/// compositor then shows the colours edge to edge, no unpainted band. The buffer's own size is not
/// read here: this shows the result on screen, not the buffer.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_resolution_or_scale_change_redraws_it() {
    let (sway, _hypr, d) = start("wall-resize", 1, Some(SPLIT), "", |_| {});
    expect(shows_split(&sway, "HEADLESS-1"), "at start", &d);
    sway.command("output HEADLESS-1 mode --custom 1024x768");
    assert!(wait_until(|| size_of(&sway, "HEADLESS-1") == (1024, 768)));
    expect(shows_split(&sway, "HEADLESS-1"), "after a resolution change", &d);
    sway.command("output HEADLESS-1 scale 2");
    thread::sleep(Duration::from_millis(500));
    expect(shows_split(&sway, "HEADLESS-1"), "after scale 2", &d);
    let corner =
        |s: &Ppm| near(s.at(0, s.height - 1).unwrap_or_default(), LEFT) && near(s.at(s.width - 1, s.height - 1).unwrap_or_default(), RIGHT);
    assert!(sway.wait_for_screen("HEADLESS-1", corner), "the image covers the output at scale 2");
    assert!(wait_until(|| no_decode_thread(&d)));
}

/// A pick of `3-bad.png` (text): the screen, the state file and `then` stay as they were, one fixed
/// line says why, and the next pick still works.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn a_bad_file_leaves_the_old_wallpaper() {
    let (sway, _hypr, d) = start("wall-bad", 1, Some(SPLIT), "", |_| {});
    expect(shows_split(&sway, "HEADLESS-1"), "the remembered image", &d);
    let before = now(&sway, "HEADLESS-1");
    pick(&sway, &d, 1, "bad");
    assert!(d.wait_for("wallpaper: refused, not an image", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(now(&sway, "HEADLESS-1"), before, "the picture changed");
    assert_eq!(remembered_name(&sway).as_deref(), Some(SPLIT));
    assert!(thens(&sway).is_empty(), "then ran for a refused file: {:?}", d.log());
    assert_eq!(d.count("wallpaper: applied"), 1, "only the start applied: {:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("bad.png")), "{:?}", d.log());
    assert!(wait_until(|| no_decode_thread(&d)));
}

/// A file listed, then swapped for a FIFO before it is opened (the picker's box already shows it):
/// refused at once (`not a file`), the thread never blocks on it, the old image stays and the next
/// set goes through.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn a_fifo_swapped_in_after_the_listing_is_refused_and_the_next_set_goes_through() {
    let (sway, _hypr, d) = start("wall-fifo", 1, Some(SPLIT), "", |_| {});
    expect(shows_split(&sway, "HEADLESS-1"), "the remembered image", &d);
    let swapped = sway.runtime.join("walls/4-swap.png");
    std::fs::write(&swapped, split_png()).unwrap();
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // One wtype (a second one would be a new keyboard, and the box would lose its focus): the folder's
    // choices open at once, the swap lands in its 3 s pause, the name is typed after.
    let typing = wtype_spawn(&sway, &["-s", "300", "/wall", "-k", "Return", "-s", "3000", "swap", "-k", "Return"]);
    // 1.8 s into wtype's 3 s pause (300 ms of start, the folder's choices open): 1.2 s of margin each way.
    thread::sleep(Duration::from_millis(1800));
    std::fs::remove_file(&swapped).unwrap();
    assert!(Command::new("mkfifo").arg(&swapped).status().unwrap().success());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for("wallpaper: refused, not a file", DELAY), "{:?}", d.log());
    assert_eq!(remembered_name(&sway).as_deref(), Some(SPLIT));
    assert!(thens(&sway).is_empty());
    assert!(wait_until(|| no_decode_thread(&d)), "the thread never blocked on the FIFO");
    std::fs::remove_file(&swapped).unwrap();
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    expect(shows_green(&sway, "HEADLESS-1"), "the set after the FIFO", &d);
}

/// Two `next` one after the other: the daemon settles on one image (the second `next` resolves to
/// the green JPEG; the first to the same one or to the bad file, which is refused), `then` runs
/// only for it, the state file agrees and no thread is left. That the latest set wins over an
/// older one in flight is covered by `a_stale_generation_is_dropped` and
/// `one_thread_at_a_time_the_latest_set_wins` in `wallpaper/job/tests.rs`.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn quick_nexts_settle_on_one_image_and_leave_no_thread() {
    let (sway, _hypr, d) = start("wall-quick", 1, Some(SPLIT), "", |_| {});
    expect(shows_split(&sway, "HEADLESS-1"), "the remembered image", &d);
    assert_eq!(next(&sway), EXIT_OK);
    assert_eq!(next(&sway), EXIT_OK);
    expect(shows_green(&sway, "HEADLESS-1"), "the settled image", &d);
    assert!(wait_until(|| no_decode_thread(&d)));
    assert_eq!(remembered_name(&sway).as_deref(), Some(GREEN));
    let thens = thens(&sway);
    assert!(!thens.is_empty() && thens.iter().all(|t| t == &[file(&sway, GREEN)]), "{thens:?}");
}

/// `--wallpaper next` steps through the folder, PNG then JPEG (nothing remembered: the first, then
/// the second), `then` after each with the file, the name saved; no thread is left after either.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn next_steps_through_png_and_jpeg() {
    let (sway, _hypr, d) = start("wall-next", 1, None, "", |_| {});
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    expect(shows_split(&sway, "HEADLESS-1"), "the PNG", &d);
    assert!(wait_until(|| no_decode_thread(&d)));
    assert!(wait_until(|| thens(&sway).len() == 1), "{:?}", d.log());
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    expect(shows_green(&sway, "HEADLESS-1"), "the JPEG", &d);
    assert!(wait_until(|| no_decode_thread(&d)));
    assert!(wait_until(|| thens(&sway).len() == 2), "{:?}", d.log());
    assert_eq!(thens(&sway), [vec![file(&sway, SPLIT)], vec![file(&sway, GREEN)]]);
    assert_eq!(remembered_name(&sway).as_deref(), Some(GREEN));
    never_names(&d);
}

/// `remember = false`: `next` still steps from what the daemon applied last, and nothing is written.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn next_steps_without_remember() {
    let (sway, _hypr, d) = start("wall-forget", 1, None, "remember = false\n", |_| {});
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    expect(shows_split(&sway, "HEADLESS-1"), "the first", &d);
    assert!(wait_until(|| no_decode_thread(&d)));
    assert_eq!(next(&sway), EXIT_OK, "{:?}", d.log());
    expect(shows_green(&sway, "HEADLESS-1"), "the second", &d);
    assert!(!sway.runtime.join("state/alpheus/wallpaper").exists(), "nothing remembered on disk");
}

/// `set` and `restart` are gone: launcher.toml with one is refused like any unknown key, the whole
/// file falls back to the defaults (the wallpaper is off), one start line names the key, and no
/// value reaches the log.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_retired_wallpaper_key_leaves_the_feature_off_and_the_value_out_of_the_log() {
    let (sway, _hypr) = compositor("wall-retired", 1);
    let toml = wallpaper_setup(&sway, "set = [\"fake-setter-secret\", \"{file}\"]\nrestart = \"fake-restart-secret\"\n");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert!(d.log().iter().all(|l| !l.contains("secret")), "{:?}", d.log());
    let invalid: Vec<_> = d.log().into_iter().filter(|l| l.contains("launcher.toml invalid")).collect();
    assert_eq!(invalid.len(), 1, "{invalid:?}");
    assert!(invalid[0].contains("`restart`"), "the line names the first unknown key: {invalid:?}");
    assert!(!shows_colour(&sway, "HEADLESS-1"), "the file fell back to the defaults: no wallpaper");
}

/// The control center unsets the folder: every backdrop is freed (the output shows no colour any
/// more), and setting it again creates them and finds the remembered image in the folder.
#[test]
#[ignore = "headless sway and grim (nix develop)"]
fn a_saved_folder_unset_frees_the_backdrops_and_set_again_creates_them() {
    let (sway, _hypr, d) = start("wall-saved-dir", 1, Some(SPLIT), "", |_| {});
    expect(shows_split(&sway, "HEADLESS-1"), "the remembered image at start", &d);
    let dir = |value: &str| {
        let verb = SettingsVerb::Set { key: "launcher.wallpaper.dir".into(), value: value.into() };
        assert_eq!(launcher(&sway, &Request::Settings(verb)), Reply::Done, "{:?}", d.log());
    };
    dir("\"\"");
    assert!(
        sway.wait_for_screen("HEADLESS-1", |s| probes(s).is_some_and(|(l, r)| !near(l, LEFT) && !near(l, COLOR_RGB) && !near(r, RIGHT))),
        "the backdrop is still drawn: {:?}",
        d.log()
    );
    assert_eq!(remembered_name(&sway).as_deref(), Some(SPLIT), "the remembered name is kept");
    dir(&format!("\"{}\"", sway.runtime.join("walls").display()));
    expect(shows_split(&sway, "HEADLESS-1"), "the remembered image in the folder, drawn again", &d);
    never_names(&d);
}
