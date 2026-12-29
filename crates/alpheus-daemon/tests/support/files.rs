//! The `.rs` file walker shared by the source-reading tests.

use std::path::{Path, PathBuf};

/// Every `.rs` file below `dir`, with its text.
pub fn files_under(dir: &Path) -> Vec<(PathBuf, String)> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut f = Vec::new();
    walk(dir, &mut f);
    f.into_iter()
        .map(|p| {
            let t = std::fs::read_to_string(&p).unwrap();
            (p, t)
        })
        .collect()
}

/// Whether a file under a crate's `src/` is test code by its place: a `tests.rs`, or any file under
/// a folder named `tests`. Only the path below the last `src` is read.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn is_test_file(path: &Path) -> bool {
    let parts: Vec<_> = path.components().map(|c| c.as_os_str()).collect();
    let below = parts.iter().rposition(|c| *c == "src").map_or(&parts[..], |at| &parts[at + 1..]);
    let Some((name, folders)) = below.split_last() else { return false };
    *name == "tests.rs" || folders.iter().any(|c| *c == "tests")
}

/// The crates that took modules of the daemon (`alpheus-base`: `log`, `sys`, `clock`, `text`,
/// `nonblocking`, `inotify`, `state_file`; `alpheus-config`: the config tree and the wallpaper, tools
/// and launcher configs; `alpheus-vocab`: the words shared with the other crates; `alpheus-compositor`: the normalised model,
/// the four sessions and `peer`; `alpheus-sources`: `system`, `backlight`, `pipewire`, `resources`,
/// `sound`, `supervise`, and the plain data the bus crates fill (`tray`, `uplink`, `players/`, `value`, `clamp`); `alpheus-sources-dbus`: the system bus readers and the charge-limit core,
/// under `dbus/`; `alpheus-session-bus`: the session bus, under its six role folders; `alpheus-bar`: what the bar paints, `state` to `painter`;
/// wave C's leaves, each its pure files: `alpheus-displays`: `model/` and `control/`; `alpheus-popups`: `calendar/`,
/// `resources/` and `power/`; `alpheus-status`: `battery/`, `media/`, `privacy/` and `osd/`; wave F's kit, `alpheus-launcher-kit`:
/// the sources the launcher lists, `calc/` to `symbols/`, and its last crate, `alpheus-launcher`: the launcher's pure half,
/// `actions/` to `view/`): the guards that read
/// every file of the daemon still read these, named `<crate>/<path>` (`alpheus-config/bar/mod.rs`).
pub const MOVED: &[&str] = &[
    "alpheus-base",
    "alpheus-config",
    "alpheus-vocab",
    "alpheus-compositor",
    "alpheus-sources",
    "alpheus-sources-dbus",
    "alpheus-session-bus",
    "alpheus-bar",
    "alpheus-displays",
    "alpheus-popups",
    "alpheus-status",
    "alpheus-timer",
    "alpheus-notify",
    "alpheus-shield",
    "alpheus-quick",
    "alpheus-captures",
    "alpheus-notes",
    "alpheus-settings",
    "alpheus-launcher-kit",
    "alpheus-launcher",
];

/// Every `.rs` file of the daemon's `src/`, then every one of each `MOVED` crate's `src/`, with its
/// text: what a guard over "every file of the daemon" reads. A missing or near-empty crate fails.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn daemon_files() -> Vec<(PathBuf, String)> {
    let daemon = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = files_under(&daemon.join("src"));
    assert!(found.len() > 10);
    for krate in MOVED {
        let moved = files_under(&daemon.join("..").join(krate).join("src"));
        assert!(moved.len() >= 5, "the files moved to {krate} were found: {}", moved.len());
        found.extend(moved);
    }
    found
}

/// The name of one of `daemon_files()`: its path under the daemon's `src/` (`sources/hypr.rs`), or
/// `<crate>/<path under its src/>` (`alpheus-base/log.rs`). Any other path panics.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn daemon_path(p: &Path) -> String {
    let daemon = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Ok(rel) = p.strip_prefix(daemon.join("src")) {
        return rel.to_string_lossy().into_owned();
    }
    let moved = MOVED.iter().find_map(|krate| Some((krate, p.strip_prefix(daemon.join("..").join(krate).join("src")).ok()?)));
    let (krate, rel) = moved.expect("path outside the daemon's src/ and the moved crates'");
    format!("{krate}/{}", rel.to_string_lossy())
}

/// The `.rs` files under `folder` that a guard's file list neither names nor excludes, named
/// relative to `folder` itself when it is a `src`, else to its nearest ancestor called `src` (`launcher/tools/app/mod.rs` for
/// `src/launcher/tools/app.rs`, as the lists write them), else relative to `folder`'s parent. A list entry names one file, or every file under it when it ends in `/`; so does an
/// `excluded` entry, `(name, reason)`, whose reason must say why the file is out of the guard
/// (an empty one panics). Test code (`tests.rs`, a `tests/` folder) is not production code and is
/// skipped. It is the other direction of a "this list names a file that does not exist" check: a
/// new file in a guarded folder fails the guard until it is listed or excluded.
pub fn folder_fully_listed(list: &[&str], folder: &Path, excluded: &[(&str, &str)]) -> Vec<String> {
    for (name, reason) in excluded {
        assert!(!reason.trim().is_empty(), "the exclusion of {name} has no reason");
    }
    let names = |entry: &str, name: &str| if entry.ends_with('/') { name.starts_with(entry) } else { name == entry };
    let base = folder
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "src"))
        .or_else(|| folder.parent())
        .expect("a folder below a parent");
    let mut missing: Vec<String> = files_under(folder)
        .into_iter()
        .filter_map(|(p, _)| {
            let rel = p.strip_prefix(base).ok()?;
            if rel.components().any(|c| c.as_os_str() == "tests") || rel.file_name().is_some_and(|n| n == "tests.rs") {
                return None;
            }
            Some(rel.to_string_lossy().into_owned())
        })
        .filter(|name| !list.iter().any(|e| names(e, name)) && !excluded.iter().any(|(e, _)| names(e, name)))
        .collect();
    missing.sort();
    missing
}

/// `folder_fully_listed` as a guard: fails when `list` leaves out a production file of `folder`
/// (below the daemon's `src/`) that `excluded` does not excuse.
pub fn assert_listed(list: &[&str], folder: &str, excluded: &[(&str, &str)]) {
    let missing = folder_fully_listed(list, &Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(folder), excluded);
    assert!(missing.is_empty(), "{folder}/ holds files its list does not name: {missing:?}: list it or exclude it with a reason");
    for (_, went) in LEFT.iter().filter(|(from, _)| *from == folder) {
        for moved in *went {
            assert_moved_listed(list, moved, excluded);
        }
    }
}

/// Whether the file `name` (as `daemon_path` writes it) is of the guarded folder `folder`: under it,
/// or under one of the folders `LEFT` says its files went to. A guard that scans a folder by its
/// prefix reads this, so the files that were folded elsewhere stay in its sight.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn is_of(name: &str, folder: &str) -> bool {
    let under = |dir: &str| name == dir || name.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'));
    under(folder) || LEFT.iter().filter(|(from, _)| *from == folder).any(|(_, went)| went.iter().any(|w| under(w)))
}

/// Where the files of a guarded folder of the daemon went when the split moved them out: the folder
/// (below `src/`), then the folders of the `MOVED` crates that took its files (a bare crate name is
/// its whole `src/`; an entry ending in `.rs` is one file, when what took them is no folder), or another crate's folder that took them (`alpheus-launcher/tools`, for `features/tools`). `assert_listed` and `is_of` read it, so a guard that lists `features/timer` still sees
/// every file of `alpheus-timer`: a new file there fails the guard until it is listed or excluded,
/// as it did when the model lived in the folder. A family whose files leave the daemon gets its
/// row here in the commit that moves them.
pub const LEFT: &[(&str, &[&str])] = &[
    ("features/timer", &["alpheus-timer"]),
    ("features/notify", &["alpheus-notify"]),
    ("features/shield", &["alpheus-shield"]),
    ("features/quick", &["alpheus-quick"]),
    ("features/captures", &["alpheus-captures"]),
    ("features/notes", &["alpheus-notes"]),
    ("features/settings", &["alpheus-settings/settings"]),
    ("features/center", &["alpheus-settings/center"]),
    ("features/media", &["alpheus-status/media"]),
    ("features/osd", &["alpheus-status/osd"]),
    ("features/privacy", &["alpheus-status/privacy"]),
    (
        "features/battery",
        // The bar's chip is one file, not a folder: the entry names the file.
        &[
            "alpheus-status/battery",
            "alpheus-sources-dbus/battery/charge",
            "alpheus-bar/layout/battery.rs",
            "alpheus-quick/details/battery.rs",
        ],
    ),
    ("features/resources", &["alpheus-popups/resources"]),
    ("features/power", &["alpheus-popups/power"]),
    ("features/tools", &["alpheus-config/tools", "alpheus-launcher/tools"]),
    ("features/clipboard", &["alpheus-launcher-kit/clipboard"]),
    ("features/processes", &["alpheus-launcher-kit/processes"]),
    ("features/launcher", &["alpheus-launcher-kit", "alpheus-launcher"]),
];

/// `assert_listed` for a folder of a `MOVED` crate (`alpheus-quick/details`): the files are named as the
/// lists write them, `<crate>/<path under its src/>`, in `list` and in `excluded` alike. A model that
/// moved to its crate keeps the guard its folder had in the daemon: a new file there fails until it
/// is listed or excluded. A `folder` ending in `.rs` is one file: it must exist and be listed or excluded.
pub fn assert_moved_listed(list: &[&str], folder: &str, excluded: &[(&str, &str)]) {
    let (krate, below) = folder.split_once('/').unwrap_or((folder, ""));
    assert!(MOVED.contains(&krate), "{krate} is not one of the moved crates");
    if folder.ends_with(".rs") {
        assert!(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src").join(below).is_file(), "{folder} is no file");
        let named = list.iter().any(|e| entry_names(e, folder)) || excluded.iter().any(|(e, _)| entry_names(e, folder));
        assert!(named, "{folder} is a file its list does not name: list it or exclude it with a reason");
        return;
    }
    let own = |entry: &str| entry.strip_prefix(krate).and_then(|e| e.strip_prefix('/')).map(str::to_string);
    let listed: Vec<String> = list.iter().filter_map(|e| own(e)).collect();
    let listed: Vec<&str> = listed.iter().map(String::as_str).collect();
    let out: Vec<(String, &str)> = excluded.iter().filter_map(|(e, why)| Some((own(e)?, *why))).collect();
    let out: Vec<(&str, &str)> = out.iter().map(|(e, why)| (e.as_str(), *why)).collect();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src").join(below);
    let missing = folder_fully_listed(&listed, &dir, &out);
    assert!(missing.is_empty(), "{folder}/ holds files its list does not name: {missing:?}: list it or exclude it with a reason");
}

/// `assert_listed` that gives the list back, so a loop can read `for name in listed("quick", &[], [..])`
/// (the list last, so that `rustfmt` keeps a long one as it was written).
pub fn listed<'a, const N: usize>(folder: &str, excluded: &[(&str, &str)], list: [&'a str; N]) -> [&'a str; N] {
    assert_listed(&list, folder, excluded);
    list
}

/// Whether the list entry `entry` names the file `name`: a folder entry (ending in `/`) names every
/// file under it, any other entry names one file exactly.
pub fn entry_names(entry: &str, name: &str) -> bool {
    if entry.ends_with('/') { name.starts_with(entry) } else { name == entry }
}

/// The entries of `list` that do not name what they should among the source files `names`: a file
/// entry must match exactly one of them, a folder entry (ending in `/`) at least one. A list that
/// is checked by matching its entries against the files would otherwise skip a misspelt entry in
/// silence, and the file it was meant for would stop being checked.
pub fn unmatched_entries<'a>(list: &[&'a str], names: &[String]) -> Vec<&'a str> {
    list.iter()
        .copied()
        .filter(|entry| {
            let hits = names.iter().filter(|name| entry_names(entry, name)).count();
            if entry.ends_with('/') { hits == 0 } else { hits != 1 }
        })
        .collect()
}

/// Every production file of the daemon's `src/` with its path under it, and of `alpheus-base` as
/// `alpheus-base/<path>` (the `tests.rs` files, the moved-out `#[cfg(test)] mod tests;` bodies, gone).
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn production_sources() -> Vec<(String, String)> {
    daemon_files().into_iter().filter(|(p, _)| !is_test_file(p)).map(|(p, t)| (daemon_path(&p), t)).collect()
}

/// Files that left the daemon for `alpheus-common/src`, labelled `alpheus-common/<name>`, or for
/// `alpheus-ipc/src`, named and labelled `alpheus-ipc/<name>`; an unreadable one fails.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn common_sources(names: &[&str]) -> Vec<(String, String)> {
    let source = |n: &&str| {
        let (krate, file) = n.strip_prefix("alpheus-ipc/").map_or(("alpheus-common", *n), |f| ("alpheus-ipc", f));
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src").join(file);
        (format!("{krate}/{file}"), std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{n}: {e}")))
    };
    names.iter().map(source).collect()
}

/// The focus timer's production files that hold no panicking call (`the_timer_has_no_panicking_path`):
/// the pure half in `alpheus-timer`, the glue in the daemon.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const TIMER_NO_PANIC: [&str; 36] = [
    "alpheus-timer/lib.rs",
    "alpheus-timer/focus/mod.rs",
    "alpheus-timer/focus/change.rs",
    "alpheus-timer/focus/chip.rs",
    "alpheus-timer/focus/end.rs",
    "alpheus-timer/focus/lengths.rs",
    "alpheus-timer/focus/phase.rs",
    "alpheus-timer/focus/run.rs",
    "alpheus-timer/focus/saved.rs",
    "alpheus-timer/focus/text.rs",
    "alpheus-timer/focus/timer.rs",
    "features/timer/mod.rs",
    "features/timer/app/mod.rs",
    "features/timer/app/controls.rs",
    "features/timer/app/scheduled.rs",
    "features/timer/app/state.rs",
    "alpheus-timer/steps/mod.rs",
    "alpheus-timer/steps/deadline.rs",
    "alpheus-timer/steps/dropped.rs",
    "alpheus-timer/steps/due.rs",
    "alpheus-timer/steps/effects.rs",
    "alpheus-timer/steps/hold.rs",
    "alpheus-timer/steps/lines.rs",
    "alpheus-timer/steps/load_ctx.rs",
    "alpheus-timer/steps/loaded.rs",
    "alpheus-timer/steps/power_off.rs",
    "alpheus-timer/popup/mod.rs",
    "alpheus-timer/popup/item.rs",
    "alpheus-timer/popup/minutes.rs",
    "alpheus-timer/popup/timer_action.rs",
    "alpheus-timer/popup/timer_popup.rs",
    "alpheus-timer/poweroff/mod.rs",
    "alpheus-timer/poweroff/lockscreen.rs",
    "alpheus-timer/poweroff/shutdown.rs",
    "alpheus-timer/poweroff/shutdown_choice.rs",
    "alpheus-timer/poweroff/shutdown_step.rs",
];

/// The timer's steps that `the_shutdown_is_wired_through_one_path` reads beside the glue: every file cut from
/// `steps.rs`.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const TIMER_STEPS: [&str; 9] = [
    "alpheus-timer/steps/deadline.rs",
    "alpheus-timer/steps/dropped.rs",
    "alpheus-timer/steps/due.rs",
    "alpheus-timer/steps/effects.rs",
    "alpheus-timer/steps/hold.rs",
    "alpheus-timer/steps/lines.rs",
    "alpheus-timer/steps/load_ctx.rs",
    "alpheus-timer/steps/loaded.rs",
    "alpheus-timer/steps/power_off.rs",
];

/// The files of the timer's glue on `App` (`features/timer/app/`), read as one text by
/// `the_shutdown_is_wired_through_one_path`.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const TIMER_APP: [&str; 4] =
    ["features/timer/app/mod.rs", "features/timer/app/controls.rs", "features/timer/app/scheduled.rs", "features/timer/app/state.rs"];

/// The files of the captures' glue on `App` (`features/captures/app/`), read as one text by the
/// guards that read its functions and count its calls.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAPTURES_APP: [&str; 5] = [
    "features/captures/app/mod.rs",
    "features/captures/app/flow.rs",
    "features/captures/app/deliver.rs",
    "features/captures/app/children.rs",
    "features/captures/app/record.rs",
];

/// The files of the daemon's assembly that `startup/run/mod.rs` was cut into (`stop.rs` aside),
/// read as one text by the guards that read the assembly's functions and their order.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const STARTUP_RUN: [&str; 5] =
    ["startup/run/mod.rs", "startup/run/build.rs", "startup/run/pass.rs", "startup/run/read.rs", "startup/run/start.rs"];

/// The captures' production files that log fixed words only and hold no panicking call
/// (`the_capture_logs_fixed_words_only`): the pure half in `alpheus-captures`, the glue in the daemon.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAPTURES_FIXED_WORDS: [&str; 66] = [
    "features/captures/app/mod.rs",
    "features/captures/app/flow.rs",
    "features/captures/app/deliver.rs",
    "features/captures/app/children.rs",
    "features/captures/app/record.rs",
    "alpheus-captures/output/deliver.rs",
    "alpheus-captures/output/delivery.rs",
    "alpheus-captures/lib.rs",
    "alpheus-captures/output/mod.rs",
    "alpheus-captures/pick/mod.rs",
    "alpheus-captures/pixels/mod.rs",
    "alpheus-captures/pixels/rect.rs",
    "alpheus-captures/request/mod.rs",
    "alpheus-captures/request/goal.rs",
    "alpheus-captures/request/job.rs",
    "alpheus-captures/request/plan.rs",
    "alpheus-captures/request/refusal.rs",
    "alpheus-captures/request/scope.rs",
    "alpheus-captures/request/tools.rs",
    "alpheus-captures/select/mod.rs",
    "alpheus-captures/steps/mod.rs",
    "alpheus-captures/steps/finish.rs",
    "alpheus-captures/steps/flow/mod.rs",
    "alpheus-captures/steps/flow/stage.rs",
    "alpheus-captures/steps/notice.rs",
    "alpheus-captures/steps/cause.rs",
    "alpheus-captures/steps/pick_answer.rs",
    "alpheus-captures/steps/selector_answer.rs",
    "alpheus-captures/steps/step.rs",
    "alpheus-captures/steps/tool_end.rs",
    "features/captures/mod.rs",
    "alpheus-captures/output/paths.rs",
    "alpheus-captures/output/tools.rs",
    "alpheus-captures/output/tool_files.rs",
    "alpheus-captures/output/record.rs",
    "alpheus-captures/pixels/encode.rs",
    "alpheus-captures/pixels/frame.rs",
    "alpheus-captures/pixels/format.rs",
    "alpheus-captures/pixels/transform.rs",
    "features/captures/lost.rs",
    "alpheus-captures/pick/shot.rs",
    "alpheus-captures/pick/lens.rs",
    "alpheus-captures/pick/pick_input.rs",
    "alpheus-captures/pick/pick_state.rs",
    "alpheus-captures/pick/picker.rs",
    "alpheus-captures/pick/value.rs",
    "features/captures/pick_app/mod.rs",
    "features/captures/screencopy/mod.rs",
    "features/captures/screencopy/capture_done.rs",
    "features/captures/screencopy/capture_error.rs",
    "features/captures/screencopy/transform.rs",
    "features/captures/screencopy/frame_data.rs",
    "features/captures/screencopy/pending_frame.rs",
    "features/captures/screencopy/manager.rs",
    "features/captures/capture_mail.rs",
    "alpheus-captures/select/selection.rs",
    "alpheus-captures/select/label.rs",
    "alpheus-captures/select/sel_input.rs",
    "alpheus-captures/select/sel_key.rs",
    "alpheus-captures/select/sel_state.rs",
    "features/captures/select_app/mod.rs",
    "features/captures/select_app/open_select.rs",
    "features/captures/select_app/select_surface.rs",
    "features/captures/pick_app/pick_surface.rs",
    "features/captures/pick_app/paint.rs",
    "features/captures/pick_app/pick_close.rs",
];

/// The captures' production files that never log at all (`the_capture_logs_fixed_words_only`): the worker, the
/// protocol, the encoder and the pure files.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAPTURES_SILENT: [&str; 58] = [
    "alpheus-captures/output/deliver.rs",
    "alpheus-captures/output/delivery.rs",
    "alpheus-captures/lib.rs",
    "alpheus-captures/output/mod.rs",
    "alpheus-captures/pick/mod.rs",
    "alpheus-captures/pixels/mod.rs",
    "alpheus-captures/pixels/rect.rs",
    "alpheus-captures/request/mod.rs",
    "alpheus-captures/request/goal.rs",
    "alpheus-captures/request/job.rs",
    "alpheus-captures/request/plan.rs",
    "alpheus-captures/request/refusal.rs",
    "alpheus-captures/request/scope.rs",
    "alpheus-captures/request/tools.rs",
    "alpheus-captures/select/mod.rs",
    "alpheus-captures/steps/mod.rs",
    "alpheus-captures/steps/finish.rs",
    "alpheus-captures/steps/flow/mod.rs",
    "alpheus-captures/steps/flow/stage.rs",
    "alpheus-captures/steps/notice.rs",
    "alpheus-captures/steps/cause.rs",
    "alpheus-captures/steps/pick_answer.rs",
    "alpheus-captures/steps/selector_answer.rs",
    "alpheus-captures/steps/step.rs",
    "alpheus-captures/steps/tool_end.rs",
    "features/captures/mod.rs",
    "alpheus-captures/output/paths.rs",
    "features/captures/screencopy/mod.rs",
    "features/captures/screencopy/capture_done.rs",
    "features/captures/screencopy/capture_error.rs",
    "features/captures/screencopy/transform.rs",
    "features/captures/screencopy/frame_data.rs",
    "features/captures/screencopy/pending_frame.rs",
    "features/captures/screencopy/manager.rs",
    "features/captures/capture_mail.rs",
    "alpheus-captures/pixels/encode.rs",
    "alpheus-captures/pixels/frame.rs",
    "alpheus-captures/pixels/format.rs",
    "alpheus-captures/pixels/transform.rs",
    "features/captures/lost.rs",
    "alpheus-captures/pick/shot.rs",
    "alpheus-captures/pick/lens.rs",
    "alpheus-captures/pick/pick_input.rs",
    "alpheus-captures/pick/pick_state.rs",
    "alpheus-captures/pick/picker.rs",
    "alpheus-captures/pick/value.rs",
    "alpheus-captures/output/tools.rs",
    "alpheus-captures/output/tool_files.rs",
    "alpheus-captures/output/record.rs",
    "alpheus-captures/select/selection.rs",
    "alpheus-captures/select/label.rs",
    "alpheus-captures/select/sel_input.rs",
    "alpheus-captures/select/sel_key.rs",
    "alpheus-captures/select/sel_state.rs",
    "features/captures/select_app/select_surface.rs",
    "features/captures/pick_app/pick_surface.rs",
    "features/captures/pick_app/paint.rs",
    "features/captures/pick_app/pick_close.rs",
];

/// The captures' production files that read no clock, no environment and no file, and start no thread
/// (`the_capture_flow_and_paths_are_pure`).
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAPTURES_PURE: [&str; 58] = [
    "alpheus-captures/lib.rs",
    "alpheus-captures/output/mod.rs",
    "alpheus-captures/pick/mod.rs",
    "alpheus-captures/pixels/mod.rs",
    "alpheus-captures/pixels/rect.rs",
    "alpheus-captures/request/mod.rs",
    "alpheus-captures/request/goal.rs",
    "alpheus-captures/request/job.rs",
    "alpheus-captures/request/plan.rs",
    "alpheus-captures/request/refusal.rs",
    "alpheus-captures/request/scope.rs",
    "alpheus-captures/request/tools.rs",
    "alpheus-captures/select/mod.rs",
    "alpheus-captures/steps/mod.rs",
    "alpheus-captures/steps/finish.rs",
    "alpheus-captures/steps/flow/mod.rs",
    "alpheus-captures/steps/flow/stage.rs",
    "alpheus-captures/steps/notice.rs",
    "alpheus-captures/steps/cause.rs",
    "alpheus-captures/steps/pick_answer.rs",
    "alpheus-captures/steps/selector_answer.rs",
    "alpheus-captures/steps/step.rs",
    "alpheus-captures/steps/tool_end.rs",
    "features/captures/mod.rs",
    "alpheus-captures/output/paths.rs",
    "alpheus-captures/pixels/encode.rs",
    "alpheus-captures/pixels/frame.rs",
    "alpheus-captures/pixels/format.rs",
    "alpheus-captures/pixels/transform.rs",
    "features/captures/lost.rs",
    "alpheus-captures/pick/shot.rs",
    "alpheus-captures/pick/lens.rs",
    "alpheus-captures/pick/pick_input.rs",
    "alpheus-captures/pick/pick_state.rs",
    "alpheus-captures/pick/picker.rs",
    "alpheus-captures/pick/value.rs",
    "features/captures/pick_app/mod.rs",
    "features/captures/screencopy/mod.rs",
    "features/captures/screencopy/capture_done.rs",
    "features/captures/screencopy/capture_error.rs",
    "features/captures/screencopy/transform.rs",
    "features/captures/screencopy/frame_data.rs",
    "features/captures/screencopy/pending_frame.rs",
    "features/captures/screencopy/manager.rs",
    "features/captures/capture_mail.rs",
    "alpheus-captures/select/selection.rs",
    "alpheus-captures/select/label.rs",
    "alpheus-captures/select/sel_input.rs",
    "alpheus-captures/select/sel_key.rs",
    "alpheus-captures/select/sel_state.rs",
    "features/captures/select_app/mod.rs",
    "features/captures/select_app/open_select.rs",
    "features/captures/select_app/select_surface.rs",
    "features/captures/pick_app/pick_surface.rs",
    "features/captures/pick_app/paint.rs",
    "features/captures/pick_app/pick_close.rs",
    "alpheus-captures/output/delivery.rs",
    "alpheus-captures/output/tool_files.rs",
];

/// The area selector's model, which `the_selector_model_is_pure_and_cannot_panic` reads.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAPTURES_SELECT: [&str; 6] = [
    "alpheus-captures/select/mod.rs",
    "alpheus-captures/select/selection.rs",
    "alpheus-captures/select/label.rs",
    "alpheus-captures/select/sel_input.rs",
    "alpheus-captures/select/sel_key.rs",
    "alpheus-captures/select/sel_state.rs",
];

/// The colour picker's model, which `the_picker_model_is_pure_and_cannot_panic` reads.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAPTURES_PICK: [&str; 7] = [
    "alpheus-captures/pick/mod.rs",
    "alpheus-captures/pick/shot.rs",
    "alpheus-captures/pick/lens.rs",
    "alpheus-captures/pick/pick_input.rs",
    "alpheus-captures/pick/pick_state.rs",
    "alpheus-captures/pick/picker.rs",
    "alpheus-captures/pick/value.rs",
];

/// The notification server's production files that hold no panicking call
/// (`the_notification_server_has_no_panicking_path`): the model in `alpheus-notify`, the glue in the
/// daemon, the server and its codec on the session bus.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const NOTIFY_NO_PANIC: [&str; 59] = [
    "alpheus-notify/lib.rs",
    "alpheus-notify/config_errors/mod.rs",
    "alpheus-notify/config_errors/config_errors_app.rs",
    "alpheus-notify/config_errors/out.rs",
    "alpheus-notify/failed/mod.rs",
    "alpheus-notify/failed/notice.rs",
    "alpheus-notify/failed/out.rs",
    "alpheus-notify/portal/mod.rs",
    "alpheus-notify/portal/episode.rs",
    "alpheus-notify/portal/login.rs",
    "alpheus-notify/portal/order.rs",
    "alpheus-notify/notify/mod.rs",
    "alpheus-notify/notify/activation.rs",
    "alpheus-notify/notify/close_reason.rs",
    "alpheus-notify/notify/effect.rs",
    "alpheus-notify/notify/entry.rs",
    "alpheus-notify/notify/notice_tabs.rs",
    "alpheus-notify/notify/shown.rs",
    "alpheus-notify/notify/timeouts.rs",
    "alpheus-notify/notify/center/mod.rs",
    "alpheus-notify/notify/center/closing.rs",
    "alpheus-notify/notify/center/flood.rs",
    "alpheus-notify/notify/center/intake.rs",
    "alpheus-notify/notify/center/queue.rs",
    "alpheus-notify/notify/center/served.rs",
    "alpheus-notify/notify/center/settings.rs",
    "features/notify/mod.rs",
    "alpheus-notify/notify/text.rs",
    "alpheus-session-bus/notify/notifications.rs",
    "alpheus-session-bus/notify/no_centre.rs",
    "features/notify/app.rs",
    "alpheus-notify/dnd.rs",
    "features/dnd/app/mod.rs",
    "features/dnd/app/end.rs",
    "alpheus-notify/notify/bubbles.rs",
    "features/notify/bubbles_surface.rs",
    "features/notify/closes.rs",
    "features/notify/bubble_ctx.rs",
    "features/notify/panel/mod.rs",
    "features/notify/panel/chosen.rs",
    "features/notify/panel/item.rs",
    "features/notify/panel/panel_action.rs",
    "features/notify/panel_app.rs",
    "features/notify/service/mod.rs",
    "features/notify/service/types.rs",
    "features/notify/service/click.rs",
    "features/notify/service/changed.rs",
    "alpheus-status/battery/battery_alerts.rs",
    "features/battery/app.rs",
    "alpheus-base/files/state_file.rs",
    "alpheus-session-bus/codec/reply.rs",
    "alpheus-session-bus/codec/values.rs",
    "alpheus-session-bus/codec/inbound.rs",
    "alpheus-session-bus/codec/label.rs",
    "alpheus-session-bus/codec/menu/layout.rs",
    "alpheus-session-bus/codec/menu/menu_node.rs",
    "alpheus-session-bus/codec/menu/menu_props.rs",
    "alpheus-session-bus/codec/menu/toggle.rs",
    "alpheus-session-bus/codec/signal.rs",
];

/// The Mango and Sway backends in `alpheus-compositor/src`
/// (`the_mango_and_sway_backends_have_no_panicking_path`): each model's files and each session's.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const MANGO_AND_SWAY: [&str; 6] =
    ["models/mango/mod.rs", "models/mango/watch.rs", "models/sway/mod.rs", "models/sway/tree.rs", "sessions/mango.rs", "sessions/sway.rs"];

/// The Hyprland session and its tests (`the_daemon_only_reads_from_the_compositor`): the only
/// files that name the request socket.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const HYPR_SESSION: [&str; 2] = ["alpheus-compositor/sessions/hypr.rs", "alpheus-compositor/sessions/tests/hypr.rs"];

/// The media files, which `the_media_files_have_no_panicking_path` reads: the glue and the model.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const MEDIA_FILES: [&str; 10] = [
    "alpheus-status/media/mod.rs",
    "alpheus-status/media/title.rs",
    "alpheus-status/media/position.rs",
    "features/media/mod.rs",
    "features/media/media_app.rs",
    "alpheus-status/media/popup/mod.rs",
    "alpheus-status/media/popup/line.rs",
    "alpheus-status/media/popup/chosen.rs",
    "alpheus-status/media/popup/media_action.rs",
    "features/media/app.rs",
];

/// The privacy model, which `the_privacy_module_has_no_panicking_path` reads whole.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const PRIVACY_MODEL: [&str; 5] = [
    "alpheus-status/privacy/indicators.rs",
    "alpheus-status/privacy/holders.rs",
    "alpheus-status/privacy/ignoring.rs",
    "alpheus-status/privacy/render_popup.rs",
    "alpheus-status/privacy/mod.rs",
];

/// The camera's model, which the camera's guards read as one text.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const CAMERA_MODEL: [&str; 3] =
    ["alpheus-status/privacy/camera/mod.rs", "alpheus-status/privacy/camera/camera_watch.rs", "alpheus-status/privacy/camera/record.rs"];

/// The camera's two texts among `files`, the model first and then its glue, each under the name the guards print.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub fn camera_texts(files: &[(PathBuf, String)]) -> Vec<(&'static str, String)> {
    let text = |name: &str| files.iter().find(|(p, _)| daemon_path(p) == name).unwrap_or_else(|| panic!("{name}")).1.as_str();
    vec![
        ("alpheus-status/privacy/camera/", CAMERA_MODEL.map(text).concat()),
        ("features/privacy/camera_app.rs", text("features/privacy/camera_app.rs").to_string()),
    ]
}

/// The resources popup's files, which `the_resources_popup_has_no_panicking_path` reads: the model and the glue.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const RESOURCES_FILES: [&str; 8] = [
    "alpheus-popups/resources/mod.rs",
    "alpheus-popups/resources/figure.rs",
    "alpheus-popups/resources/layout.rs",
    "alpheus-popups/resources/popup.rs",
    "alpheus-popups/resources/resources_action.rs",
    "alpheus-popups/resources/series.rs",
    "features/resources/mod.rs",
    "features/resources/app.rs",
];

/// The power menu's files, which `the_power_menu_has_no_panicking_path` reads: the model and the glue.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const POWER_FILES: [&str; 11] = [
    "alpheus-popups/power/mod.rs",
    "alpheus-popups/power/countdown.rs",
    "alpheus-popups/power/keys.rs",
    "alpheus-popups/power/menu.rs",
    "alpheus-popups/power/power_action.rs",
    "alpheus-popups/power/power_entry.rs",
    "alpheus-popups/power/power_row.rs",
    "alpheus-popups/power/refusals.rs",
    "features/power/mod.rs",
    "features/power/app.rs",
    "features/power/power_app.rs",
];

/// The notifications' files that write no log line, which `the_notification_rules_log_nothing` reads: the model in
/// `alpheus-notify` and the glue that logs nothing.
#[allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]
pub const NOTIFY_SILENT: [&str; 39] = [
    "alpheus-notify/notify/mod.rs",
    "alpheus-notify/notify/activation.rs",
    "alpheus-notify/notify/close_reason.rs",
    "alpheus-notify/notify/effect.rs",
    "alpheus-notify/notify/entry.rs",
    "alpheus-notify/notify/notice_tabs.rs",
    "alpheus-notify/notify/shown.rs",
    "alpheus-notify/notify/timeouts.rs",
    "alpheus-notify/notify/center/mod.rs",
    "alpheus-notify/notify/center/closing.rs",
    "alpheus-notify/notify/center/flood.rs",
    "alpheus-notify/notify/center/intake.rs",
    "alpheus-notify/notify/center/queue.rs",
    "alpheus-notify/notify/center/served.rs",
    "alpheus-notify/notify/center/settings.rs",
    "features/notify/mod.rs",
    "alpheus-notify/notify/text.rs",
    "alpheus-status/battery/battery_alerts.rs",
    "alpheus-notify/notify/bubbles.rs",
    "alpheus-notify/dnd.rs",
    "alpheus-notify/lib.rs",
    "alpheus-notify/failed/mod.rs",
    "alpheus-notify/failed/out.rs",
    "alpheus-notify/config_errors/mod.rs",
    "alpheus-notify/config_errors/config_errors_app.rs",
    "alpheus-notify/config_errors/out.rs",
    "alpheus-notify/portal/mod.rs",
    "alpheus-notify/portal/episode.rs",
    "alpheus-notify/portal/login.rs",
    "alpheus-notify/portal/order.rs",
    "features/notify/service/mod.rs",
    "features/notify/service/types.rs",
    "features/notify/service/click.rs",
    "features/notify/service/changed.rs",
    "features/notify/closes.rs",
    "features/notify/panel/mod.rs",
    "features/notify/panel/chosen.rs",
    "features/notify/panel/item.rs",
    "features/notify/panel/panel_action.rs",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder `<tmp>/<unique>/quick` holding `files`, removed on drop.
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(tag: &str, files: &[&str]) -> Self {
            let root = std::env::temp_dir().join(format!("alpheus-files-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for f in files {
                let p = root.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, "").unwrap();
            }
            Fixture(root)
        }
        fn quick(&self) -> PathBuf {
            self.0.join("quick")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_unlisted_sibling_is_returned() {
        let fx = Fixture::new("unlisted", &["quick/mod.rs", "quick/more.rs", "quick/sub/deep.rs"]);
        assert_eq!(folder_fully_listed(&["quick/mod.rs"], &fx.quick(), &[]), ["quick/more.rs", "quick/sub/deep.rs"]);
        assert!(folder_fully_listed(&["quick/mod.rs", "quick/more.rs", "quick/sub/"], &fx.quick(), &[]).is_empty());
    }

    #[test]
    fn an_excluded_file_is_not_returned() {
        let fx = Fixture::new("excluded", &["quick/mod.rs", "quick/more.rs", "quick/sub/deep.rs", "quick/tests.rs", "quick/tests/a.rs"]);
        let excluded = [("quick/more.rs", "runs commands"), ("quick/sub/", "a folder of runners")];
        assert!(folder_fully_listed(&["quick/mod.rs"], &fx.quick(), &excluded).is_empty());
    }

    #[test]
    fn a_nested_folder_is_named_from_its_src() {
        let fx = Fixture::new("nested", &["src/launcher/tools/app.rs", "src/launcher/tools/binds/mod.rs"]);
        let folder = fx.0.join("src/launcher/tools");
        assert_eq!(folder_fully_listed(&["launcher/tools/app.rs"], &folder, &[]), ["launcher/tools/binds/mod.rs"]);
    }

    #[test]
    #[should_panic(expected = "list it or exclude it with a reason")]
    fn a_guard_list_that_forgets_a_file_of_its_folder_fails() {
        listed("features/osd", &[], ["features/osd/mod.rs"]);
    }

    #[test]
    #[should_panic(expected = "has no reason")]
    fn an_exclusion_without_a_reason_panics() {
        let fx = Fixture::new("noreason", &["quick/mod.rs"]);
        folder_fully_listed(&["quick/mod.rs"], &fx.quick(), &[("quick/more.rs", " ")]);
    }

    #[test]
    fn unmatched_entries_names_a_misspelt_entry() {
        let names: Vec<String> = ["timer/mod.rs", "timer/app.rs", "media.rs"].map(String::from).to_vec();
        assert!(unmatched_entries(&["timer/", "media.rs", "timer/mod.rs"], &names).is_empty());
        assert_eq!(unmatched_entries(&["media.rs", "midea.rs"], &names), ["midea.rs"], "a misspelt file");
        assert_eq!(unmatched_entries(&["timer/mod.rs", "timer/ap.rs"], &names), ["timer/ap.rs"], "a misspelt file in a folder");
        assert_eq!(unmatched_entries(&["timers/"], &names), ["timers/"], "a folder with no file");
        let twice: Vec<String> = ["media.rs", "media.rs"].map(String::from).to_vec();
        assert_eq!(unmatched_entries(&["media.rs"], &twice), ["media.rs"], "a file entry matching two files");
    }
}
