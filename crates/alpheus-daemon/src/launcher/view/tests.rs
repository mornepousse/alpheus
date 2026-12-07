use super::*;

use crate::compositor::Toplevel;

use crate::keys::Key;

use crate::launcher::config::LauncherConfig;

use crate::launcher::desktop::{DesktopAction, DesktopEntry};

use crate::launcher::history::History;

use crate::launcher::scan::Catalog;

use crate::list::{Edge, tail, wrap};

use alpheus_common::theme::{Rgb, Roles};

use std::path::PathBuf;

pub(super) const NOW: u64 = 1_800_000_000;

pub(super) fn app(id: &str, name: &str, generic: Option<&str>, exec: &str) -> DesktopEntry {
    DesktopEntry {
        id: id.into(),
        path: PathBuf::from(format!("/usr/share/applications/{id}")),
        name: name.into(),
        generic_name: generic.map(String::from),
        comment: None,
        keywords: vec![],
        icon: None,
        exec: exec.into(),
        terminal: false,
        startup_wm_class: None,
        actions: vec![],
    }
}

pub(super) fn catalog() -> Catalog {
    let mut firefox = app("org.mozilla.firefox.desktop", "Firefox", Some("Web Browser"), "firefox %u");
    firefox.comment = Some("Browse the World Wide Web with a fast, private and free browser".into());
    firefox.actions = vec![
        DesktopAction { key: "new-window".into(), name: "New Window".into(), exec: "firefox --new-window %u".into() },
        DesktopAction { key: "new-private-window".into(), name: "New Private Window".into(), exec: "firefox --private-window %u".into() },
    ];
    Catalog {
        apps: vec![
            firefox,
            app("org.gnome.Nautilus.desktop", "Files", Some("File Manager"), "nautilus --new-window"),
            app("Alacritty.desktop", "Alacritty", Some("Terminal"), "foot"),
            app("btop.desktop", "btop++", None, "btop"),
        ],
        commands: vec!["btop".into(), "htop".into(), "nvim".into()],
    }
}

pub(super) fn windows() -> Vec<Toplevel> {
    let w = |selector: &str, class: &str, title: &str, workspace: &str| Toplevel {
        selector: selector.into(),
        class: class.into(),
        title: title.into(),
        workspace: workspace.into(),
        focused: false,
        pid: None,
    };
    vec![w("id:1", "Alacritty", "~/projects — zsh", "3"), w("id:2", "firefox", "Web page — Mozilla Firefox", "2")]
}

pub(super) fn launcher() -> Launcher {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    l
}

pub(super) fn keys(l: &mut Launcher, ks: &[Key]) {
    for k in ks {
        l.key(*k);
    }
}

pub(super) fn typed(l: &mut Launcher, text: &str) {
    for c in text.chars() {
        l.key(Key::Char(c));
    }
}

/// The Tools mode's list box on an output of `columns` × 40 cells, as the list view sized it
/// (its snapshots are kept): no modes row, no preview, `rows` lines of results.
pub(super) fn draw(l: &mut Launcher, columns: u16) -> (BoxLayout, Boxed) {
    let room = columns.saturating_sub(2);
    let width = if room >= 97 { 97 } else { room.min(60).max(24.min(columns)) };
    let list_rows = l.config.rows.min(36);
    let b = BoxLayout { columns: width, rows: 4 + list_rows, list_top: 2, list_rows, preview_columns: 0, tabs: true };
    l.set_list_rows(usize::from(b.list_rows));
    let rows = render(l, &b);
    for (i, r) in rows.rows.iter().enumerate() {
        assert_eq!(r.width(), b.columns - 2, "row {i} of {}", snapshot(&rows));
    }
    assert_eq!(rows.rows.len(), usize::from(b.rows) - 2, "the ring's two rows are dropped");
    (b, rows)
}

/// `s`'s own trailing ellipsis, right at the cut point, must survive —
/// only the one `tail` itself adds should ever be stripped.
#[test]
fn tail_strips_exactly_one_ellipsis_not_the_users_own() {
    let s = format!("{}…AAA", "X".repeat(10));
    assert_eq!(tail(&s, 5), "……AAA");
}

/// A "word" that displays as nothing must not force a space around it, nor stand as a line on its own.
#[test]
fn wrap_skips_zero_width_words() {
    assert_eq!(wrap("foo \u{200e} bar", 10), vec!["foo bar".to_string()]);
    assert_eq!(wrap("\u{200e} \u{200f}", 10), Vec::<String>::new(), "only invisible words: no blank line");
}

/// Every string the view shows must have its
/// control characters (`\n`, `\r`, `\t`, other C0/C1) and bidi override marks neutralised
/// before a row is shaped — never shown literally, never breaking the row's width. The
/// mechanism lives in `Grid::write` (controls become spaces; zero-width marks, including
/// bidi overrides, are dropped). `hostile_names_never_misalign_the_panel`'s
/// `check` asserts this for every field its fixture makes hostile at once (window
/// class/title/workspace, command names, action names, app name/generic name/comment, the
/// dmenu prompt and its lines): one combinatorial test instead of one per field.
pub(super) fn assert_no_raw_hostile_characters(rows: &Boxed) {
    const HOSTILE: [char; 6] = ['\n', '\r', '\t', '\u{202e}', '\u{200e}', '\u{2066}'];
    for r in &rows.rows {
        let t = r.text();
        assert!(!t.contains(HOSTILE), "a control character or bidi override leaked into a row: {t:?}");
    }
}

// ---- the clipboard history (clipboard history) ----

pub(super) fn clip_row(id: u64, preview: &str, first: &str, more_lines: usize, pinned: bool) -> crate::clipboard::history::ClipRow {
    crate::clipboard::history::ClipRow { id, preview: preview.into(), first: first.into(), more_lines, pinned }
}

pub(super) fn clip_box(rows: Vec<crate::clipboard::history::ClipRow>) -> Launcher {
    Launcher::for_clipboard(LauncherConfig::default(), rows)
}

#[test]
fn the_card_wipes_its_text_temporaries_and_the_row_text_is_borrowed() {
    let src = include_str!("panel.rs");
    let card = src.split("pub(super) fn draw_card(").nth(1).and_then(|s| s.split("\n}\n").next()).unwrap();
    assert!(card.contains("wipe(&mut cut)") && card.contains("wipe(line)"), "the card must wipe a history row's text temporaries");
    let src = include_str!("panel/launcher.rs");
    assert!(src.contains("Cow::Borrowed(&c.first[..])"), "a history row's text is borrowed, never cloned");
}

// -- The Tools menu --

pub(super) const TOOLS_CFG: &str = r#"
[tools]
builtins = false
[[tools.category]]
name = "Nix"
icon = "N"
[[tools.entry]]
name = "Update"
category = "Nix"
icon = "U"
run = ["x", "update"]
state = ["s"]
[[tools.entry]]
name = "Collect garbage"
category = "Nix"
run = ["x", "gc"]
confirm = true
[[tools.entry]]
name = "Generation"
category = "Nix"
run = ["x", "{choice}"]
choices = ["list", "diff"]
[[tools.entry]]
name = "Pick"
category = "Nix"
run = ["x", "{choice}"]
choices_cmd = ["lines"]
[[tools.entry]]
name = "Lock now"
icon = "L"
run = ["x", "lock"]
"#;

pub(super) fn tools_box(text: &str) -> Launcher {
    use crate::launcher::tools::catalog::{Catalog, Context};
    let config = LauncherConfig::from_text(text).unwrap();
    let catalog = Catalog::build(&config.tools, &Context::default(), &mut |_| {});
    Launcher::for_tools(config, catalog, History::empty(200), NOW)
}

pub(super) fn tool_text(rows: &Boxed) -> Vec<String> {
    rows.rows.iter().map(Grid::text).collect()
}

#[test]
fn tools_root_snapshot() {
    let mut l = tools_box(TOOLS_CFG);
    let (b, rows) = draw(&mut l, 100);
    assert_eq!(b.list_top, 2, "no modes row");
    assert!(rows.rows[0].text().contains("Tools"), "the breadcrumb is the prompt");
    insta::assert_snapshot!("tools_root", snapshot(&rows));
}

#[test]
fn tools_category_snapshot_with_switch_and_chevron() {
    let mut l = tools_box(TOOLS_CFG);
    l.key(Key::Down); // Nix (after "Lock now")
    l.key(Key::Enter);
    let update = l.tools().unwrap().catalog.entries.iter().position(|e| e.name == "Update").unwrap();
    l.adopt_state(update, Some(true));
    let (_, rows) = draw(&mut l, 100);
    insta::assert_snapshot!("tools_category", snapshot_with_shapes(&rows));
    l.adopt_state(update, Some(false));
    let (_, rows) = draw(&mut l, 100);
    assert!(tool_text(&rows).iter().any(|t| t.contains("Update") && t.contains("○ off")), "{}", snapshot(&rows));
    l.adopt_state(update, None);
    let (_, rows) = draw(&mut l, 100);
    assert!(!tool_text(&rows).iter().any(|t| t.contains("off ") || t.contains("ON")), "an unknown state shows no switch");
}

#[test]
fn the_prompt_shows_its_label_the_typed_text_and_its_own_hint() {
    let cfg = "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Ping\"\nrun = [\"ping\", \"{text}\"]\nask = \"Host to ping\"\n";
    let mut l = tools_box(cfg);
    l.key(Key::Enter);
    typed(&mut l, "10.0.0.1");
    let (_, rows) = draw(&mut l, 100);
    let text = tool_text(&rows);
    assert!(text[0].contains("Tools › Ping") && text[0].contains("10.0.0.1"), "breadcrumb and typed text: {text:?}");
    assert!(text.iter().any(|t| t.contains("Host to ping")), "the label is the one row: {text:?}");
    assert!(text.iter().any(|t| t.contains("⏎  Run") && t.contains("Esc  Back")), "the prompt's own hint: {text:?}");
}

#[test]
fn tools_flat_search_snapshot() {
    let mut l = tools_box(TOOLS_CFG);
    typed(&mut l, "gen");
    let (_, rows) = draw(&mut l, 100);
    insta::assert_snapshot!("tools_flat", snapshot(&rows));
    // The category is dim at the right; a choice comes right after its entry.
    let text = tool_text(&rows);
    let at = text.iter().position(|t| t.contains("Generation ") && !t.contains(" · ")).unwrap_or_else(|| panic!("{text:?}"));
    assert!(text[at].trim_end().ends_with("Nix"), "{text:?}");
    assert!(text[at + 1].contains("Generation · list") && text[at + 1].trim_end().ends_with("Nix"), "{text:?}");
}

#[test]
fn tools_breadcrumb_is_cut_from_the_left() {
    let long = "Category with a rather long name indeed";
    let text = format!(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = {long:?}\n[[tools.entry]]\nname = \"An entry with a long name too\"\ncategory = {long:?}\nrun = [\"x\", \"{{choice}}\"]\nchoices = [\"a\"]\n"
    );
    let mut l = tools_box(&text);
    keys(&mut l, &[Key::Enter, Key::Enter]);
    let (b, rows) = draw(&mut l, 100);
    let input = rows.rows[usize::from(b.list_top) - 2].text();
    assert!(input.contains("…") && input.contains("entry with a long name too"), "{input:?}");
    assert!(!input.contains("Tools ›"), "cut from the left, the end kept: {input:?}");
    insta::assert_snapshot!("tools_breadcrumb_cut", snapshot(&rows));
    // And short breadcrumbs are whole.
    let mut l = tools_box(TOOLS_CFG);
    keys(&mut l, &[Key::Down, Key::Enter]);
    let (b, rows) = draw(&mut l, 100);
    assert!(rows.rows[usize::from(b.list_top) - 2].text().contains("Tools › Nix"));
}

#[test]
fn tools_question_snapshot() {
    let mut l = tools_box(TOOLS_CFG);
    keys(&mut l, &[Key::Down, Key::Enter, Key::Down]); // Collect garbage
    l.set_now(std::time::Instant::now());
    assert_eq!(l.key(Key::Enter), crate::launcher::model::Outcome::Asked);
    let (_, rows) = draw(&mut l, 100);
    insta::assert_snapshot!("tools_question", snapshot(&rows));
    assert!(tool_text(&rows).iter().any(|t| t.contains("Collect garbage? ⏎")));
}

#[test]
fn tools_reading_snapshot() {
    let mut l = tools_box(TOOLS_CFG);
    keys(&mut l, &[Key::Down, Key::Enter]);
    select_row(&mut l, "Pick");
    l.key(Key::Enter);
    let (b, rows) = draw(&mut l, 100);
    assert!(l.results.is_empty(), "not selectable");
    assert!(tool_text(&rows).iter().any(|t| t.contains("reading…")));
    insta::assert_snapshot!("tools_reading", snapshot(&rows));
    // Done and empty: "nothing here"; a typed query with no hit: "no match".
    let Some(t) = l.tools() else { panic!() };
    let _ = (t, b);
}

#[test]
fn tools_empty_level_says_nothing_here_and_a_missed_search_no_match() {
    let mut l = tools_box("[tools]\nbuiltins = false\n");
    let (_, rows) = draw(&mut l, 100);
    assert!(tool_text(&rows).iter().any(|t| t.contains("nothing here")), "{}", snapshot(&rows));
    let mut l = tools_box(TOOLS_CFG);
    typed(&mut l, "zzzz");
    let (_, rows) = draw(&mut l, 100);
    assert!(tool_text(&rows).iter().any(|t| t.contains("no match")), "{}", snapshot(&rows));
}

#[test]
fn tools_help_rows() {
    let mut l = tools_box(TOOLS_CFG);
    let (_, rows) = draw(&mut l, 100);
    assert!(tool_text(&rows).iter().any(|t| t.contains("⏎  Open    Esc  Close")), "{}", snapshot(&rows));
    assert!(!tool_text(&rows).iter().any(|t| t.contains("⌫") || t.contains("Back")), "← does nothing at the root");
    keys(&mut l, &[Key::Down, Key::Enter]);
    let (_, rows) = draw(&mut l, 100);
    assert!(tool_text(&rows).iter().any(|t| t.contains("⏎  Open    ←   Esc  Back")), "{}", snapshot(&rows));
    assert!(!tool_text(&rows).iter().any(|t| t.contains("Close")));
}

#[test]
fn the_help_row_of_an_apps_origin_root_offers_backspace_to_all() {
    use crate::launcher::tools::catalog::{Catalog, Context};
    let config = LauncherConfig::from_text(TOOLS_CFG).unwrap();
    let catalog = Catalog::build(&config.tools, &Context::default(), &mut |_| {});
    let mut l = Launcher::for_apps(config, Vec::new(), History::empty(200), NOW);
    l.set_tools(catalog);
    typed(&mut l, "/");
    let (_, rows) = draw(&mut l, 100);
    assert!(tool_text(&rows).iter().any(|t| t.contains("⏎  Open    ⌫  All    Esc  Close")), "{}", snapshot(&rows));
}

#[test]
fn a_switch_row_cuts_a_long_name_before_the_switch() {
    let name = "A very long entry name that cannot fit at all";
    let text = format!("[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"{name}\"\nrun = [\"x\"]\nstate = [\"s\"]\n");
    let mut l = tools_box(&text);
    l.adopt_state(0, Some(true));
    let (_, rows) = draw(&mut l, 40);
    let line = tool_text(&rows).into_iter().find(|t| t.contains("A very")).unwrap_or_default();
    let (switch, _) = quick::switch(Some(true));
    assert!(line.contains(&format!("…  {switch}")) || line.contains(&format!("… {switch}")), "{line:?}");
    assert!(!line.contains("all"), "the name is cut, not drawn over the switch: {line:?}");
}

#[test]
fn a_click_on_a_tools_row_maps_to_it() {
    let mut l = tools_box(TOOLS_CFG);
    let (b, _) = draw(&mut l, 100);
    assert_eq!(hit(&l, &b, 5, b.list_top + 1, 0), Some(Click::Result(1)));
    assert_eq!(hit(&l, &b, 5, b.list_top + 9, 0), Some(Click::Inside), "below the last row");
}

/// Selects the row named `name` (the model's keys only).
pub(super) fn select_row(l: &mut Launcher, name: &str) {
    let at = (0..l.results.len())
        .find(|&i| matches!(l.results[i].source, Source::Tool(r) if l.tool_rows()[r].text == name))
        .unwrap_or_else(|| panic!("{name}"));
    l.key(Key::Home);
    for _ in 0..at {
        l.key(Key::Down);
    }
}

// --- the kill list ---

pub(super) fn kill_box() -> Launcher {
    use crate::launcher::processes::ProcRow;
    let row = |pid, name: &str, cmdline: &str, rss_kb, cpu_pct| ProcRow {
        pid,
        start: 1,
        name: name.into(),
        cmdline: cmdline.into(),
        rss_kb,
        cpu_pct,
    };
    Launcher::for_processes(
        LauncherConfig::default(),
        vec![
            row(4242, "firefox", "/nix/store/x-firefox/bin/firefox --new-window", 151_552, Some(12.3)),
            row(77, "sleep", "sleep 600", 640, None),
            row(9, "browser", "", 2_097_152, Some(0.0)),
        ],
    )
}

// --- the Super+X panel's root (today's rows until the panel's own) ---

/// Every built-in shown but "Stop recording".
pub(super) fn every_builtin() -> crate::launcher::tools::catalog::Context {
    crate::launcher::tools::catalog::Context {
        quick: true,
        notifications: true,
        timer: true,
        keep_awake: true,
        night_light: true,
        lock: true,
        session: true,
        reload: true,
        shield: true,
        clipboard: true,
        diagnostics: true,
        nmap: true,
        usb_reset: true,
        shutdown: true,
        shutdown_left: None,
        captures: true,
        recording: false,
        annotate: true,
        ocr: true,
        record: true,
        wallpaper: false,
        binds: true,
    }
}

/// A `--tools` open of `text`'s launcher.toml with every built-in, its panel opened in the room a
/// 232×49 output leaves, and the box `tools_layout` sizes for it.
pub(super) fn panel_box(text: &str) -> (Launcher, BoxLayout) {
    use crate::launcher::tools::catalog::Catalog;
    let config = LauncherConfig::from_text(text).unwrap();
    let catalog = Catalog::build(&config.tools, &every_builtin(), &mut |_| {});
    let mut l = Launcher::for_tools(config, catalog, History::empty(200), NOW);
    let (columns, rows) = panel_room(232, 49);
    l.open_panel(columns, rows);
    let b = tools_layout(232, 49, l.panel_size().expect("the panel is opened"));
    l.set_list_rows(model_rows(&l, &b));
    (l, b)
}

/// Wi-Fi and the USB reset pinned at the root, where their capsules show.
pub(super) const PINNED: &str = "[tools]\nroot = [\"quick.wifi\", \"diag.usb_reset\"]\n";

/// The letter capsules on the list's rows: not the search field's, not the footer's.
pub(super) fn capsules(b: &Boxed) -> Vec<&Shape> {
    b.shapes
        .iter()
        .filter(|s| s.kind == ShapeKind::Chip(Tint::Pill) && s.width == 3 && s.rows == 1 && s.row > 0 && s.row + 1 < b.rows.len())
        .collect()
}

pub(super) use super::panel_tests::{MID, draw_in, render_checked};

/// The snapshot, the separators, then the shapes one per line.
pub(super) fn snapshot_with_shapes(b: &Boxed) -> String {
    let shapes: Vec<String> = b
        .shapes
        .iter()
        .map(|s| {
            let glyph = s.glyph.map_or_else(String::new, |(c, _, ink)| format!(" glyph {c:?} in {ink:?}"));
            format!("{:?} at row {} col {} width {} rows {}{glyph}", s.kind, s.row, s.col, s.width, s.rows)
        })
        .collect();
    format!("{}\nseparators: {:?}\n\nshapes:\n{}", snapshot(b), b.separators, shapes.join("\n"))
}

// --- the panel drawn (docs/features/tools-menu.md, "The command panel") ---

/// The list pane's tool tiles: 2 × 3 pill chips (a card's tile is right of the list).
pub(super) fn tiles(b: &Boxed) -> Vec<&Shape> {
    b.shapes.iter().filter(|s| s.kind == ShapeKind::Tile).collect()
}

pub(super) fn switches(b: &Boxed) -> Vec<&Shape> {
    b.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Switch(_))).collect()
}

/// The detail card's shape.
pub(super) fn card(b: &Boxed) -> &Shape {
    b.shapes.iter().find(|s| s.kind == ShapeKind::Card).unwrap_or_else(|| panic!("a detail card: {}", snapshot_with_shapes(b)))
}

/// The text of the card's rows, cut to its columns.
pub(super) fn card_text(b: &Boxed) -> Vec<String> {
    let c = card(b);
    b.rows[c.row..c.row + usize::from(c.rows)]
        .iter()
        .map(|r| r.text().chars().skip(usize::from(c.col)).take(usize::from(c.width)).collect::<String>().trim().to_string())
        .collect()
}

/// The text of every row left of the detail card: the list pane and what is above and below it.
pub(super) fn list_text(b: &Boxed) -> Vec<String> {
    let c = card(b);
    b.rows.iter().map(|r| r.text().chars().take(usize::from(c.col)).collect()).collect()
}

/// Selects the first row of the open tab showing `name`.
pub(super) fn select_tool(l: &mut Launcher, name: &str) {
    let e = entry_named(l, name);
    let at = l.tools().unwrap().panel().unwrap().tools().position(|t| t == e).unwrap_or_else(|| panic!("{name} in the tab"));
    while l.selected != at {
        l.key(if l.selected < at { Key::Down } else { Key::Up });
    }
}

/// The glyphs the tiles of `b` carry (the list's, then the card's), and whether every tile's cells
/// are blank: the painter draws the glyph, centred in the shape.
pub(super) fn tile_glyphs(b: &Boxed) -> (Vec<Option<char>>, bool) {
    let tiles = tiles(b);
    let blank =
        tiles.iter().all(|t| b.rows[t.row..t.row + 2].iter().all(|r| r.text().chars().skip(usize::from(t.col)).take(3).all(|c| c == ' ')));
    (tiles.iter().map(|t| t.glyph.map(|(c, ..)| c)).collect(), blank)
}

#[test]
fn a_user_entry_without_icon_shows_its_category_s_icon() {
    let cfg = "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Nix\"\nicon = \"N\"\n[[tools.entry]]\nname = \"Rebuild\"\ncategory = \"Nix\"\nrun = [\"x\"]\n";
    let (l, b) = panel_box(cfg);
    let rows = draw_in(&l, &b);
    let (glyphs, blank) = tile_glyphs(&rows);
    assert_eq!(glyphs, [Some('N'), Some('N')], "the list's tile and the card's: {}", snapshot_with_shapes(&rows));
    assert!(blank, "the tiles' cells stay blank: {}", snapshot_with_shapes(&rows));
}

#[test]
fn an_entry_s_icon_falls_back_to_its_category_s_then_the_generic_glyph() {
    use crate::launcher::tools::catalog::FOLDER;
    let fallbacks = |cfg: &str| {
        let (l, b) = panel_box(cfg);
        let rows = draw_in(&l, &b);
        tiles(&rows).iter().map(|t| t.glyph.map(|(_, f, _)| f)).collect::<Vec<_>>()
    };
    let nix = "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Nix\"\nicon = \"N\"\n[[tools.entry]]\nname = \"Fire\"\nicon = \"🔥\"\ncategory = \"Nix\"\nrun = [\"x\"]\n";
    assert_eq!(fallbacks(nix), [Some('N'), Some('N')], "the category's icon behind the entry's");
    let root = "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Fire\"\nicon = \"🔥\"\nrun = [\"x\"]\n";
    assert_eq!(fallbacks(root), [Some(FOLDER), Some(FOLDER)], "no category: the generic glyph");
}

#[test]
fn a_user_entry_without_icon_or_category_shows_the_generic_glyph() {
    use crate::launcher::tools::catalog::FOLDER;
    let (l, b) = panel_box("[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Rebuild\"\nrun = [\"x\"]\n");
    let rows = draw_in(&l, &b);
    let (glyphs, blank) = tile_glyphs(&rows);
    assert_eq!(glyphs, [Some(FOLDER), Some(FOLDER)], "the list's tile and the card's: {}", snapshot_with_shapes(&rows));
    assert!(blank, "the tiles' cells stay blank: {}", snapshot_with_shapes(&rows));
}

#[test]
fn panel_home_snapshot() {
    let (l, b) = panel_box("");
    assert_eq!((b.columns, b.rows), (106, 30), "the panel's box on a wide output");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text[0].contains("Search tools"), "the search field first: {text:#?}");
    assert!(text[1].trim().is_empty(), "a blank row under it: {text:#?}");
    assert!(text[2].contains(" All ") && text[2].contains(" Captures "), "the tabs: {text:#?}");
    assert!(text[4].contains("● QUICK SETTINGS"), "no root tool: the first category's label first: {text:#?}");
    insta::assert_snapshot!("panel_home", snapshot_with_shapes(&rows));
}

/// `l` drawn in `b` and painted at `scale` with `roles`, in a surface sized as the host
/// sizes it (`surface::box_frame`, `surface::layout_size`): the pixels (r, g, b), the width, the
/// height and the frame as painted.
pub(super) fn painted(
    fonts: &mut crate::painter::Fonts,
    l: &Launcher,
    b: &BoxLayout,
    scale: i32,
    roles: &Roles,
) -> (Vec<Rgb>, u32, u32, crate::painter::Frame) {
    painted_with(fonts, l, b, scale, roles, true)
}

/// `painted`, the text of its rows left out when `text` is false: the shapes alone (a letter's
/// anti-aliasing leaves faint pixels a pixel outside its cell).
pub(super) fn painted_with(
    fonts: &mut crate::painter::Fonts,
    l: &Launcher,
    b: &BoxLayout,
    scale: i32,
    roles: &Roles,
    text: bool,
) -> (Vec<Rgb>, u32, u32, crate::painter::Frame) {
    use crate::config::DEFAULT_HEIGHT;
    use crate::launcher::surface::{box_frame, layout_size};
    use crate::painter::GridPaint;
    let mut rows = render_checked(l, b);
    if !text {
        let blank = |r: &Grid| {
            let mut g = Grid::empty(r.width());
            g.set_nudge(r.nudge());
            g
        };
        rows.rows = rows.rows.iter().map(blank).collect();
        rows.overlay.clear();
    }
    let e = scale as u32;
    let rh = DEFAULT_HEIGHT * e;
    let advance = fonts.advance(scale);
    let frame = box_frame(fonts, scale, l);
    let (w, h) = layout_size(b, advance, rh, scale, &frame);
    let (w, h) = (w * e, h * e);
    let mut px = vec![0u8; (w * h * 4) as usize];
    fonts.paint_boxed(&rows, roles, &mut px, w, h, rh, scale, FrameInk::Border);
    let frame = frame.fitted(rows.cells(), advance, rh, (w, h));
    (px.chunks(4).map(|p| Rgb(p[2], p[1], p[0])).collect(), w, h, frame)
}

/// The panel's outermost content (the search field's chip at the top, the footer's capsules at
/// the bottom, the chips and the band one cell in at the sides) is as far from the frame on all
/// four sides, within a pixel, at both scales: the frame's margins are measured to shapes there,
/// not to letters (the project's rule: the same visual margin on every side).
#[test]
fn the_panel_s_content_is_as_far_from_the_frame_on_every_side() {
    use crate::config::{DEFAULT_HEIGHT, FontConfig};
    let (mut fonts, _) = crate::painter::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let roles = Roles::default();
    let (bg, line) = (roles.popup_bg, roles.border_over(roles.popup_bg));
    for scale in [1, 2] {
        let (l, b) = panel_box(PINNED);
        let (px, w, h, frame) = painted_with(&mut fonts, &l, &b, scale, &roles, false);
        // Neither the surface nor a line (the frame's stroke, the separators run up to it).
        let content = |x: u32, y: u32| ![bg, line].contains(&px[(y * w + x) as usize]);
        let (st, r) = (frame.stroke, frame.radius);
        // The search field's cursor included: it stays inside the field's chip.
        let xs: Vec<u32> = (st + r..w - st - r).collect();
        let ys = st + r..h - st - r;
        let left = ys.clone().filter_map(|y| (st..w).find(|&x| content(x, y))).min().unwrap() - st;
        let right = (w - st - 1) - ys.filter_map(|y| (0..w - st).rev().find(|&x| content(x, y))).max().unwrap();
        let top = xs.iter().filter_map(|&x| (st..h).find(|&y| content(x, y))).min().unwrap() - st;
        let bottom = (h - st - 1) - xs.iter().filter_map(|&x| (0..h - st).rev().find(|&y| content(x, y))).max().unwrap();
        let margins = [left, right, top, bottom];
        let (lo, hi) = (margins.iter().min().unwrap(), margins.iter().max().unwrap());
        assert!(hi - lo <= 1, "scale {scale}: left {left}, right {right}, top {top}, bottom {bottom} px");
        assert!(*lo > 4 * scale as u32, "scale {scale}: a real margin, not the stroke ({lo} px)");
    }
}

/// Every launcher box measures its frame to shapes, Mod+Space's Tools jump (drawn as a list) too:
/// the frame the box was sized with is the one it is painted and hit with after `/`.
#[test]
fn every_launcher_box_measures_its_frame_to_shapes() {
    use crate::config::{DEFAULT_HEIGHT, FontConfig};
    use crate::launcher::surface::box_frame;
    let (mut fonts, _) = crate::painter::Fonts::load(&FontConfig::default(), DEFAULT_HEIGHT).expect("a monospace font (nix develop)");
    let mut apps = launcher();
    let config = LauncherConfig::from_text(TOOLS_CFG).unwrap();
    apps.set_tools(crate::launcher::tools::catalog::Catalog::build(&config.tools, &every_builtin(), &mut |_| {}));
    typed(&mut apps, "/");
    assert_eq!(apps.mode, Mode::Tools, "the `/` jump");
    for scale in [1, 2] {
        assert_eq!(box_frame(&mut fonts, scale, &launcher()), box_frame(&mut fonts, scale, &panel_box("").0), "scale {scale}");
        assert_eq!(box_frame(&mut fonts, scale, &apps), box_frame(&mut fonts, scale, &launcher()), "scale {scale}: the `/` jump");
    }
    assert_eq!(
        render(&launcher(), &launcher_layout(100, 40, true)).edge,
        Edge::Shapes,
        "the launcher's box is the panel's, drawn in shapes"
    );
    let (l, b) = panel_box("");
    assert_eq!(render(&l, &b).edge, Edge::Shapes);
}

#[test]
fn a_category_tab_snapshot() {
    let (mut l, b) = panel_box("");
    l.key(Key::Tab);
    let rows = draw_in(&l, &b);
    let active: Vec<&Shape> = rows.shapes.iter().filter(|s| s.kind == ShapeKind::Ringed(Tint::AccentContainer)).collect();
    assert_eq!(active.len(), 1, "one active tab: {}", snapshot_with_shapes(&rows));
    assert!(!tool_text(&rows).iter().any(|t| t.contains("PINNED")), "no label on a category tab");
    insta::assert_snapshot!("panel_category", snapshot_with_shapes(&rows));
}

#[test]
fn the_detail_card_of_a_toggle_a_confirm_and_a_choices_tool() {
    let (mut l, b) = panel_box(PINNED);
    // Do not disturb: a toggle with a letter, in its category's section.
    select_tool(&mut l, "Do not disturb");
    let rows = draw_in(&l, &b);
    let text = card_text(&rows);
    assert!(text.iter().any(|t| t == "Do not disturb"), "the name: {text:#?}");
    assert!(text.iter().any(|t| t.starts_with("Quick settings · built-in")), "its category, dim: {text:#?}");
    assert!(text.iter().any(|t| t.starts_with("Turn on/off") && t.ends_with('⏎')), "{text:#?}");
    assert!(text.iter().any(|t| t.starts_with("Quick key") && t.ends_with('d')), "{text:#?}");
    assert!(!text.iter().any(|t| t == "Pinned"), "not pinned: {text:#?}");
    let dnd = entry_named(&l, "Do not disturb");
    l.adopt_state(dnd, Some(true));
    assert!(card_text(&draw_in(&l, &b)).iter().any(|t| t.starts_with("Turn off")), "the state known, the word follows it");
    let name = rows.rows.iter().position(|r| r.text().contains("Turn on/off")).unwrap();
    let c = card(&rows);
    let keys: Vec<&Shape> = rows.shapes.iter().filter(|s| s.row == name && matches!(s.kind, ShapeKind::Chip(_)) && s.col > c.col).collect();
    assert_eq!(keys.len(), 1, "one key capsule: {}", snapshot_with_shapes(&rows));
    assert_eq!(keys[0].col + keys[0].width, c.col + c.width - 2, "at the card's right, inside its padding");
    // Reset USB: a confirm.
    select_tool(&mut l, "Reset USB (xHCI)");
    let rows = draw_in(&l, &b);
    let text = card_text(&rows);
    let confirm = rows.rows.iter().position(|r| r.text().contains("Confirm")).unwrap_or_else(|| panic!("{text:#?}"));
    let keys = rows.shapes.iter().filter(|s| s.row == confirm && matches!(s.kind, ShapeKind::Chip(_)) && s.col > card(&rows).col).count();
    assert_eq!(keys, 2, "Enter twice: {}", snapshot_with_shapes(&rows));
    assert!(text.iter().any(|t| t == "Pinned"), "the hint of a pinned tool: {text:#?}");
    // Schedule shutdown: choices.
    let (mut l, b) = panel_box("");
    l.key(Key::Tab);
    while !l.tools().unwrap().panel().unwrap().tools().any(|t| t == entry_named(&l, "Schedule shutdown")) {
        l.key(Key::Tab);
    }
    select_tool(&mut l, "Schedule shutdown");
    let rows = draw_in(&l, &b);
    let text = card_text(&rows);
    assert!(text.iter().any(|t| t.starts_with("Choose") && t.ends_with('→')), "{text:#?}");
    assert!(!text.iter().any(|t| t.starts_with("Run")), "choosing is what Enter does: {text:#?}");
    assert!(!text.iter().any(|t| t == "Pinned"), "not pinned: {text:#?}");
}

/// The card's rhythm: its tile with the name and the category on its two rows, one blank row, the
/// description, the line, the actions.
#[test]
fn the_detail_card_stacks_its_lines_without_gaps() {
    let (mut l, b) = panel_box(PINNED);
    select_tool(&mut l, "Night light");
    let rows = draw_in(&l, &b);
    let (c, text) = (card(&rows), card_text(&rows));
    let tile = rows
        .shapes
        .iter()
        .find(|s| s.rows == 2 && s.col > c.col)
        .unwrap_or_else(|| panic!("the card's tile: {}", snapshot_with_shapes(&rows)));
    let first = tile.row - c.row;
    let lines: Vec<&str> = text[first..first + 6].iter().map(String::as_str).collect();
    assert_eq!(lines[0], "Night light", "the name on the tile's first row: {text:#?}");
    assert_eq!(lines[1], "Quick settings · built-in", "{text:#?}");
    assert_eq!(lines[2], "", "one blank row: {text:#?}");
    assert_eq!(lines[3], "Turn warmer screen colours on or off", "{text:#?}");
    assert!(lines[4].chars().all(|c| c == '─') && !lines[4].is_empty(), "the line under the description: {text:#?}");
    assert!(lines[5].starts_with("Turn on/off"), "then the actions: {text:#?}");
}

#[test]
fn the_band_covers_both_lines_of_a_row() {
    let (mut l, b) = panel_box(PINNED);
    select_tool(&mut l, "Reset USB (xHCI)");
    let rows = draw_in(&l, &b);
    let bands: Vec<&Shape> = rows.shapes.iter().filter(|s| s.kind == ShapeKind::Band).collect();
    assert_eq!(bands.len(), 1, "{}", snapshot_with_shapes(&rows));
    let band = bands[0];
    assert_eq!(band.rows, 2, "both lines: {band:?}");
    assert!(rows.rows[band.row].text().contains("Reset USB"), "the name on its first line");
    let description = l.tools().unwrap().catalog.entries[entry_named(&l, "Reset USB (xHCI)")].description.clone().unwrap();
    assert!(rows.rows[band.row + 1].text().contains(description.as_ref()), "the description on its second");
    // Under the row's tile and capsule, in the shapes' order.
    let at = rows.shapes.iter().position(|s| std::ptr::eq(s, band)).unwrap();
    let tile = rows.shapes.iter().position(|s| tiles(&rows).iter().any(|t| std::ptr::eq(s, *t)) && s.row == band.row).unwrap();
    assert!(at < tile, "the tile lies on the band");
    // Every cell of the row keeps the surface's background: the band shows through.
    for r in [band.row, band.row + 1] {
        assert!(rows.rows[r].cells().iter().all(|c| c.style.bg == Tint::Bg), "row {r}");
    }
}

/// Sixteen user categories, one entry each.
pub(super) fn many_categories() -> String {
    let mut text = String::from("[tools]\nbuiltins = false\n");
    for k in 0..16 {
        text.push_str(&format!("[[tools.category]]\nname = \"Category {k:02}\"\n"));
        text.push_str(&format!("[[tools.entry]]\nname = \"Entry {k:02}\"\ncategory = \"Category {k:02}\"\nrun = [\"x\"]\n"));
    }
    text
}

#[test]
fn the_active_tab_stays_visible() {
    let (mut l, b) = panel_box(&many_categories());
    let rows = draw_in(&l, &b);
    let strip = rows.rows[2].text();
    assert!(strip.trim_end().ends_with('›') && !strip.contains('‹'), "cut at the right only: {strip:?}");
    l.key(Key::BackTab);
    let rows = draw_in(&l, &b);
    let strip = rows.rows[2].text();
    assert!(strip.contains(" Category 15 "), "the last tab is drawn: {strip:?}");
    assert!(strip.trim_start().starts_with('‹') && !strip.contains('›'), "cut at the left: {strip:?}");
    let active = rows.shapes.iter().find(|s| s.kind == ShapeKind::Ringed(Tint::AccentContainer)).expect("the active pill");
    let label: String = strip.chars().skip(usize::from(active.col)).take(usize::from(active.width)).collect();
    assert_eq!(label, " Category 15 ", "{strip:?}");
    assert!(active.col + active.width <= b.columns - 2);
}

pub(super) const LATE_STATE_CFG: &str = r#"
[tools]
builtins = false
[[tools.category]]
name = "Local"
[[tools.entry]]
name = "A long tool name that reaches its switch's slot"
category = "Local"
run = ["x"]
state = ["s"]
"#;

#[test]
fn a_late_state_fills_its_slot_without_moving_the_row() {
    let name = "A long tool name that reaches its switch's slot";
    let (mut l, b) = panel_box(LATE_STATE_CFG);
    // A box narrow enough for the name to reach the slot.
    let b = BoxLayout { columns: 90, ..b };
    let e = entry_named(&l, name);
    let before = draw_in(&l, &b);
    assert!(switches(&before).is_empty(), "no switch before the state is in");
    l.adopt_state(e, Some(true));
    let after = draw_in(&l, &b);
    assert_eq!(list_text(&before), list_text(&after), "the name and the letter stay where they were");
    let new = switches(&after);
    assert_eq!(new.len(), 1, "{}", snapshot_with_shapes(&after));
    assert_eq!(new[0].kind, ShapeKind::Switch(true));
    let line = &after.rows[new[0].row];
    let cut = line.text();
    assert!(cut.contains('…'), "the long name is cut before the slot: {cut:?}");
    let cells: String = line.cells()[usize::from(new[0].col)..usize::from(new[0].col) + 2].iter().map(|c| c.ch).collect();
    assert_eq!(cells, "  ", "the switch lies on the reserved blank cells: {cut:?}");
    assert!(tiles(&after).iter().any(|t| t.row == new[0].row), "on the tool's first line");
}

#[test]
fn a_hung_state_leaves_the_slot_empty() {
    let name = "A long tool name that reaches its switch's slot";
    let (mut l, b) = panel_box(LATE_STATE_CFG);
    // A box narrow enough for the name to reach the slot.
    let b = BoxLayout { columns: 90, ..b };
    let e = entry_named(&l, name);
    let before = draw_in(&l, &b);
    l.adopt_state(e, None);
    let after = draw_in(&l, &b);
    assert!(switches(&after).is_empty(), "never a guess");
    assert_eq!(list_text(&before), list_text(&after), "the slot stays blank");
}

/// Every shape inside the cells (columns and rows), at home, on a tab, with many tabs, in a small
/// box and scrolled to the last tool.
#[test]
fn nothing_is_drawn_outside_the_box() {
    let check = |l: &Launcher, b: &BoxLayout| {
        let rows = draw_in(l, b);
        assert_eq!(rows.rows.len(), usize::from(b.rows) - 2);
        for s in &rows.shapes {
            assert!(s.col + s.width <= b.columns - 2, "{s:?} past the last column of {b:?}");
            assert!(s.row + usize::from(s.rows) <= rows.rows.len(), "{s:?} past the last row of {b:?}");
            // The panes' shapes stay above the footer's line.
            let footer = rows.rows.len() - 1;
            assert!(s.row == footer || s.row + usize::from(s.rows) < footer, "{s:?} over the footer's line in {b:?}");
        }
    };
    for text in ["", PINNED, &many_categories()] {
        let (mut l, b) = panel_box(text);
        check(&l, &b);
        l.key(Key::End);
        check(&l, &b);
        l.key(Key::Tab);
        check(&l, &b);
        for (columns, output_rows) in [(80, 30), (70, 20), (232, 14)] {
            let small = tools_layout(columns, output_rows, panel_room(columns, output_rows));
            let mut l = panel_box(text).0;
            l.set_list_rows(model_rows(&l, &small));
            check(&l, &small);
            l.key(Key::End);
            check(&l, &small);
        }
    }
}

#[test]
fn the_box_holds_six_tool_rows_when_the_output_allows() {
    for (columns, output_rows) in [(232, 49), (160, 40), (120, 37)] {
        let room = panel_room(columns, output_rows);
        let b = tools_layout(columns, output_rows, room);
        assert!(b.rows <= output_rows * 8 / 10, "{b:?}");
        // Every section label between the tools: the most a pane can lose to them.
        let (l, _) = panel_box(&many_categories());
        let rows = draw_in(&l, &b);
        assert!(tiles(&rows).len() >= 6, "{columns}×{output_rows}: {}", snapshot_with_shapes(&rows));
    }
    // A short output keeps what fits, inside its 80 %.
    let b = tools_layout(232, 20, panel_room(232, 20));
    assert!(b.rows <= 16, "{b:?}");
}

/// The selection below the pane scrolls the list: the selected tool is drawn whole.
#[test]
fn the_list_scrolls_to_keep_the_selection_whole() {
    let (mut l, b) = panel_box("");
    l.key(Key::End);
    let rows = draw_in(&l, &b);
    let band = rows.shapes.iter().find(|s| s.kind == ShapeKind::Band).expect("the last tool is selected and drawn");
    assert_eq!(band.rows, 2);
    let last = l.tools().unwrap().panel().unwrap().tools().last().unwrap();
    let name = l.tools().unwrap().catalog.entries[last].name.clone();
    assert!(rows.rows[band.row].text().contains(name.as_str()), "{}", snapshot_with_shapes(&rows));
    // A click on its row selects it.
    assert_eq!(hit(&l, &b, 5, u16::try_from(band.row).unwrap() + 2, MID), Some(Click::Result(l.selected)));
}

/// A tool listed at the panel's root shows its letter in a capsule at its row's right, drawn over
/// the selection band; its name is cut before it.
#[test]
fn a_root_tool_shows_its_capsule_over_the_band() {
    let (l, b) = panel_box(PINNED);
    let rows = draw_in(&l, &b);
    let caps = capsules(&rows);
    let reset = tool_text(&rows).iter().position(|t| t.contains("Reset USB")).unwrap();
    assert!(caps.iter().any(|c| c.row == reset), "the reset's: {}", snapshot_with_shapes(&rows));
    let wifi = tool_text(&rows).iter().position(|t| t.contains("Wi-Fi")).unwrap();
    let cap = caps.iter().find(|c| c.row == wifi).unwrap_or_else(|| panic!("on Wi-Fi's row: {}", snapshot_with_shapes(&rows)));
    let line = rows.rows[wifi].text();
    let letter: String = line.chars().skip(usize::from(cap.col)).take(3).collect();
    assert_eq!(letter, " w ", "{line:?}");
    let band = rows.shapes.iter().position(|s| s.kind == ShapeKind::Band && s.row == wifi).expect("Wi-Fi is selected");
    let pane = rows.shapes[band];
    assert_eq!(cap.col + cap.width + 1, pane.col + pane.width, "at the row's right, one cell from the band's edge");
    let at = rows.shapes.iter().position(|s| std::ptr::eq(s, *cap)).unwrap();
    assert!(band < at, "the capsule lies on the band");
    // Not after `/`: the letters are text there.
    let mut l = l;
    l.key(Key::Char('/'));
    assert!(capsules(&draw_in(&l, &b)).is_empty());
}

/// The catalog index of the entry named `name`.
pub(super) fn entry_named(l: &Launcher, name: &str) -> usize {
    l.tools().unwrap().catalog.entries.iter().position(|e| e.name == name).unwrap()
}

// --- the panel's search (docs/features/tools-menu.md, "The command panel") ---

/// The rendered row and cell of `text`'s first character, the first time the list (left of the
/// card) or the tab strip shows it.
pub(super) fn find(rows: &Boxed, text: &str) -> (usize, usize) {
    list_text(rows)
        .iter()
        .enumerate()
        .find_map(|(y, t)| t.find(text).map(|at| (y, t[..at].chars().count())))
        .unwrap_or_else(|| panic!("{text:?} in {}", snapshot_with_shapes(rows)))
}

/// The chips on rendered row `y`, left to right: (picked, the text over them).
pub(super) fn chips_on(rows: &Boxed, y: usize) -> Vec<(bool, String)> {
    let mut chips: Vec<&Shape> = rows
        .shapes
        .iter()
        .filter(|s| s.row == y && s.rows == 1 && matches!(s.kind, ShapeKind::Chip(Tint::Pill | Tint::AccentContainer)))
        .collect();
    chips.sort_by_key(|s| s.col);
    let text = rows.rows[y].text();
    chips
        .into_iter()
        .map(|s| {
            let words: String = text.chars().skip(usize::from(s.col)).take(usize::from(s.width)).collect();
            (s.kind == ShapeKind::Chip(Tint::AccentContainer), words.trim().to_string())
        })
        .collect()
}

/// The search lists Schedule shutdown once, its durations as chips on its second line (none
/// picked), under its category's label; → picks the first; the card follows the selection; chips
/// that do not fit are marked at the cut ends.
#[test]
fn fixed_choices_show_as_chips_not_rows() {
    let (mut l, b) = panel_box("");
    typed(&mut l, "/sh");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(!text.iter().any(|t| t.contains("Schedule shutdown · ")), "no choice row: {text:#?}");
    let (y, _) = find(&rows, "Schedule shutdown");
    let chips = chips_on(&rows, y + 1);
    let words: Vec<&str> = chips.iter().map(|(_, w)| w.as_str()).collect();
    assert_eq!(words, ["30 min", "1 h", "1 h 30", "2 h", "3 h"], "{}", snapshot_with_shapes(&rows));
    assert!(chips.iter().all(|(picked, _)| !picked), "no chip picked: {chips:?}");
    assert!(text[..y].iter().rev().find(|t| t.contains('●')).is_some_and(|t| t.contains("● SYSTEM")), "under its label: {text:#?}");
    // A row without chips keeps its description.
    let (wy, _) = find(&rows, "Errors this boot");
    let description = l.tools().unwrap().catalog.entries[entry_named(&l, "Errors this boot")].description.clone().unwrap();
    assert!(chips_on(&rows, wy + 1).is_empty() && text[wy + 1].contains(description.as_ref()), "{text:#?}");
    // On its row, → moves the pick; the card shows the selected tool.
    let shutdown = entry_named(&l, "Schedule shutdown");
    let at = l.results.iter().position(|h| matches!(h.source, Source::Tool(i) if l.tool_rows()[i].id == RowId::Entry(shutdown))).unwrap();
    while l.selected < at {
        l.key(Key::Down);
    }
    l.key(Key::Right);
    let rows = draw_in(&l, &b);
    let (y, _) = find(&rows, "Schedule shutdown");
    let picked: Vec<String> = chips_on(&rows, y + 1).into_iter().filter(|(p, _)| *p).map(|(_, w)| w).collect();
    assert_eq!(picked, ["30 min"]);
    assert!(card_text(&rows).iter().any(|t| t == "Schedule shutdown"), "{:#?}", card_text(&rows));
    insta::assert_snapshot!("panel_search", snapshot_with_shapes(&rows));
    // A click on a search row's name is its result (on a chip, that chip: `a_click_on_a_chip_maps_to_it`).
    let ring = |v: usize| u16::try_from(v + 1).unwrap();
    assert_eq!(hit(&l, &b, ring(8), ring(y), MID), Some(Click::Result(at)));
    assert_eq!(hit(&l, &b, ring(8), ring(y + 1), MID), Some(Click::Chip(at, 0)));
    // A picked chip past the line's end: the line starts further right so it shows.
    let scan = entry_named(&l, "Network scan");
    let (sy, _) = find(&rows, "Network scan");
    let line = list_text(&rows)[sy + 1].trim().to_string();
    assert!(line.ends_with('›') && !line.starts_with('‹'), "more chips at the right: {line:?}");
    l.key(Key::Down);
    assert_eq!(
        l.tool_rows()[match l.results[l.selected].source {
            Source::Tool(i) => i,
            other => panic!("{other:?}"),
        }]
        .id,
        RowId::Entry(scan)
    );
    while l.key(Key::Right) == crate::launcher::model::Outcome::Redraw {}
    let rows = draw_in(&l, &b);
    let (y, _) = find(&rows, "Network scan");
    let chips = chips_on(&rows, y + 1);
    assert_eq!(chips.last().cloned(), Some((true, "Aggressive scan -A (sudo)".to_string())), "{}", snapshot_with_shapes(&rows));
    let line = list_text(&rows)[y + 1].trim().to_string();
    assert!(line.starts_with('‹') && !line.ends_with('›'), "more chips at the left: {line:?}");
}

/// `sh` found in `Schedule shutdown`: those two cells in the accent, the rest of the name not.
#[test]
fn matched_characters_are_accented() {
    let (mut l, b) = panel_box("");
    typed(&mut l, "/sh");
    let rows = draw_in(&l, &b);
    let (y, x) = find(&rows, "Schedule shutdown");
    let styles: Vec<char> = rows.rows[y].styles().chars().collect();
    let (accent, normal) = (Style::ACCENT.code(), Style::NORMAL.code());
    let name: Vec<char> = styles[x..x + "Schedule shutdown".len()].to_vec();
    for (i, c) in name.iter().enumerate() {
        let want = if (9..=10).contains(&i) { accent } else { normal };
        assert_eq!(*c, want, "cell {i} of the name: {name:?}");
    }
    // At home no name is accented.
    let (mut l, b) = panel_box("");
    select_tool(&mut l, "Schedule shutdown");
    let rows = draw_in(&l, &b);
    let (y, x) = find(&rows, "Schedule shutdown");
    let name: String = rows.rows[y].styles().chars().skip(x).take("Schedule shutdown".len()).collect();
    assert!(name.chars().all(|c| c == normal), "{name:?}");
}

/// A click on a tab of the strip is that tab, scrolled or not; between two tabs it is nothing.
#[test]
fn a_click_on_a_tab_maps_to_it() {
    use crate::launcher::tools::panel::Tab;
    let (l, b) = panel_box("");
    let rows = draw_in(&l, &b);
    let (y, x) = find(&rows, " Captures ");
    let captures = l.tools().unwrap().catalog.categories.iter().position(|c| c.name == "Captures").unwrap();
    let tab = l.tools().unwrap().panel().unwrap().tabs.iter().position(|t| *t == Tab::Category(captures)).unwrap();
    let ring = |v: usize| u16::try_from(v + 1).unwrap();
    assert_eq!(y, 2, "the strip's row");
    assert_eq!(hit(&l, &b, ring(x + 1), ring(y), MID), Some(Click::Tab(tab)));
    assert_eq!(hit(&l, &b, ring(x), ring(y), MID), Some(Click::Tab(tab)), "the pill's own edge");
    assert_eq!(hit(&l, &b, ring(x - 1), ring(y), MID), Some(Click::Inside), "the gap before it");
    // A scrolled strip: the last tab drawn is the last tab.
    let (mut l, b) = panel_box(&many_categories());
    l.key(Key::BackTab);
    let strip = draw_in(&l, &b).rows[2].text();
    let (y, x) = (2, strip[..strip.find(" Category 15 ").unwrap()].chars().count());
    let last = l.tools().unwrap().panel().unwrap().tabs.len() - 1;
    assert_eq!(hit(&l, &b, ring(x + 2), ring(y), MID), Some(Click::Tab(last)));
}

#[test]
fn a_pending_question_turns_the_frame_urgent() {
    let mut l = tools_box(TOOLS_CFG);
    assert_eq!(frame_ink(&l), FrameInk::Border);
    keys(&mut l, &[Key::Down, Key::Enter, Key::Down]); // Collect garbage
    l.set_now(std::time::Instant::now());
    assert_eq!(l.key(Key::Enter), crate::launcher::model::Outcome::Asked);
    assert_eq!(frame_ink(&l), FrameInk::Urgent, "while the question is pending");
    let (_, rows) = draw(&mut l, 100);
    let question = tool_text(&rows).into_iter().position(|t| t.contains("Collect garbage? ⏎")).unwrap();
    assert!(rows.rows[question].styles().contains(Style::URGENT.code()), "the question in the urgent tint");
    l.key(Key::Down);
    assert_eq!(frame_ink(&l), FrameInk::Border, "any other key cancels it");
}

#[test]
fn the_footer_hides_letters_when_they_are_not_live() {
    let (mut l, b) = panel_box(PINNED);
    let footer = |l: &Launcher| draw_in(l, &b).rows.last().unwrap().text();
    let live = footer(&l);
    for word in ["⏎", "Run", "→", "Options", "Tab", "Category", "a-z", "Quick key", "Esc", "Close"] {
        assert!(live.contains(word), "{word} in {live:?}");
    }
    l.key(Key::Char('/'));
    assert!(!l.letters_live());
    let typing = footer(&l);
    assert!(!typing.contains("a-z") && !typing.contains("Quick key"), "{typing:?}");
    assert!(typing.contains("Run") && typing.contains("Close"), "{typing:?}");
    // No tool of the tab has a letter: none to offer.
    let (l, b) = panel_box("[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Plain\"\nrun = [\"x\"]\n");
    let none = draw_in(&l, &b).rows.last().unwrap().text();
    assert!(!none.contains("a-z"), "{none:?}");
}

/// A Tools question is asked in the Tools mode only: a confirm tool hit in All moves the box to
/// its level with the question pending, and the frame turns urgent there.
#[test]
fn a_confirm_from_all_asks_in_the_tools_mode_with_an_urgent_frame() {
    use crate::launcher::tools::catalog::{Catalog, Context};
    let config = LauncherConfig::from_text(TOOLS_CFG).unwrap();
    let tools = Catalog::build(&config.tools, &Context::default(), &mut |_| {});
    let mut l = Launcher::for_apps(config, Vec::new(), History::empty(200), NOW);
    l.set_tools(tools);
    typed(&mut l, "collect garbage");
    assert!(matches!(l.selected_hit().map(|h| h.source), Some(Source::Tool(_))));
    assert_eq!(frame_ink(&l), FrameInk::Border);
    l.set_now(std::time::Instant::now());
    l.key(Key::Enter);
    assert_eq!(l.mode, Mode::Tools, "the question lives in the Tools mode");
    assert_eq!(frame_ink(&l), FrameInk::Urgent);
}

// --- the panel's box size (docs/features/tools-menu.md, "The command panel") ---

#[test]
fn the_tools_layout_takes_the_panel_s_size_capped_at_90_and_80_percent() {
    let b = tools_layout(232, 49, (105, 20));
    assert_eq!(
        b,
        BoxLayout { columns: 107, rows: 28, list_top: 2, list_rows: 24, preview_columns: 0, tabs: true },
        "the list and the ring across; the chip, a blank row, the tabs, a line, the panes, a line and the footer down"
    );
    let capped = tools_layout(80, 30, (200, 100));
    assert_eq!((capped.columns, capped.rows), (72, 24), "90 % of the columns, 80 % of the rows");
    assert_eq!((capped.list_top, capped.list_rows, capped.preview_columns), (2, 20, 0));
}

#[test]
fn the_panel_box_fits_a_small_output() {
    let room = panel_room(80, 30);
    let b = tools_layout(80, 30, room);
    assert!(b.columns <= 72 && b.rows <= 24, "at most 90 % × 80 % of the output: {b:?}");
    assert_eq!((b.columns, b.rows), (room.0 + 2, room.1 + 8), "the room fits the box: no cut");
}

#[test]
fn a_narrow_panel_keeps_today_s_width() {
    assert_eq!(tools_layout(232, 49, (40, 30)).columns, BOX_COLUMNS, "never narrower than today's box");
    assert_eq!(super::tools_box(BOX_COLUMNS + 10, 40, (40, 30)).columns, BOX_COLUMNS, "a refit floors the same");
    assert_eq!(tools_layout(50, 49, (40, 30)).columns, 45, "a narrow output still caps at 90 %");
}

#[test]
fn the_panel_is_three_cards_wide_on_a_wide_output() {
    let room = panel_room(232, 49);
    assert_eq!(room.0, 104, "three cards of 34 and their two gaps, not 90 % of the output");
    assert_eq!(tools_layout(232, 49, room).columns, 106, "about 106 cells (spec \"Box\")");
    assert_eq!(panel_room(80, 30).0, 70, "a smaller output: its 90 % cap, less the ring");
}

#[test]
fn a_panel_drawn_in_a_narrower_box_keeps_its_shapes_inside() {
    let (l, b) = panel_box(PINNED);
    assert!(b.columns > 100, "opened wider than the box it is drawn in: {b:?}");
    let narrow = BoxLayout { columns: 100, ..b };
    let rows = draw_in(&l, &narrow);
    assert!(!capsules(&rows).is_empty());
    for s in &rows.shapes {
        assert!(s.col + s.width <= narrow.columns - 2, "{s:?} past the last column of {narrow:?}");
    }
    // Below the split width the list takes the box alone: no card, none of its overlay lines.
    let alone = draw_in(&l, &BoxLayout { columns: 70, ..b });
    assert!(alone.overlay.is_empty() && !alone.shapes.iter().any(|s| s.kind == ShapeKind::Card), "{}", snapshot_with_shapes(&alone));
}

/// The model pages by the tools the pane holds at the panel (two lines each), by its rows elsewhere.
#[test]
fn the_panel_pages_by_its_two_line_tools() {
    let (mut l, b) = panel_box("");
    // Pinned literal for the 232x49 box: 22 lines and a half of pane, i.e. 176 + 4 = 180
    // eighths; a tool takes 16 and a gap of 3 (ITEM_GAP) follows it: (180 + 3) / 19 = 9.
    // A section label takes no tool's place here: it only shifts what is drawn.
    let tools = 9;
    assert_eq!(model_rows(&l, &b), tools);
    l.key(Key::PageDown);
    assert_eq!(l.selected, tools);
    let apps = launcher();
    let b = launcher_layout(232, 49, true);
    assert_eq!(model_rows(&apps, &b), (pane_lines(&b) / 2).min(usize::from(apps.config.rows)), "two lines a row, `rows` the cap");
}

/// A box drawn shorter than planned (a size the compositor imposed) fits the model to it: the USB
/// reset, cut off there, draws no capsule and its letter `x` starts the search.
#[test]
fn a_letter_follows_the_box_drawn() {
    let (mut l, b) = panel_box(PINNED);
    // The ring and chrome, then four lines: Pinned's label and Wi-Fi, the USB reset cut off.
    let short = BoxLayout { rows: 7 + 4, ..b };
    fit(&mut l, &short);
    assert_eq!(capsules(&draw_in(&l, &short)).len(), 1, "Wi-Fi's capsule only");
    let o = l.key(Key::Char('x'));
    assert!(!matches!(o, crate::launcher::model::Outcome::Activate(_)), "{o:?}");
    assert_eq!(l.query, "x");
}

/// The search field keeps the `Super` `X` capsules while its chip has room for them beside the
/// magnifier and the placeholder: a 60-column box shows them, a 59-column one does not.
#[test]
fn the_super_x_capsules_need_room_in_the_search_field() {
    let (l, b) = panel_box("");
    let keys = |columns: u16| {
        let boxed = render(&l, &BoxLayout { columns, ..b });
        // The search field's row, in the ring's coordinates.
        boxed.shapes.iter().filter(|s| s.row == 0 && s.kind == ShapeKind::Key(Tint::Selection)).count()
    };
    assert_eq!(keys(60), 2);
    assert_eq!(keys(59), 0);
}

// --- the panel's cleanup ---

/// Opens the tab that lists `name`, from All.
pub(super) fn tab_with(l: &mut Launcher, name: &str) {
    let e = entry_named(l, name);
    l.key(Key::Tab);
    while !l.tools().unwrap().panel().unwrap().tools().any(|t| t == e) {
        l.key(Key::Tab);
    }
}

/// A level below the root (the choices of Schedule shutdown) lists its rows on one line each in
/// the list pane and keeps the entry's detail card at the right; a click on the card is no row.
#[test]
fn a_level_below_keeps_the_detail_card() {
    let (mut l, b) = panel_box("");
    tab_with(&mut l, "Schedule shutdown");
    select_tool(&mut l, "Schedule shutdown");
    l.key(Key::Enter);
    let shutdown = entry_named(&l, "Schedule shutdown");
    assert_eq!(l.tools().unwrap().level(), crate::launcher::tools::nav::Level::Choices { entry: shutdown });
    let rows = draw_in(&l, &b);
    let text = card_text(&rows);
    assert!(text.iter().any(|t| t == "Schedule shutdown"), "the entry's card: {}", snapshot_with_shapes(&rows));
    let list = list_text(&rows);
    let first = list.iter().position(|t| t.contains("30 min")).unwrap_or_else(|| panic!("{list:#?}"));
    assert!(list[first + 1].contains("1 h"), "one line per choice: {list:#?}");
    let c = card(&rows);
    let band = rows.shapes.iter().find(|s| s.kind == ShapeKind::Band).expect("the selected choice");
    assert!(band.col + band.width <= c.col, "the band stays left of the card: {band:?} {c:?}");
    let ring = |v: usize| u16::try_from(v + 1).unwrap();
    assert_eq!(hit(&l, &b, ring(usize::from(c.col) + 3), ring(first), MID), Some(Click::Inside), "the card is no row");
    assert_eq!(hit(&l, &b, ring(4), ring(first), MID), Some(Click::Result(0)));
}

/// A pinned tool's card says `Pinned` on a category tab too.
#[test]
fn the_pinned_hint_shows_on_a_category_tab() {
    let (mut l, b) = panel_box(PINNED);
    tab_with(&mut l, "Reset USB (xHCI)");
    select_tool(&mut l, "Reset USB (xHCI)");
    let text = card_text(&draw_in(&l, &b));
    assert!(text.iter().any(|t| t == "Pinned"), "{text:#?}");
}

/// The rows of the list pane that hold a section label.
pub(super) fn label_rows(rows: &Boxed) -> Vec<usize> {
    list_text(rows)
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            let t = t.trim_start();
            t.starts_with('●') || t.starts_with("PINNED") || t.starts_with("RECENT")
        })
        .map(|(y, _)| y)
        .collect()
}

/// Whatever the selection, a section label is drawn only with its first tool under it.
#[test]
fn a_section_label_never_sits_alone_at_the_bottom() {
    let (mut l, b) = panel_box(PINNED);
    loop {
        let rows = draw_in(&l, &b);
        let tiles: Vec<usize> = tiles(&rows).iter().filter(|s| s.col < card(&rows).col).map(|s| s.row).collect();
        for y in label_rows(&rows) {
            assert!(tiles.contains(&(y + 1)), "the label on row {y} with no tool under it: {}", snapshot_with_shapes(&rows));
        }
        if l.key(Key::Down) != crate::launcher::model::Outcome::Redraw {
            break;
        }
    }
}

/// A blank row sets the search field apart from the tab strip under it (the P1 render's gap): no
/// shape and no text between them.
#[test]
fn a_blank_row_lies_between_the_search_field_and_the_tabs() {
    let (l, b) = panel_box(PINNED);
    let rows = draw_in(&l, &b);
    let field = rows.shapes.iter().find(|s| s.row == 0 && s.kind == ShapeKind::Ringed(Tint::Pill)).expect("the search field");
    let all = rows.shapes.iter().find(|s| s.kind == ShapeKind::Ringed(Tint::AccentContainer)).expect("the open tab");
    assert_eq!(all.row, field.row + 2, "{}", snapshot_with_shapes(&rows));
    assert!(rows.rows[1].text().trim().is_empty(), "{:?}", rows.rows[1].text());
    assert!(rows.shapes.iter().all(|s| s.row != 1), "{}", snapshot_with_shapes(&rows));
}

/// A cut strip that starts at the first tab draws it flush, with no room kept for a `‹`.
#[test]
fn a_cut_strip_starts_flush_at_the_first_tab() {
    let (l, b) = panel_box(&many_categories());
    let rows = draw_in(&l, &b);
    let pills: Vec<&Shape> = rows.shapes.iter().filter(|s| s.row == 2 && matches!(s.kind, ShapeKind::Ringed(_))).collect();
    let first = pills.iter().map(|s| s.col).min().unwrap();
    let field = rows.shapes.iter().find(|s| s.row == 0 && s.kind == ShapeKind::Ringed(Tint::Pill)).expect("the search field");
    assert_eq!(first, field.col, "flush with the search field: {}", snapshot_with_shapes(&rows));
}

/// On a search row with chips and none picked, Enter opens the choices: the footer says Open.
#[test]
fn the_footer_says_open_on_an_unpicked_chip_row() {
    let (mut l, b) = panel_box("");
    typed(&mut l, "/schedule");
    let footer = |l: &Launcher| draw_in(l, &b).rows.last().unwrap().text();
    let unpicked = footer(&l);
    assert!(unpicked.contains("Open") && !unpicked.contains("Run"), "{unpicked:?}");
    l.key(Key::Right);
    let picked = footer(&l);
    assert!(picked.contains("Run") && !picked.contains("Open"), "{picked:?}");
}

/// A click on a chip is that chip of that result; elsewhere on the chip line, the result.
#[test]
fn a_click_on_a_chip_maps_to_it() {
    let (mut l, b) = panel_box("");
    typed(&mut l, "/schedule");
    let rows = draw_in(&l, &b);
    let (y, _) = find(&rows, "Schedule shutdown");
    let ring = |v: usize| u16::try_from(v + 1).unwrap();
    let mut chips: Vec<&Shape> =
        rows.shapes.iter().filter(|s| s.row == y + 1 && s.rows == 1 && matches!(s.kind, ShapeKind::Chip(_))).collect();
    chips.sort_by_key(|s| s.col);
    assert_eq!(chips.len(), 5, "{}", snapshot_with_shapes(&rows));
    for (k, c) in chips.iter().enumerate() {
        assert_eq!(hit(&l, &b, ring(usize::from(c.col) + 1), ring(y + 1), MID), Some(Click::Chip(0, k)), "chip {k}");
    }
    let past = chips.last().map(|c| c.col + c.width + 2).unwrap();
    assert_eq!(hit(&l, &b, ring(usize::from(past)), ring(y + 1), MID), Some(Click::Result(0)));
}

// --- the Keybindings level (docs/features/tools-menu.md, "Keybindings") ---

use crate::launcher::tools::binds::{Bind, Binds};

/// Invented bindings in three groups: General, Windows, Desktops.
pub(super) fn three_groups() -> Binds {
    let bind = |combo: &str, description: &str, command: &str, group: usize, file: usize| Bind {
        combo: combo.into(),
        description: description.into(),
        command: command.into(),
        group,
        file,
    };
    Binds {
        groups: vec!["General".into(), "Windows".into(), "Desktops".into()],
        binds: vec![
            bind("Super+Return", "Open a terminal", "spawn,foo-term", 0, 0),
            bind("Super+B", "Run browser", "spawn,browser --new-window", 0, 0),
            bind("Super+Q", "Close window", "killclient", 1, 0),
            bind("Super+F", "Toggle fullscreen", "togglefullscreen", 1, 0),
            bind("Super+Shift+Left", "Move window left", "exchange_client,left", 1, 1),
            bind("Super+1", "Go to desktop 1", "view,1", 2, 1),
            bind("Super+2", "Go to desktop 2", "view,2", 2, 1),
            bind("Super+Shift+1", "Send to desktop 1", "tag,1", 2, 1),
        ],
        files: vec!["config.conf".into(), "keys.conf".into()],
        not_understood: 0,
        found: true,
        cut: Default::default(),
    }
}

/// The panel's box at the Keybindings level on `binds`, opened from its built-in.
pub(super) fn binds_panel(binds: Binds) -> (Launcher, BoxLayout) {
    binds_panel_on(binds, 232)
}

/// `binds_panel` on an output `columns` cells wide (49 rows).
pub(super) fn binds_panel_on(binds: Binds, columns: u16) -> (Launcher, BoxLayout) {
    use crate::launcher::tools::catalog::{BUILTINS, Catalog, EntryKind};
    let config = LauncherConfig::from_text("").unwrap();
    let catalog = Catalog::build(&config.tools, &every_builtin(), &mut |_| {});
    let mut l = Launcher::for_tools(config, catalog, History::empty(200), NOW);
    let (c, r) = panel_room(columns, 49);
    l.open_panel(c, r);
    let b = tools_layout(columns, 49, l.panel_size().expect("the panel is opened"));
    l.set_list_rows(model_rows(&l, &b));
    let t = l.tools().unwrap();
    let e = t.catalog.entries.iter().position(|e| matches!(e.kind, EntryKind::Builtin(b) if BUILTINS[b].id == "tools.binds")).unwrap();
    l.selected = l.results.iter().position(|h| matches!(h.source, Source::Tool(i) if l.tool_rows()[i].id == RowId::Entry(e))).unwrap();
    assert_eq!(l.key(Key::Enter), crate::launcher::model::Outcome::OpenBinds);
    l.open_binds(binds);
    fit(&mut l, &b);
    (l, b)
}

#[test]
fn binds_all_snapshot() {
    let (l, b) = binds_panel(three_groups());
    assert_eq!((b.columns, b.rows), (106, 30), "the panel's box, kept below its root");
    let rows = draw_in(&l, &b);
    let text = tool_text(&rows);
    assert!(text[2].contains(" All ") && text[2].contains(" General ") && text[2].contains(" Desktops "), "the tabs: {text:#?}");
    assert!(text[4].contains("GENERAL"), "the first group's label first: {text:#?}");
    assert!(text.iter().any(|t| t.contains("Super+Return") && t.contains("Open a terminal")), "{text:#?}");
    assert!(text.iter().any(|t| t.contains("spawn,foo-term")), "the command, under it: {text:#?}");
    let card = card_text(&rows);
    assert!(card.iter().any(|t| t == "Super+Return"), "the combo: {card:#?}");
    assert!(card.iter().any(|t| t == "General"), "the group: {card:#?}");
    assert!(card.iter().any(|t| t == "Command"), "{card:#?}");
    assert!(card.iter().any(|t| t == "From config.conf"), "the file, by name only: {card:#?}");
    let footer = &text[text.len() - 1];
    assert!(footer.contains("Tab  Group") && footer.contains("type to search") && footer.contains("Esc  Back"), "{footer}");
    insta::assert_snapshot!("binds_all", snapshot_with_shapes(&rows));
}

#[test]
fn binds_group_tab_snapshot() {
    let (mut l, b) = binds_panel(three_groups());
    l.key(Key::Tab);
    l.key(Key::Tab);
    let rows = draw_in(&l, &b);
    let active: Vec<&Shape> = rows.shapes.iter().filter(|s| s.kind == ShapeKind::Chip(Tint::AccentContainer)).collect();
    assert_eq!(active.len(), 1, "one active tab: {}", snapshot_with_shapes(&rows));
    let list = list_text(&rows);
    assert!(!list.iter().any(|t| t.contains("WINDOWS")), "no label on a group's tab: {list:#?}");
    assert!(list.iter().any(|t| t.contains("Close window")) && !list.iter().any(|t| t.contains("Open a terminal")), "{list:#?}");
    insta::assert_snapshot!("binds_group_tab", snapshot_with_shapes(&rows));
}

#[test]
fn binds_search_snapshot() {
    let (mut l, b) = binds_panel(three_groups());
    typed(&mut l, "desk");
    let rows = draw_in(&l, &b);
    let list = list_text(&rows);
    assert!(list.iter().any(|t| t.contains("DESKTOPS")), "the results under their group: {list:#?}");
    assert!(list.iter().any(|t| t.contains("Go to desktop 1")), "{list:#?}");
    assert!(!list.iter().any(|t| t.contains("Close window")), "{list:#?}");
    insta::assert_snapshot!("binds_search", snapshot_with_shapes(&rows));
}

#[test]
fn binds_not_understood_and_empty_lines() {
    let mut binds = three_groups();
    binds.not_understood = 3;
    let (l, b) = binds_panel(binds);
    let rows = draw_in(&l, &b);
    let y = rows.rows.iter().position(|r| r.text().contains("3 lines not understood")).expect("the note under the list");
    let at = rows.rows[y].text().find("3 lines").unwrap();
    let col = rows.rows[y].text()[..at].chars().count();
    assert_eq!(rows.rows[y].styles().chars().nth(col), Some('m'), "dim");
    assert!(y + 3 >= rows.rows.len() - 1, "at the list's foot: row {y}");

    let mut one = three_groups();
    one.not_understood = 1;
    let (l, b) = binds_panel(one);
    assert!(tool_text(&draw_in(&l, &b)).iter().any(|t| t.contains("1 line not understood")));
    let (l, b) = binds_panel(three_groups());
    assert!(!tool_text(&draw_in(&l, &b)).iter().any(|t| t.contains("not understood")), "nothing skipped: no note");

    let (l, b) = binds_panel(Binds::default());
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|t| t.contains("No keybindings found")), "{text:#?}");
    let (mut l, b) = binds_panel(three_groups());
    typed(&mut l, "zzzz");
    let text = tool_text(&draw_in(&l, &b));
    assert!(text.iter().any(|t| t.contains("no match")), "{text:#?}");
    assert!(!text.iter().any(|t| t.contains("No keybindings found")), "{text:#?}");
}

#[test]
fn the_binds_detail_card_shows_the_whole_command() {
    let mut binds = three_groups();
    let words: Vec<String> = (0..25).map(|i| format!("arg-{i:03}")).collect();
    let command = format!("spawn,foo-term {}", words.join(" "));
    assert!(command.len() >= 200, "{}", command.len());
    binds.binds[0].command = command;
    let (l, b) = binds_panel(binds);
    let rows = draw_in(&l, &b);
    let card = card_text(&rows).join(" ");
    for w in &words {
        assert!(card.contains(w.as_str()), "{w} in the card: {card}");
    }
    assert!(!card.contains('…'), "never cut: {card}");
}

/// With one group, All is the only tab: no strip is drawn and its row is no tab to click.
#[test]
fn one_group_draws_no_tab_strip() {
    let mut one = three_groups();
    one.groups.truncate(1);
    one.binds.iter_mut().for_each(|b| b.group = 0);
    let (l, b) = binds_panel(one);
    let rows = draw_in(&l, &b);
    assert!(!rows.rows[2].text().contains(" All "), "{}", snapshot(&rows));
    assert!(!rows.shapes.iter().any(|s| s.row == 2), "no pill on the tabs' row: {}", snapshot_with_shapes(&rows));
    for x in 0..b.columns {
        assert_ne!(hit(&l, &b, x, 3, MID), Some(Click::Tab(0)), "column {x}");
    }
    // The control: three groups draw it.
    let (l, b) = binds_panel(three_groups());
    assert!(draw_in(&l, &b).rows[2].text().contains(" All "));
}

/// A card with no room for one line of the command draws no `Command` label either.
#[test]
fn a_card_without_room_for_the_command_has_no_label() {
    let (_, b) = binds_panel(three_groups());
    let card = |rows: usize| {
        let mut grid: Vec<Grid> = (0..12).map(|_| blank(&b)).collect();
        binds::bind_card(&three_groups(), 0, (0, 60), (0, rows), &mut grid, &mut Vec::new());
        grid.iter().map(|g| g.text().trim().to_string()).collect::<Vec<_>>()
    };
    let roomy = card(9);
    let at = roomy.iter().position(|t| t == "Command").unwrap_or_else(|| panic!("{roomy:#?}"));
    assert!(roomy[at + 1].contains("spawn"), "the label, then a line of the command: {roomy:#?}");
    let tight = card(8);
    assert!(!tight.iter().any(|t| t == "Command" || t.contains("spawn")), "{tight:#?}");
    assert!(tight.iter().any(|t| t.starts_with("From ")), "the file's line kept: {tight:#?}");
}

#[test]
fn a_click_on_a_bind_tab_opens_it() {
    let (mut l, b) = binds_panel(three_groups());
    let rows = draw_in(&l, &b);
    let y = 2;
    let x = rows.rows[y].text().find("Windows").map(|i| rows.rows[y].text()[..i].chars().count()).expect("the Windows tab");
    // Ring coordinates: one more than the drawn row and column.
    let click = hit(&l, &b, u16::try_from(x + 1).unwrap(), u16::try_from(y + 1).unwrap(), MID);
    assert_eq!(click, Some(Click::Tab(2)));
    assert_eq!(l.click_tab(2), crate::launcher::model::Outcome::Redraw);
    assert_eq!(l.tools().unwrap().bind_tab(), 2);
    let list = list_text(&draw_in(&l, &b));
    assert!(list.iter().any(|t| t.contains("Close window")) && !list.iter().any(|t| t.contains("Open a terminal")), "{list:#?}");
    // A bind's first line is its result.
    let y = rows_with(&draw_in(&l, &b), "Toggle fullscreen");
    assert_eq!(hit(&l, &b, 5, u16::try_from(y + 1).unwrap(), MID), Some(Click::Result(1)));
}

/// The first rendered row showing `text`.
pub(super) fn rows_with(rows: &Boxed, text: &str) -> usize {
    rows.rows.iter().position(|r| r.text().contains(text)).unwrap_or_else(|| panic!("{text}: {}", snapshot(rows)))
}

#[test]
fn nothing_of_the_binds_level_is_drawn_outside_the_box() {
    let mut binds = three_groups();
    let long = "x".repeat(300);
    binds.binds[0].combo = format!("Super+Ctrl+Alt+Shift+{long}");
    binds.binds[0].description = format!("described {long}");
    binds.binds[0].command = long.clone();
    binds.groups[1] = format!("Group {long}");
    binds.files[0] = format!("{long}.conf");
    for columns in [232, 90, 64] {
        let (l, b) = binds_panel_on(binds.clone(), columns);
        let rows = draw_in(&l, &b);
        let (w, h) = (usize::from(b.columns - 2), rows.rows.len());
        for s in &rows.shapes {
            assert!(usize::from(s.col) + usize::from(s.width) <= w && s.row + usize::from(s.rows) <= h, "{columns}: {s:?} in {w}×{h}");
        }
        // No list row's text runs past the list pane: into the card's ring and inner margin (its
        // first two columns, always blank), or past the pane's end when the box has no card.
        let g = panel::geometry(&b);
        let card = rows.shapes.iter().find(|s| s.kind == ShapeKind::Card).map(|c| usize::from(c.col) + 2);
        for y in g.pane_top..g.pane_top + g.pane_rows {
            let text = rows.rows[y].text();
            let end = card.unwrap_or_else(|| text.chars().count());
            let gap: String = text.chars().take(end).skip(usize::from(g.list.1)).collect();
            assert!(gap.trim().is_empty(), "{columns}: row {y} past the list: {gap:?}\n{}", snapshot(&rows));
        }
    }
}
