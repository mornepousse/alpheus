//! `App`'s methods, file by file: each file holding an `impl App` block has its own row, so a
//! rise in one file cannot hide behind a fall in another. See docs/ARCHITECTURE.md, "When code
//! is tidied".

use super::app_methods;

/// The files with `impl App` methods (daemon-relative path, methods), sorted by path. A row only
/// goes down; a file not listed has none.
pub const APP_METHODS_BY_FILE: &[(&str, usize)] = &[
    ("src/appearance/portal.rs", 3),
    ("src/bar_pointer.rs", 1),
    ("src/features/captures/app/children.rs", 6),
    ("src/features/captures/app/deliver.rs", 5),
    ("src/features/captures/app/flow.rs", 13),
    ("src/features/captures/app/record.rs", 5),
    ("src/features/captures/pick_app/mod.rs", 2),
    ("src/features/captures/screencopy/manager.rs", 1),
    ("src/features/captures/select_app/mod.rs", 4),
    ("src/features/center/app.rs", 3),
    ("src/features/clipboard/app.rs", 15),
    ("src/features/hooks/app.rs", 6),
    ("src/features/launcher/host/mod.rs", 10),
    ("src/features/launcher/surface/draw.rs", 1),
    ("src/features/launcher/surface/mod.rs", 10),
    ("src/features/media/app.rs", 8),
    ("src/features/notes/app.rs", 7),
    ("src/features/notes/paste.rs", 3),
    ("src/features/notes/surface.rs", 9),
    ("src/features/notify/app.rs", 6),
    ("src/features/notify/bubbles_surface.rs", 8),
    ("src/features/notify/panel_app.rs", 6),
    ("src/features/osd/app/surface.rs", 2),
    ("src/features/power/app.rs", 8),
    ("src/features/privacy/app.rs", 4),
    ("src/features/privacy/camera_app.rs", 2),
    ("src/features/processes/app/mod.rs", 6),
    ("src/features/quick/app/act.rs", 10),
    ("src/features/quick/app/center.rs", 1),
    ("src/features/quick/app/mod.rs", 1),
    ("src/features/quick/app/open.rs", 6),
    ("src/features/quick/bt_app.rs", 7),
    ("src/features/resources/app.rs", 4),
    ("src/features/timer/app/controls.rs", 6),
    ("src/features/timer/app/mod.rs", 6),
    ("src/features/timer/app/scheduled.rs", 7),
    ("src/features/tools/app/mod.rs", 14),
    ("src/features/tools/app/reader.rs", 9),
    ("src/features/tray/bridge.rs", 4),
    ("src/features/tray/menu_app.rs", 5),
    ("src/features/wallpaper/app/mod.rs", 12),
    ("src/shell/popup/applier.rs", 2),
    ("src/shell/popup/keyboard.rs", 5),
    ("src/shell/popup/kinds.rs", 2),
    ("src/shell/popup/mod.rs", 6),
    ("src/shell/popup/open.rs", 2),
    ("src/shell/popup/pointer.rs", 1),
    ("src/shell/socket/glue/mod.rs", 1),
    ("src/startup/bus/mod.rs", 10),
    ("src/startup/route/mod.rs", 2),
    ("src/startup/route/outs.rs", 22),
    ("src/startup/route/shield.rs", 1),
    ("src/watch/app.rs", 3),
    ("src/wayland/app/build.rs", 1),
    ("src/wayland/app/mod.rs", 8),
    ("src/wayland/app/surface/placing.rs", 3),
    ("src/wayland/app/surface/surfaces.rs", 4),
    ("src/wayland/input/pointer.rs", 6),
    ("src/wayland/surface_id.rs", 1),
];

/// The methods of each file's `impl App` blocks, files with none left out, sorted by path.
/// `files` are (daemon-relative path, text) pairs; the text is read as production code.
pub fn app_methods_by_file(files: &[(String, String)]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = files
        .iter()
        .map(|(path, text)| (path.clone(), app_methods(&super::production_code_without_comments(text))))
        .filter(|(_, n)| *n > 0)
        .collect();
    out.sort();
    out
}

/// Every `src/` file of the daemon, named from the daemon's root with `/`.
pub fn daemon_sources(daemon: &std::path::Path) -> Vec<(String, String)> {
    super::files_under(&daemon.join("src"))
        .into_iter()
        .map(|(p, t)| (p.strip_prefix(daemon).unwrap().to_string_lossy().replace('\\', "/"), t))
        .collect()
}

/// What differs between the rows and the files, one sentence each; empty when they agree.
pub fn differences(found: &[(String, usize)], rows: &[(&str, usize)]) -> Vec<String> {
    let mut out = Vec::new();
    for (path, n) in found {
        match rows.iter().find(|(p, _)| p == path) {
            None => out.push(format!(
                "{path}: {n} methods on App, not listed: put them on the feature's object (ARCHITECTURE.md, `App` only hands out); \
                 if the file was moved, rename its row"
            )),
            Some((_, row)) if n > row => out.push(format!(
                "{path}: {n} methods on App, over {row}: put it on the feature's object (ARCHITECTURE.md, `App` only hands out)"
            )),
            Some((_, row)) if n < row => out.push(format!("{path}: {n} methods on App, under {row}: lower the row of {path} to {n}")),
            Some(_) => {}
        }
    }
    for (path, row) in rows {
        if !found.iter().any(|(p, _)| p == path) {
            out.push(format!("{path}: listed at {row} but has no method on App: remove the row, or rename it if the file moved"));
        }
    }
    out
}

#[test]
fn methods_are_counted_per_file_and_files_without_any_are_left_out() {
    let files = vec![
        ("src/b.rs".to_string(), "impl App {\n    fn a() {}\n    fn b() {}\n}\n".to_string()),
        (
            "src/a.rs".to_string(),
            "impl App {\n    fn a() {}\n}\n// impl App {\n//     fn c() {}\n// }\n#[cfg(test)]\nmod tests {\n}\n".to_string(),
        ),
        ("src/c.rs".to_string(), "struct X;\n".to_string()),
    ];
    assert_eq!(app_methods_by_file(&files), [("src/a.rs".to_string(), 1), ("src/b.rs".to_string(), 2)]);
}

#[test]
fn a_rise_in_one_file_is_not_hidden_by_a_fall_in_another() {
    let found = vec![("src/a.rs".to_string(), 3), ("src/b.rs".to_string(), 1)];
    let rows = [("src/a.rs", 2), ("src/b.rs", 2)];
    let said = differences(&found, &rows);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("src/a.rs") && said[0].contains("over 2") && said[0].contains("feature's object"));
    assert!(said[1].contains("lower the row of src/b.rs to 1"));
}

#[test]
fn a_file_not_listed_counts_from_zero_and_a_moved_file_leaves_a_stale_row() {
    let found = vec![("src/new.rs".to_string(), 1)];
    let said = differences(&found, &[("src/old.rs", 1)]);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("src/new.rs") && said[0].contains("not listed"));
    assert!(said[1].contains("src/old.rs") && said[1].contains("rename"));
    assert!(differences(&found, &[("src/new.rs", 1)]).is_empty());
}
