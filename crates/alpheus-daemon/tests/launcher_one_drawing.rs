//! The launcher's box has one drawing: every mode but the Tools mode's own list goes through the
//! command panel (`panel::launcher_render`); the old list view's rows, input line, modes row, help
//! line and preview pane are gone; the edge `render` returns is the one `box_frame` reads.
//!
//! A file of its own: `guardrails.rs` keeps its ceiling.

use std::path::Path;

fn view_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/launcher/view")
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
    let view = code(&std::fs::read_to_string(view_dir().with_extension("rs")).unwrap());
    for gone in ["fn input_row(", "fn modes_row(", "fn help_text(", "fn clips_help(", "fn processes_help(", "fn layout(", "fn mode_spans("]
    {
        assert!(!view.contains(gone), "{gone} is the list view's: it is deleted");
    }
    let render = body(&view, "pub fn render(");
    assert!(render.contains("panel::launcher_render(l, b)"), "{render}");
    assert!(!render.contains("Edge::"), "render takes its edge from `edge`, the one `box_frame` reads: {render}");
    assert!(!render.contains("preview_lines") && !render.contains("capped_wrap"), "no preview pane: {render}");
    assert!(body(&view, "pub fn edge(").contains("Edge::Shapes"), "every launcher box is drawn in shapes");
    assert!(!body(&view, "pub fn edge(").contains("Edge::Text"), "no box measures its frame to letters");
    assert!(!view.contains("pub panel: bool") && !view.contains("b.panel"), "no second kind of box to tell the drawings apart");
    assert!(!view_dir().join("preview.rs").exists(), "the card's text has one source, `panel/launcher.rs`");
}
