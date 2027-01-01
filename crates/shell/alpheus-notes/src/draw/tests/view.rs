//! The pad view's tests: rows, caret, selection and help row.

use crate::draw::sidebar::SidebarHit;
use crate::draw::view::{
    HELP, HELP_READ_ONLY, HELP_TABS, NotesLayout, TEXT_LEFT, TITLE_ROW, hit, layout, layout_with_sidebar, render, render_with_privacy,
    sidebar_hit, tab_hit, tab_room, wrap_width,
};
use crate::edit::keys::NoteKey;
use crate::edit::motion::Motion;
use crate::edit::notes::Notes;
use crate::edit::refusal::Refusal;
use crate::edit::sidebar::SmartFilter;
use crate::tabs::list::Tabs;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::widgets::boxed::Boxed;

fn text_of(g: &Grid) -> String {
    g.cells().iter().filter(|c| c.ch != alpheus_bar::layout::grid::cell::CONT).map(|c| c.ch).collect()
}

fn notes(text: &str) -> (Notes, NotesLayout) {
    let b = layout(232, 49);
    let mut n = Notes::new(text.to_string(), None);
    n.set_area(wrap_width(&b), usize::from(b.text_rows));
    (n, b)
}

#[test]
fn layout_fits_the_output() {
    let b = layout(232, 49);
    assert_eq!((b.columns, b.rows, b.text_rows, b.text_top, b.text_columns), (60, 20, 14, 3, 56));
    let b = layout(30, 8);
    assert_eq!((b.columns, b.text_rows, b.rows), (28, 3, 9));
    let b = layout(1, 1);
    assert_eq!((b.columns, b.text_rows), (1, 3), "a tiny output never underflows");
    assert_eq!(wrap_width(&layout(232, 49)), 55);
    assert_eq!(wrap_width(&b), 1);
}

#[test]
fn render_shows_title_status_text_caret_and_help() {
    let (mut n, b) = notes("buy milk\nand tea");
    n.pad.set_caret(4, false);
    let r = render(&n, &b, &Tabs::single());
    let title = text_of(&r.rows[0]);
    assert!(title.contains("Notes") && title.contains("saved"), "{title:?}");
    assert_eq!(r.separators, vec![1, 16]);
    assert_eq!(r.rows.len(), usize::from(b.rows) - 2);
    assert!(text_of(&r.rows[2]).contains("buy milk"));
    assert!(text_of(&r.rows[3]).contains("and tea"));
    // The caret: the `m` of milk, at text column 4; the Boxed dropped the ring (one column).
    let caret = &r.rows[2].cells()[usize::from(TEXT_LEFT - 1 + 4)];
    assert_eq!((caret.ch, caret.style), ('m', Style::ACTIVE));
    assert_eq!(r.rows[2].cells()[usize::from(TEXT_LEFT - 1 + 3)].style, Style::NORMAL);
    assert_eq!(text_of(&r.rows[17]).trim(), HELP);

    n.dirty = true;
    assert!(text_of(&render(&n, &b, &Tabs::single()).rows[0]).contains("edited"));
    let mut ro = Notes::new("x".into(), Some(Refusal::NotOurs));
    let r = render(&ro, &b, &Tabs::single());
    assert!(text_of(&r.rows[0]).contains("read only"));
    assert_eq!(text_of(&r.rows[17]).trim(), "read only: notes.txt is not ours", "the refusal shows at open");
    ro.key(NoteKey::Move { to: Motion::Left, extend: false });
    assert_eq!(text_of(&render(&ro, &b, &Tabs::single()).rows[17]).trim(), "esc close · ctrl+c copy");
}

#[test]
fn the_caret_at_a_rows_end_or_on_a_newline_is_a_blank_active_cell() {
    let (mut n, b) = notes("ab\ncd");
    n.pad.set_caret(2, false);
    let r = render(&n, &b, &Tabs::single());
    let c = &r.rows[2].cells()[usize::from(TEXT_LEFT - 1 + 2)];
    assert_eq!((c.ch, c.style), (' ', Style::ACTIVE));
    n.pad.set_caret(5, false);
    let r = render(&n, &b, &Tabs::single());
    let c = &r.rows[3].cells()[usize::from(TEXT_LEFT - 1 + 2)];
    assert_eq!((c.ch, c.style), (' ', Style::ACTIVE));
}

#[test]
fn an_empty_pad_shows_the_hint_after_the_caret() {
    let (n, b) = notes("");
    let r = render(&n, &b, &Tabs::single());
    let row = &r.rows[2];
    assert_eq!(row.cells()[usize::from(TEXT_LEFT - 1)].style, Style::ACTIVE);
    assert!(text_of(row).contains("Type here. Esc closes; the text is kept."));
    let at = text_of(row).find('T').unwrap();
    assert_eq!(row.cells()[at].style, Style::MUTED);
    let (n, _) = notes("x");
    assert!(!text_of(&render(&n, &b, &Tabs::single()).rows[2]).contains("Type here"));
    // An empty read-only pad (a file not ours) never invites typing.
    let mut ro = Notes::new(String::new(), Some(Refusal::NotOurs));
    ro.set_area(wrap_width(&b), usize::from(b.text_rows));
    assert!(!text_of(&render(&ro, &b, &Tabs::single()).rows[2]).contains("Type here"));
}

/// `not saved` in the error style, `read only` in warn, the others muted.
#[test]
fn the_status_word_styles() {
    let (mut n, b) = notes("x");
    let style_of = |n: &Notes, word: &str| {
        let row = &render(n, &b, &Tabs::single()).rows[0];
        let at = text_of(row).find(word).unwrap();
        row.cells()[at].style
    };
    assert_eq!(style_of(&n, "saved"), Style::MUTED);
    n.dirty = true;
    assert_eq!(style_of(&n, "edited"), Style::MUTED);
    n.save_failed = true;
    assert_eq!(style_of(&n, "not saved"), Style::ERROR);
    n.read_only = Some(Refusal::NotUtf8);
    assert_eq!(style_of(&n, "read only"), Style::WARN);
}

#[test]
fn a_selection_is_drawn_selected() {
    let (mut n, b) = notes("buy milk");
    n.pad.set_caret(4, false);
    n.key(NoteKey::Move { to: Motion::End, extend: true });
    let r = render(&n, &b, &Tabs::single());
    let cells = r.rows[2].cells();
    for i in 0..3 {
        assert_eq!(cells[usize::from(TEXT_LEFT - 1) + i].style, Style::NORMAL, "{i}");
    }
    for i in 4..7 {
        assert_eq!(cells[usize::from(TEXT_LEFT - 1) + i].style, Style::SELECTED, "{i}");
    }
}

#[test]
fn a_message_replaces_the_help_row_in_warn() {
    let (mut n, b) = notes("x");
    n.show_message("the pad is full (64 KiB)".into());
    let r = render(&n, &b, &Tabs::single());
    let row = &r.rows[17];
    assert!(text_of(row).contains("the pad is full (64 KiB)"));
    assert!(!text_of(row).contains("esc close"));
    let at = text_of(row).find('t').unwrap();
    assert_eq!(row.cells()[at].style, Style::WARN);
}

#[test]
fn a_scrolled_pad_draws_from_its_top_row() {
    let text = (0..40).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n");
    let (n, b) = notes(&text);
    let r = render(&n, &b, &Tabs::single());
    assert!(text_of(&r.rows[2]).contains("l26"), "{:?}", text_of(&r.rows[2]));
    assert!(text_of(&r.rows[15]).contains("l39"));
}

#[test]
fn hit_maps_text_cells_only() {
    let b = layout(232, 49);
    assert_eq!(hit(&b, 2, 3), Some((0, 0)));
    assert_eq!(hit(&b, 7, 5), Some((2, 5)));
    assert_eq!(hit(&b, 57, 16), Some((13, 55)));
    assert_eq!(hit(&b, 2, 1), None, "title");
    assert_eq!(hit(&b, 2, 2), None, "separator");
    assert_eq!(hit(&b, 2, 17), None, "separator");
    assert_eq!(hit(&b, 2, 18), None, "help");
    assert_eq!(hit(&b, 2, 0), None, "ring");
    assert_eq!(hit(&b, 0, 5), None, "frame");
    assert_eq!(hit(&b, 1, 5), None, "margin");
    assert_eq!(hit(&b, 58, 5), None, "right margin");
}

fn cell_style(r: &Boxed, row: usize, col: u16) -> Style {
    r.rows[row].cells()[usize::from(TEXT_LEFT - 1 + col)].style
}

#[test]
fn each_mark_styles_its_line() {
    let green = Style::hue(Hue::Green);
    let cases = [
        ("# t", Style::BOLD),
        ("/ t", green),
        ("// t", green),
        ("! t", Style::ERROR),
        ("[x] t", green),
        ("[ ] t", Style::NORMAL),
        ("/etc", Style::NORMAL),
    ];
    for (line, want) in cases {
        let text = format!("first\n{line}\n");
        let (mut n, b) = notes(&text);
        n.pad.set_caret(text.len(), false);
        let r = render(&n, &b, &Tabs::single());
        let last = line.chars().count() as u16 - 1;
        assert_eq!(cell_style(&r, 3, 0), want, "{line:?} first cell");
        assert_eq!(cell_style(&r, 3, last), want, "{line:?} last cell");
        assert_eq!(cell_style(&r, 2, 0), Style::NORMAL, "the line before stays plain");
    }
}

#[test]
fn a_wrapped_marked_line_styles_every_row() {
    let long = format!("! {}", "a".repeat(120));
    let rest = (0..20).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n");
    let (mut n, b) = notes(&format!("{long}\n{rest}"));
    n.pad.set_caret(0, false);
    n.scroll(-100);
    n.scroll(1);
    assert_eq!(n.top(), 1);
    let r = render(&n, &b, &Tabs::single());
    assert_eq!(cell_style(&r, 2, 0), Style::ERROR, "the second wrapped row");
    assert_eq!(cell_style(&r, 3, 0), Style::ERROR, "the next wrapped row");
    assert_eq!(cell_style(&r, 4, 0), Style::ERROR, "the last wrapped row");
    assert_eq!(cell_style(&r, 5, 0), Style::NORMAL, "the next line");
}

#[test]
fn selection_and_caret_are_drawn_over_a_mark() {
    let (mut n, b) = notes("! abc");
    n.pad.set_caret(2, false);
    n.pad.set_caret(4, true);
    let r = render(&n, &b, &Tabs::single());
    assert_eq!(cell_style(&r, 2, 1), Style::ERROR);
    assert_eq!(cell_style(&r, 2, 2), Style::SELECTED);
    assert_eq!(cell_style(&r, 2, 3), Style::SELECTED);
    assert_eq!(cell_style(&r, 2, 4), Style::ACTIVE, "the caret cell");
}

#[test]
fn a_read_only_pad_still_draws_its_marks() {
    let ro = Notes::new("# t\n".into(), Some(Refusal::NotClean));
    let b = layout(232, 49);
    let r = render(&ro, &b, &Tabs::single());
    assert_eq!(cell_style(&r, 2, 0), Style::BOLD);
}

#[test]
fn the_help_row_names_the_tabs_and_the_tick_and_fits_its_width() {
    let b = layout(232, 49);
    assert_eq!(HELP, "esc close · ctrl+t tab · ctrl+v paste · ctrl+enter tick");
    assert_eq!(alpheus_bar::layout::grid::text_width(HELP), 55);
    assert!(alpheus_bar::layout::grid::text_width(HELP) <= b.text_columns);
    let (n, b) = notes("x");
    assert!(text_of(&render(&n, &b, &Tabs::single()).rows[17]).contains("ctrl+enter tick"));
    assert_eq!(HELP_READ_ONLY, "esc close · ctrl+c copy");
}

fn two_tabs() -> Tabs {
    let mut t = Tabs::listed(&[2], Some(1));
    t.refresh(0, "courses".to_string(), false);
    t.refresh(1, "todo".to_string(), false);
    t
}

#[test]
fn the_title_row_shows_tabs_from_two_on() {
    let (n, b) = notes("courses");
    assert!(text_of(&render(&n, &b, &Tabs::single()).rows[0]).contains("Notes"));
    let r = render(&n, &b, &two_tabs());
    let title = text_of(&r.rows[0]);
    assert!(title.trim_start().starts_with("1 courses  2 todo"), "{title:?}");
    assert!(title.trim_end().ends_with("saved"));
    assert!(!title.contains("Notes"));
    let bold = r.rows[0].cells()[2].style;
    assert_eq!(bold, Style::BOLD_ACCENT, "the current tab");
    assert_eq!(r.rows[0].cells()[13].style, Style::MUTED, "the other");
}

#[test]
fn the_tab_room_keeps_the_status_word_apart() {
    assert_eq!(tab_room(&layout(232, 49)), 46);
    assert_eq!(tab_room(&layout(26, 49)), 10);
}

#[test]
fn a_click_on_the_row_hits_a_tab_not_the_status() {
    let (n, b) = notes("courses");
    let t = two_tabs();
    assert_eq!(tab_hit(&n, &b, &t, 2 + 11), Some(1));
    assert_eq!(tab_hit(&n, &b, &t, 2), Some(0));
    assert_eq!(tab_hit(&n, &b, &t, 2 + 9), None, "the gap");
    assert_eq!(tab_hit(&n, &b, &Tabs::single(), 2), None);
    let status = text_of(&render(&n, &b, &t).rows[0]).find("saved").unwrap() as u16;
    assert_eq!(tab_hit(&n, &b, &t, status), None);
}

/// From two tabs the help row names the tab keys instead of paste and tick; one tab again, the
/// first help comes back.
#[test]
fn the_help_row_names_the_tab_keys_from_two_tabs() {
    let (n, b) = notes("x");
    assert_eq!(HELP_TABS, "esc close · ctrl+t new · ctrl+w close tab · alt+1-9 tab");
    assert!(alpheus_bar::layout::grid::text_width(HELP_TABS) <= b.text_columns);
    assert_eq!(text_of(&render(&n, &b, &two_tabs()).rows[17]).trim(), HELP_TABS);
    let mut t = two_tabs();
    t.remove(1);
    assert_eq!(text_of(&render(&n, &b, &t).rows[17]).trim(), HELP, "back to one tab");
}

#[test]
fn find_draws_the_search_bar_and_highlights_matches() {
    let (mut n, b) = notes("milk tea\nmore milk");
    n.pad.set_caret(0, false);
    n.key(NoteKey::Find);
    for c in "milk".chars() {
        n.key(NoteKey::Char(c));
    }
    let r = render(&n, &b, &Tabs::single());
    let help = text_of(&r.rows[17]);
    assert!(help.contains("/ milk") && help.contains("1/2"), "{help:?}");
    // First "milk" is selected (SELECTED), second "milk" on row 3 at col 5 is accented (ACCENT).
    assert_eq!(r.rows[2].cells()[usize::from(TEXT_LEFT - 1)].style, Style::SELECTED);
    assert_eq!(r.rows[3].cells()[usize::from(TEXT_LEFT - 1 + 5)].style, Style::ACCENT);

    // Non-matching query shows 0/0 in warn style.
    n.key(NoteKey::Char('z'));
    let miss = render(&n, &b, &Tabs::single());
    let miss_help = text_of(&miss.rows[17]);
    assert!(miss_help.contains("0/0"), "{miss_help:?}");
    let zero_at = miss_help.find("0/0").unwrap();
    assert_eq!(miss.rows[17].cells()[zero_at].style, Style::WARN);
}

#[test]
fn title_shows_checklist_counter_and_inline_spans_and_fold_badge_draw() {
    let text = "# Section\n[x] done #work\n[ ] see `cmd` https://example.org\n# Next\nbody";
    let (mut n, b) = notes(text);
    n.pad.set_caret(text.len(), false);
    let r = render(&n, &b, &Tabs::single());
    let title = text_of(&r.rows[0]);
    assert!(title.contains("1/2 ✓"), "{title:?}");

    // Inline code on row 4 (index 4: row 2 is "# Section", row 3 is "[x] done #work", row 4 is "[ ] see `cmd`...").
    let row4 = text_of(&r.rows[4]);
    let code_at = row4.find('`').unwrap();
    assert_eq!(r.rows[4].cells()[code_at].style, Style::hue(Hue::Cyan));
    let url_at = row4.find("https").unwrap();
    assert_eq!(r.rows[4].cells()[url_at].style, Style::ACCENT);

    // Folding "# Section" hides its two body lines and shows the `▸ +2` badge.
    n.pad.set_caret(0, false);
    n.key(NoteKey::ToggleFold);
    let folded = render(&n, &b, &Tabs::single());
    let heading_row = text_of(&folded.rows[2]);
    assert!(heading_row.contains("▸ +2"), "{heading_row:?}");
    assert!(text_of(&folded.rows[3]).contains("# Next"));
}

#[test]
fn notebook_sidebar_layout_render_hit_and_palette() {
    // Narrow screen (< 72 cols) auto-collapses to compact layout.
    let narrow = layout_with_sidebar(64, 30, true);
    assert_eq!(narrow.sidebar_columns, 0);
    assert_eq!(narrow.text_left, TEXT_LEFT);

    // Wide screen renders 2-pane notebook layout with 28-cell sidebar.
    let wide = layout_with_sidebar(120, 40, true);
    assert_eq!(wide.columns, 96);
    assert_eq!(wide.sidebar_columns, 28);
    assert_eq!(wide.text_left, 32);
    assert!(hit(&wide, 5, wide.text_top).is_none(), "sidebar cells are not editor text hits");
    assert_eq!(hit(&wide, wide.text_left, wide.text_top), Some((0, 0)));

    let mut tabs = Tabs::listed(&[1, 2], Some(1));
    tabs.refresh(0, "groceries".to_string(), false);
    tabs.hydrate(0, "# Groceries\n[ ] Milk #home");
    tabs.refresh(1, "rust".to_string(), false);
    tabs.hydrate(1, "# Rust\nAsync notes #dev");
    tabs.set_pins(&[2]);

    let mut n = Notes::new("# Groceries\n[ ] Milk #home".to_string(), None);
    n.sidebar.open = true;
    n.set_area(wrap_width(&wide), usize::from(wide.text_rows));
    let r = render(&n, &wide, &tabs);
    let title = text_of(&r.rows[0]);
    assert!(title.contains("search or #tag") && title.contains("│") && title.contains("Groceries"), "{title:?}");
    // Row 2 (ring row 3 = text_top) holds smart filter pills: All ★ ☑ #dev/#home.
    let pills_row = text_of(&r.rows[2]);
    assert!(pills_row.contains("All") && pills_row.contains("★") && pills_row.contains("☑"), "{pills_row:?}");
    // First card (pinned tab 1 = "rust") appears on row 4 (ring row 5 = text_top + 2).
    let first_card = text_of(&r.rows[4]);
    assert!(first_card.contains("★rust"), "{first_card:?}");
    // Clicking the search bar, filter pill, and first card hit the expected targets.
    assert_eq!(sidebar_hit(&n, &wide, &tabs, TEXT_LEFT, TITLE_ROW), Some(SidebarHit::Search));
    assert_eq!(sidebar_hit(&n, &wide, &tabs, TEXT_LEFT, wide.text_top), Some(SidebarHit::Filter(SmartFilter::All)));
    assert_eq!(sidebar_hit(&n, &wide, &tabs, TEXT_LEFT, wide.text_top + 2), Some(SidebarHit::Note(1)));
    assert_eq!(tab_hit(&n, &wide, &tabs, TEXT_LEFT), None, "no compact tab hits in 2-pane mode");

    // Opening Ctrl+K renders the contextual actions palette in the editor pane.
    n.key_with_tabs(NoteKey::ActionMenu, tabs.list(), tabs.current_pinned());
    let pal = render(&n, &wide, &tabs);
    assert!(text_of(&pal.rows[2]).contains("type an action"), "{:?}", text_of(&pal.rows[2]));
    assert!(text_of(&pal.rows[4]).contains("Pin note"), "{:?}", text_of(&pal.rows[4]));
}

#[test]
fn render_with_privacy_shows_sharing_badge_redacts_sidebar_and_styles_wiki_links() {
    let wide = layout_with_sidebar(120, 40, true);
    let mut tabs = Tabs::listed(&[1, 2], Some(1));
    tabs.refresh(0, "Home".to_string(), false);
    tabs.hydrate(0, "# Home\nSee [[Secret]]");
    tabs.refresh(1, "Secret".to_string(), false);
    tabs.hydrate(1, "# Secret\nTop secret body");

    let mut n = Notes::new("# Home\nSee [[Secret]]".to_string(), None);
    n.sidebar.open = true;
    n.set_area(wrap_width(&wide), usize::from(wide.text_rows));
    let r = render_with_privacy(&n, &wide, &tabs, true);
    let title = text_of(&r.rows[0]);
    assert!(title.contains("● sharing"), "{title:?}");
    // Non-current note card preview (row 7 = second card's subtitle) is redacted, never showing "Top secret".
    let all_rows: String = r.rows.iter().map(text_of).collect::<Vec<_>>().join("\n");
    assert!(all_rows.contains("hidden while sharing"), "{all_rows}");
    assert!(!all_rows.contains("Top secret"), "{all_rows}");
    // Inline `[[Secret]]` on row 3 is drawn in Style::ACCENT2.
    let row3 = text_of(&r.rows[3]);
    let link_byte = row3.find("[[Secret]]").unwrap();
    let link_col = row3[..link_byte].chars().count();
    assert_eq!(r.rows[3].cells()[link_col].style, Style::ACCENT2);
}
