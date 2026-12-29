//! Tests of what the daemon applies on its own: the remembered name at start (without `then`) and
//! the folder's next name for `--wallpaper next`, the decode thread's body and what a set's ending
//! leads to. No process runs: a `FakeExecutor` plays `then`.

use crate::features::wallpaper::app::choice::Choice;
use crate::features::wallpaper::app::*;
use crate::features::wallpaper::decode::Deliver;
use alpheus_bar::launch::run::RunContext;
use alpheus_base::files::state_file::{read_wallpaper, save_wallpaper};
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc::Receiver;

fn argv(a: &[&str]) -> Argv {
    Argv::new(a.iter().map(|s| s.to_string()).collect()).unwrap()
}

/// A folder holding these files (empty), and a state directory beside it (not created).
fn folder(name: &str, files: &[&str]) -> (TempDir, PathBuf) {
    let d = TempDir::new(name);
    let walls = d.join("walls");
    std::fs::create_dir_all(&walls).unwrap();
    for f in files {
        std::fs::write(walls.join(f), b"").unwrap();
    }
    let state = d.join("state");
    (d, state)
}

/// `walls` as the folder, matugen after it.
fn config(walls: &Path) -> WallpaperConfig {
    WallpaperConfig {
        dir: walls.to_string_lossy().into_owned(),
        then: Some(argv(&["matugen", "image", "{file}"])),
        ..WallpaperConfig::default()
    }
}

#[test]
fn the_remembered_wallpaper_is_applied_at_start_without_then() {
    let (d, state) = folder("wp-start", &["a.png", "b.png"]);
    let walls = d.join("walls");
    let w = config(&walls);
    save_wallpaper(&state, "b.png").unwrap();
    let choice = start_choice(&w, &state, None);
    assert_eq!(choice, Start::Apply(Choice { name: "b.png".into(), run_then: false }), "the colour files are already written");
    // Applied as the daemon does: `after` of a start's set (then not asked), a `matugen` on the
    // `$PATH` that would start and be recorded.
    let Start::Apply(choice) = choice else { unreachable!() };
    let bin = [d.join("bin")];
    std::fs::create_dir_all(&bin[0]).unwrap();
    std::fs::write(bin[0].join("matugen"), b"#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin[0].join("matugen"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let exec = FakeExecutor::new();
    let ctx = RunContext { exec: &exec, spawner: Spawner::Detached, path_dirs: &bin };
    let purpose = Purpose::Set { run_then: choice.run_then, remember: true };
    let (save, run_then) = after(purpose, true);
    let then = if run_then { w.then.clone() } else { None };
    let outcome = apply_outcome(&ctx, &state, &choice.name, &walls.join(&choice.name), then.as_ref(), save);
    assert_eq!(outcome.then, None, "no then at start");
    assert!(exec.calls().is_empty(), "nothing started: {:?}", exec.calls());
    // Not remembered: nothing is applied at start.
    assert_eq!(start_choice(&WallpaperConfig { remember: false, ..w }, &state, None), Start::Nothing);
}

#[test]
fn a_set_that_worked_saves_the_name_and_starts_then_with_the_file() {
    let (d, state) = folder("wp-then", &["a.png"]);
    let walls = d.join("walls");
    let bin = [d.join("bin")];
    std::fs::create_dir_all(&bin[0]).unwrap();
    std::fs::write(bin[0].join("matugen"), b"#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin[0].join("matugen"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let exec = FakeExecutor::new();
    let file = walls.join("a.png");
    exec.ok(&format!("matugen image {}", file.display()), "");
    let ctx = RunContext { exec: &exec, spawner: Spawner::Detached, path_dirs: &bin };
    let then = argv(&["matugen", "image", "{file}"]);
    let outcome = apply_outcome(&ctx, &state, "a.png", &walls.join("a.png"), Some(&then), true);
    assert_eq!(outcome, Outcome { saved: Some(true), then: Some(true) });
    assert_eq!(read_wallpaper(&state).as_deref(), Some("a.png"));
    let calls = exec.calls();
    assert!(calls.iter().any(|c| c.starts_with("matugen image ") && c.ends_with("a.png")), "{calls:?}");
    // Nothing asked: nothing done.
    let (_, state) = folder("wp-then-none", &["a.png"]);
    assert_eq!(apply_outcome(&ctx, &state, "a.png", &walls.join("a.png"), None, false), Outcome { saved: None, then: None });
    assert_eq!(read_wallpaper(&state), None);
}

#[test]
fn start_choice_skips_an_unlisted_format_and_says_so() {
    let (_d, state) = folder("wp-unlisted", &["a.png", "old.webp"]);
    let w = config(&_d.join("walls"));
    save_wallpaper(&state, "old.webp").unwrap();
    assert_eq!(start_choice(&w, &state, None), Start::Unlisted);
    assert_eq!(read_wallpaper(&state).as_deref(), Some("old.webp"), "the name stays on disk");
    // A name that is gone is quiet, not "unlisted".
    save_wallpaper(&state, "gone.webp").unwrap();
    assert_eq!(start_choice(&w, &state, None), Start::Nothing);
}

#[test]
fn a_frame_for_a_size_no_output_has_is_skipped() {
    let sizes = [Some((1920, 1080)), None, Some((2560, 1440)), Some((1920, 1080))];
    assert_eq!(backdrops_for(&sizes, (1920, 1080)), [0, 3], "every backdrop of that size");
    assert_eq!(backdrops_for(&sizes, (800, 600)), Vec::<usize>::new(), "no output has it");
    assert_eq!(backdrops_for(&[], (1, 1)), Vec::<usize>::new());
}

/// The thread's body with a mail that is a std channel.
fn thread_run(
    gate: Receiver<()>,
    body: impl FnOnce(&mut Deliver) -> Result<(), Refused> + Send + 'static,
) -> (Receiver<WallpaperMail>, std::thread::JoinHandle<()>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let send = |m| tx.send(m).is_ok();
        run_thread(&send, &|_, _| None, 7, &gate, body);
    });
    (rx, handle)
}

#[test]
fn the_thread_sends_one_frame_at_a_time_then_done() {
    let (go, gate) = sync_channel(1);
    let (rx, handle) = thread_run(gate, |deliver| {
        assert!(deliver((2, 1), &|_| ()));
        assert!(deliver((1, 1), &|_| ()));
        Ok(())
    });
    let Ok(WallpaperMail::Frame { generation: 7, size: (2, 1), .. }) = rx.recv() else { panic!("first frame") };
    // The second frame waits for the loop's go.
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(rx.try_recv().is_err(), "one frame in flight");
    go.send(()).unwrap();
    let Ok(WallpaperMail::Frame { size: (1, 1), .. }) = rx.recv() else { panic!("second frame") };
    go.send(()).unwrap();
    let Ok(WallpaperMail::Done { generation: 7, outcome: Ok(()) }) = rx.recv() else { panic!("done") };
    handle.join().unwrap();
}

#[test]
fn a_stale_set_ends_the_thread_at_its_next_wait() {
    let (go, gate) = sync_channel(1);
    let (rx, handle) = thread_run(gate, |deliver| {
        assert!(!deliver((1, 1), &|_| ()), "the gate was dropped: stop");
        Ok(())
    });
    let Ok(WallpaperMail::Frame { .. }) = rx.recv() else { panic!("frame") };
    drop(go);
    let Ok(WallpaperMail::Done { outcome: Ok(()), .. }) = rx.recv() else { panic!("done") };
    handle.join().unwrap();
}

#[test]
fn a_panicking_decode_still_ends_the_job() {
    let (_go, gate) = sync_channel(1);
    let (rx, handle) = thread_run(gate, |_| panic!("a decoder fault"));
    let Ok(WallpaperMail::Done { generation: 7, outcome: Err(Refused::NotAnImage) }) = rx.recv() else { panic!("Done must be sent") };
    handle.join().unwrap();
}

#[test]
fn a_refusal_is_carried_to_done() {
    let (_go, gate) = sync_channel(1);
    let (rx, handle) = thread_run(gate, |_| Err(Refused::TooLarge));
    let Ok(WallpaperMail::Done { outcome: Err(Refused::TooLarge), .. }) = rx.recv() else { panic!("done") };
    handle.join().unwrap();
}

/// The name gate of `wallpaper_apply`: an escape or an unlisted name never reaches the thread.
#[test]
fn a_name_that_leaves_the_folder_is_refused_before_any_start() {
    for bad in ["..", ".", "", "a\0.png", "../x/x.png", "/abs.png", "a/b.png", "sub/../a.png", "notes.txt", "a.webp", "a"] {
        assert!(!startable_name(bad), "{bad:?}");
    }
    for good in ["a.png", "my wall.JPG", "..a.jpeg", ".hidden.png"] {
        assert!(startable_name(good), "{good:?}");
    }
}

#[test]
fn a_remembered_name_outside_the_folder_is_not_applied() {
    let (d, state) = folder("wp-outside", &["a.png"]);
    let w = config(&d.join("walls"));
    save_wallpaper(&state, "gone.png").unwrap();
    assert_eq!(start_choice(&w, &state, None), Start::Nothing, "a name no longer in the folder");
    // A file beside the folder, not in it.
    std::fs::write(d.join("beside.png"), b"").unwrap();
    save_wallpaper(&state, "beside.png").unwrap();
    assert_eq!(start_choice(&w, &state, None), Start::Nothing);
    // A directory with an image's name is no file.
    std::fs::create_dir_all(d.join("walls/dir.png")).unwrap();
    save_wallpaper(&state, "dir.png").unwrap();
    assert_eq!(start_choice(&w, &state, None), Start::Nothing);
    // A path the state file was edited to hold.
    std::fs::write(state.join(alpheus_base::files::state_file::WALLPAPER_FILE), "../beside.png\n").unwrap();
    assert_eq!(start_choice(&w, &state, None), Start::Nothing);
}

#[test]
fn nothing_is_read_at_start_when_off() {
    let (d, _) = folder("wp-off", &["a.png"]);
    // A state "directory" that cannot be read as one: any read of it would fail loudly in a test
    // that expected a name, and here nothing reads it.
    let missing = d.join("no-such-state");
    assert_eq!(start_choice(&WallpaperConfig::default(), &missing, None), Start::Nothing, "off: no dir");
    let w = WallpaperConfig { dir: "~/walls".into(), ..config(&d.join("walls")) };
    assert_eq!(start_choice(&w, &missing, None), Start::Nothing, "no home: the folder does not resolve");
    assert!(!missing.exists(), "nothing created");
}

#[test]
fn next_applies_the_name_after_the_remembered_one() {
    let (d, state) = folder("wp-next", &["c.png", "a.png", "b.png", "notes.txt"]);
    let w = config(&d.join("walls"));
    let next = |state: &Path| next_choice(&w, state, None, None);
    assert_eq!(next(&state), Ok(Choice { name: "a.png".into(), run_then: true }), "none remembered: the first");
    save_wallpaper(&state, "a.png").unwrap();
    assert_eq!(next(&state).map(|c| c.name), Ok("b.png".into()));
    save_wallpaper(&state, "c.png").unwrap();
    assert_eq!(next(&state).map(|c| c.name), Ok("a.png".into()), "wraps");
    save_wallpaper(&state, "gone.png").unwrap();
    assert_eq!(next(&state).map(|c| c.name), Ok("a.png".into()), "a name no longer listed: the first");
    assert_eq!(next_choice(&WallpaperConfig::default(), &state, None, None), Err("wallpaper is off"));
    let (e, state) = folder("wp-next-empty", &["notes.txt"]);
    assert_eq!(next_choice(&config(&e.join("walls")), &state, None, None), Err("no image in the folder"));
    assert_eq!(next_choice(&config(&e.join("missing")), &state, None, None), Err("the folder cannot be read"));
}

/// `remember = false`: `next` steps from the name last applied, held by the daemon alone; a stale
/// state file is not read, and nothing is written.
#[test]
fn next_without_remember_steps_from_the_name_last_applied() {
    let (d, state) = folder("wp-next-forget", &["a.png", "b.png", "c.png"]);
    let walls = d.join("walls");
    let w = WallpaperConfig { remember: false, ..config(&walls) };
    // A name left by an earlier `remember = true`: read, it would make the first `next` b.png.
    save_wallpaper(&state, "a.png").unwrap();
    let exec = FakeExecutor::new();
    let mut last: Option<Box<str>> = None;
    for want in ["a.png", "b.png", "c.png", "a.png"] {
        let choice = next_choice(&w, &state, None, last.as_deref()).unwrap();
        assert_eq!(choice.name, want, "steps from the name last applied");
        let ctx = RunContext { exec: &exec, spawner: Spawner::Detached, path_dirs: &[] };
        let (save, _) = after(Purpose::Set { run_then: false, remember: w.remember }, true);
        assert_eq!(apply_outcome(&ctx, &state, &choice.name, &walls.join(&choice.name), None, save).saved, None, "nothing saved");
        last = Some(choice.name.into());
    }
    assert_eq!(read_wallpaper(&state).as_deref(), Some("a.png"), "the state file is left as it was");
}

/// `remember = true` with a save that fails: `next` steps from the name last applied in memory,
/// not from the stale name left on disk, so it does not land on the same image again and again.
#[test]
fn next_with_a_failed_save_steps_from_the_name_last_applied() {
    let (d, state) = folder("wp-next-unsaved", &["a.png", "b.png", "c.png"]);
    let walls = d.join("walls");
    let w = config(&walls);
    // A stale name, then the state directory made read-only: every save from here fails.
    save_wallpaper(&state, "c.png").unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o500)).unwrap();
    let exec = FakeExecutor::new();
    let mut last: Option<Box<str>> = None;
    for want in ["a.png", "b.png"] {
        let choice = next_choice(&w, &state, None, last.as_deref()).unwrap();
        assert_eq!(choice.name, want, "steps from the name last applied, not the stale one");
        let ctx = RunContext { exec: &exec, spawner: Spawner::Detached, path_dirs: &[] };
        assert_eq!(apply_outcome(&ctx, &state, &choice.name, &walls.join(&choice.name), None, true).saved, Some(false), "the save fails");
        last = Some(choice.name.into());
    }
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(read_wallpaper(&state).as_deref(), Some("c.png"), "the stale name is still there");
}

#[test]
fn buffer_size_is_logical_times_scale() {
    use crate::features::wallpaper::surface::buffer_size;
    assert_eq!(buffer_size((1366, 768), 1), (1366, 768));
    assert_eq!(buffer_size((1280, 720), 2), (2560, 1440));
    // A scale below 1 never shrinks the buffer to nothing.
    assert_eq!(buffer_size((1280, 720), 0), (1280, 720));
}

#[test]
fn no_backdrop_when_off() {
    assert!(!wants_backdrops(false));
    assert!(wants_backdrops(true));
}

#[test]
fn a_dir_set_creates_the_backdrops_and_unset_drops_them() {
    let (d, state) = folder("wp-dir", &["a.png"]);
    let walls = d.join("walls");
    // A folder: the feature is on and the outputs get their backdrops.
    assert_eq!(dir_change(&config(&walls), &state, None), DirChange::Show(Start::Nothing));
    // Unset: every backdrop goes, and what the feature held with them.
    assert_eq!(dir_change(&WallpaperConfig { dir: String::new(), ..config(&walls) }, &state, None), DirChange::Drop);
    let mut w = Wallpaper { on: true, color: 0x102030, last: Some("a.png".into()), ..Wallpaper::default() };
    w.waiting = Some(Intent { name: "a.png".into(), purpose: Purpose::Set { run_then: false, remember: true } });
    w.drop_all();
    assert_eq!((w.on, w.backdrops.len(), w.last, w.waiting.is_none()), (false, 0, None, true));
}

#[test]
fn remember_looks_up_the_name_in_the_new_folder() {
    let d = TempDir::new("wp-new-folder");
    let (one, two) = (d.join("one"), d.join("two"));
    for (dir, name) in [(&one, "a.png"), (&two, "b.png")] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), b"").unwrap();
    }
    let state = d.join("state");
    save_wallpaper(&state, "b.png").unwrap();
    assert_eq!(dir_change(&config(&one), &state, None), DirChange::Show(Start::Nothing), "not in the first folder: the colour");
    let choice = Choice { name: "b.png".into(), run_then: false };
    assert_eq!(dir_change(&config(&two), &state, None), DirChange::Show(Start::Apply(choice)), "in the new one: applied, then not run");
}

#[test]
fn remember_off_deletes_nothing() {
    let (d, state) = folder("wp-remember-off", &["a.png"]);
    save_wallpaper(&state, "a.png").unwrap();
    let w = WallpaperConfig { remember: false, ..config(&d.join("walls")) };
    assert_eq!(dir_change(&w, &state, None), DirChange::Show(Start::Nothing), "nothing to apply once off");
    assert_eq!(read_wallpaper(&state).as_deref(), Some("a.png"), "the remembered name stays for when it is on again");
}

#[test]
fn the_frame_is_made_and_drawn_on_the_decode_thread() {
    use std::sync::{Arc, Mutex};
    let (go, gate) = sync_channel(1);
    let (tx, rx) = std::sync::mpsc::channel();
    let made = Arc::new(Mutex::new(Vec::new()));
    let seen = made.clone();
    let handle = std::thread::spawn(move || {
        let send = |m| tx.send(m).is_ok();
        let make = |size, fill: &dyn Fn(&mut [u8])| {
            let mut pixels = [0u8; 4];
            fill(&mut pixels);
            seen.lock().unwrap().push((size, pixels));
            None
        };
        run_thread(&send, &make, 1, &gate, |deliver| {
            deliver((1, 1), &|out| out.fill(9));
            Ok(())
        });
    });
    // The frame reached the mail already made: the loop has no pixels to copy or scale.
    let Ok(WallpaperMail::Frame { size: (1, 1), frame: None, .. }) = rx.recv() else { panic!("frame") };
    drop(go);
    handle.join().unwrap();
    let made = made.lock().unwrap();
    assert_eq!(made.len(), 1);
    // That `make` ran on the decode thread is guaranteed by the type: the loop only ever receives
    // the `Frame` in the mail, it has no pixels to draw.
    assert_eq!(made[0].1, [9; 4], "drawn through `fill` by the thread");
}

#[test]
fn a_frame_of_a_superseded_thread_lets_it_go_and_shows_nothing() {
    let (gate, waiting) = sync_channel(1);
    let mut wallpaper = Wallpaper { gate: Some(gate), ..Wallpaper::default() };
    // No thread runs: whatever generation arrives is not the current one.
    wallpaper.frame(3, (10, 10), None);
    assert!(wallpaper.gate.is_none(), "the gate is dropped: the thread ends at its next wait");
    assert!(waiting.recv().is_err(), "nothing was granted, the thread is released");
}

#[test]
fn a_view_reports_the_shown_size_and_name() {
    let shown = Some(((3840, 2160), Box::<str>::from("a.png")));
    let view = view_of(Some((3840, 2160)), &shown);
    assert_eq!(view.size, Some((3840, 2160)));
    assert_eq!(view.shown, Some(((3840, 2160), "a.png")));
    assert_eq!(view_of(None, &None).shown, None, "the colour: no frame");
}

fn set(name: &str) -> Intent {
    Intent { name: name.into(), purpose: Purpose::Set { run_then: true, remember: true } }
}

/// What `refresh` answers for a leaf with these facts, as the generation and name it starts.
fn refreshed(w: &mut Wallpaper) -> Option<(u64, String)> {
    match w.refresh() {
        Out::Nothing | Out::Unreadable(..) => None,
        Out::Run(generation, intent) => Some((generation, intent.name.to_string())),
    }
}

#[test]
fn a_set_that_waited_for_a_backdrop_starts_at_the_refresh() {
    let mut w = Wallpaper { waiting: Some(set("a.png")), ..Wallpaper::default() };
    assert_eq!(refreshed(&mut w), Some((1, "a.png".to_string())));
    assert!(w.waiting.is_none(), "taken: it starts once");
    assert_eq!(refreshed(&mut w), None, "nothing waits and no backdrop lacks a frame: nothing starts");
}

#[test]
fn a_set_behind_a_running_one_waits_for_its_end() {
    let mut w = Wallpaper::default();
    assert_eq!(w.job.ask(set("a.png")), Some((1, set("a.png"))));
    w.waiting = Some(set("b.png"));
    assert_eq!(refreshed(&mut w), None, "queued behind the running thread, not started twice");
    assert_eq!(Out::from(w.job.ended(1).1), Out::Run(2, set("b.png")), "the ending hands the queued one back");
}

#[test]
fn no_next_thread_is_no_answer() {
    assert_eq!(Out::from(None), Out::Nothing);
}
