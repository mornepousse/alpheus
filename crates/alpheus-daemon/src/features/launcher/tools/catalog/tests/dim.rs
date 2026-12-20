//! The rows that cannot run: dim, with their reason (docs/features/tools-menu.md, "Rows that cannot
//! run").

use super::*;

/// Everything shown but the seven rows that dim, each off its own way.
fn dim() -> Context<'static> {
    Context {
        recording: false,
        annotate: Program::Unset,
        ocr: Program::Missing("/nix/store/x/bin/tesseract"),
        record: Program::Missing("wf-recorder"),
        tts: false,
        stt: false,
        wallpaper: false,
        clipboard: Clip::Off,
        ..all()
    }
}

fn entry<'a>(cat: &'a Catalog, id: &str) -> Option<&'a Entry> {
    cat.entries.iter().find(|e| matches!(e.kind, EntryKind::Builtin(b) if BUILTINS[b].id == id))
}

fn reason(cat: &Catalog, id: &str) -> String {
    let e = entry(cat, id).unwrap_or_else(|| panic!("{id} not listed"));
    let why = e.blocked.as_ref().unwrap_or_else(|| panic!("{id} not dim"));
    assert_eq!(e.description.as_deref(), Some(&*why.reason()), "{id}: its reason is its description");
    why.reason().into_owned()
}

#[test]
fn each_dim_row_says_why() {
    let (cat, _) = build("", &dim());
    let table = [
        ("capture.annotate", "off · [captures] annotate"),
        ("capture.ocr", "needs tesseract"),
        ("capture.record", "needs wf-recorder"),
        ("capture.record_area", "needs wf-recorder"),
        ("voice.read", "set up in Voice"),
        ("voice.dictate", "set up in Voice"),
        ("wallpaper.pick", "set a folder · Settings"),
        ("clipboard", "off · Settings"),
    ];
    for (id, words) in table {
        assert_eq!(reason(&cat, id), words, "{id}");
    }
    let (cat, _) = build("", &Context { clipboard: Clip::NoProtocol, ..dim() });
    assert_eq!(reason(&cat, "clipboard"), "no clipboard protocol");
    let dims = cat.entries.iter().filter(|e| e.blocked.is_some()).count();
    assert_eq!(dims, 8, "no other row dims");
}

#[test]
fn a_ready_program_is_not_dim() {
    let c = Context { ocr: Program::Ready, ..dim() };
    let (cat, _) = build("", &c);
    assert!(entry(&cat, "capture.ocr").is_some_and(|e| e.blocked.is_none()));
}

#[test]
fn a_dim_row_carries_nothing_to_run_and_no_letter() {
    let (cat, _) = build("", &dim());
    for id in ["capture.ocr", "clipboard", "wallpaper.pick"] {
        let e = entry(&cat, id).unwrap();
        assert_eq!(e.choices, Choices::None, "{id}");
        assert!(e.ask.is_none() && !e.confirm && !e.has_state && e.letter.is_none(), "{id}");
    }
    assert_eq!(cat.lost_letters(&tools("")), 0, "a dim row's letter is not lost: it is not wanted");
    let (cat, _) = build("[tools.keys]\nclipboard = \"y\"\n", &dim());
    assert_eq!(entry(&cat, "clipboard").unwrap().letter, None);
}

#[test]
fn hide_wins_and_the_old_hiding_rules_stay() {
    let (cat, _) = build("[tools]\nhide = [\"capture.ocr\", \"clipboard\"]\n", &dim());
    assert!(entry(&cat, "capture.ocr").is_none() && entry(&cat, "clipboard").is_none());
    let (cat, _) = build("", &Context { recording: true, ..dim() });
    assert!(entry(&cat, "capture.record").is_none(), "a recording runs: no Record row, dim or not");
    let (cat, _) = build("", &Context { captures: false, ..dim() });
    assert!(cat.entries.iter().all(|e| !matches!(e.kind, EntryKind::Builtin(b) if BUILTINS[b].id.starts_with("capture."))));
}

#[test]
fn a_reason_with_a_place_names_its_tab_row() {
    assert_eq!(Blocked::Voice.tab(), Some("tab.voice"));
    assert_eq!(Blocked::Folder.tab(), Some("tab.settings"));
    assert_eq!(Blocked::ClipboardOff.tab(), Some("tab.settings"));
    assert_eq!(Blocked::NoProtocol.tab(), None);
    assert_eq!(Blocked::Off("ocr").tab(), None);
    assert_eq!(Blocked::Missing("x".into()).tab(), None);
    for id in ["tab.voice", "tab.settings"] {
        assert!(BUILTINS.iter().any(|b| b.id == id), "{id}");
    }
}

#[test]
fn recent_skips_a_dim_row() {
    let (cat, _) = build("", &dim());
    let keys = ["tool:builtin:clipboard".to_string(), "tool:builtin:emoji".to_string()];
    let rows = crate::features::launcher::tools::panel::recent_entries(&cat, &keys, 4);
    assert_eq!(names(&cat, &rows), ["Emoji"]);
}
