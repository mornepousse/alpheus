//! The launcher's box has one drawing: every mode but the Tools mode's own list goes through the
//! command panel (`panel::launcher::render`); the old list view's rows, input line, modes row, help
//! line and preview pane are gone; the edge `render` returns is the one `box_frame` reads.
//!
//! A file of its own: `guardrails.rs` keeps its ceiling.

use std::path::Path;

fn view_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-launcher/src/view")
}

/// The production files directly in `view/`, joined in name order: what `view/mod.rs` held before it
/// became a list of them (the folders below, `panel/`, `sheet/` and `tests/`, are not read here).
fn view_files() -> String {
    let mut files: Vec<_> = std::fs::read_dir(view_dir()).unwrap().flatten().map(|e| e.path()).collect();
    files.retain(|p| p.is_file() && p.extension().is_some_and(|e| e == "rs"));
    files.sort();
    assert!(files.len() >= 9, "the view's files were found: {}", files.len());
    files.iter().map(|p| std::fs::read_to_string(p).unwrap()).collect::<Vec<_>>().join("\n")
}

/// `text` without its comment lines.
fn code(text: &str) -> String {
    text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

/// The body of `fn <name>` in `code`: from its signature to the first line that is a lone `}`.
fn body<'a>(code: &'a str, signature: &str) -> &'a str {
    let at = code.find(signature).unwrap_or_else(|| panic!("{signature} not found"));
    let rest = &code[at..];
    &rest[..rest.find("\n}\n").unwrap_or(rest.len())]
}

#[test]
fn the_launcher_box_has_one_drawing() {
    let view = code(&view_files());
    for gone in ["fn input_row(", "fn modes_row(", "fn help_text(", "fn clips_help(", "fn processes_help(", "fn layout(", "fn mode_spans("]
    {
        assert!(!view.contains(gone), "{gone} is the list view's: it is deleted");
    }
    let render = body(&view, "pub fn render_with(");
    assert!(render.contains("panel::launcher::render(l, b, glyphs)"), "{render}");
    // The list view's rows are the Tools mode's alone: `drawn` is every mode but Tools, its branch
    // returns the panel's sheet, so a list path for another mode would have to sit before it.
    let panel = code(&std::fs::read_to_string(view_dir().join("panel/launcher.rs")).unwrap());
    assert!(body(&panel, "pub(in crate::view) fn drawn(").contains("l.mode != Mode::Tools"), "`drawn` is every mode but Tools");
    let drawn = render.find("panel::launcher::drawn(l)").expect("the panel's branch");
    for list in ["result_row(", "tools_chip("] {
        assert_eq!(render.matches(list).count(), 1, "one list path in render: {render}");
        assert!(render.find(list) > Some(drawn), "{list} is drawn before the panel's branch, for a launcher mode: {render}");
    }
    assert_eq!(render.matches("return ").count(), 3, "the Tools panel, the binds, the launcher's panel: no fourth drawing path: {render}");
    assert!(!render.contains("Edge::"), "render takes its edge from `edge`, the one `box_frame` reads: {render}");
    assert!(!render.contains("preview_lines") && !render.contains("capped_wrap"), "no preview pane: {render}");
    assert!(body(&view, "pub fn edge(").contains("Edge::Shapes"), "every launcher box is drawn in shapes");
    assert!(!body(&view, "pub fn edge(").contains("Edge::Text"), "no box measures its frame to letters");
    assert!(!view.contains("pub panel: bool") && !view.contains("b.panel"), "no second kind of box to tell the drawings apart");
    assert!(!view_dir().join("preview.rs").exists(), "the card's text has one source, `panel/launcher.rs`");
}
