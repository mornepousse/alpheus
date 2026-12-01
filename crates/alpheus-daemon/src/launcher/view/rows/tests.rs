use super::*;
use crate::keys::Key;
use crate::launcher::config::LauncherConfig;
use crate::launcher::history::History;
use crate::launcher::view::tests::*;

#[test]
fn an_entry_row_shows_its_path_dimmed_two_cells_after_it() {
    let mut g = Grid::empty(40);
    entry_row(&mut g, 0, 40, "Vibrant", Some("Apparence › Schéma couleurs"), false);
    assert_eq!(g.text(), format!(" Vibrant  Apparence › Schéma couleurs{}", " ".repeat(3)));
    assert_eq!(g.styles(), format!("{}{}{}", ".".repeat(10), "m".repeat(27), ".".repeat(3)));
    let mut g = Grid::empty(40);
    entry_row(&mut g, 0, 40, "Verrouiller", None, true);
    assert_eq!(g.text().trim_end(), " Verrouiller", "no path: the entry alone, no glyph");
    assert_eq!(g.styles(), "S".repeat(40), "selected: the whole span, as list::row");
}

/// On the selected row the path takes the treatment `list::row` gives its
/// secondary text — SELECTED, like the rest of the band.
#[test]
fn a_selected_entry_row_draws_its_path_as_list_row_draws_secondary_text() {
    let mut g = Grid::empty(40);
    entry_row(&mut g, 0, 40, "Vibrant", Some("Apparence › Schéma couleurs"), true);
    assert_eq!(g.text(), format!(" Vibrant  Apparence › Schéma couleurs{}", " ".repeat(3)));
    assert_eq!(g.styles(), "S".repeat(40), "the path undimmed on the band");
    let mut r = Grid::empty(40);
    let row = Row { icon: None, icon_style: Style::ACCENT, text: "Vibrant", right: "kind", style: Style::NORMAL, selected: true };
    list::row(&mut r, 0, 40, &row);
    assert_eq!(r.styles(), "S".repeat(40), "list::row's secondary text on a selected row: the same");
}

#[test]
fn a_long_path_is_cut_to_fit_the_row() {
    let mut g = Grid::empty(24);
    entry_row(&mut g, 0, 24, "Vibrant", Some("Apparence › Schéma couleurs"), false);
    let t = g.text();
    assert!(t.starts_with(" Vibrant  Appar"), "{t:?}");
    assert!(t.trim_end().ends_with('…'), "{t:?}");
    assert!(text_width(t.trim_end()) <= 23, "one cell kept for the margin: {t:?}");
}

#[test]
fn the_calculator_row_reads_equals_and_calculator() {
    let mut l = launcher();
    typed(&mut l, "2+2");
    let (b, rows) = draw(&mut l, 100);
    let row = rows.rows[usize::from(b.list_top) - 1].text();
    assert!(row.contains("= 4") && row.contains("calculator"), "{row}");
    assert!(row.contains(CALC_ICON), "{row}");
    // The preview: the query, the answer, then both actions.
    let lines: Vec<String> = panel(&rows, &b).iter().map(|t| t.trim().to_string()).collect();
    assert_eq!(lines[0], "2+2", "{lines:?}");
    assert_eq!(lines[1], "= 4");
    assert!(lines.iter().any(|t| t == "enter  copy") && lines.iter().any(|t| t == "ctrl+enter  copy expression"), "{lines:?}");
}

#[test]
fn an_error_row_reads_error_in_the_error_style() {
    let mut l = launcher();
    typed(&mut l, "1/0");
    let (b, rows) = draw(&mut l, 100);
    let row = &rows.rows[usize::from(b.list_top) - 1];
    assert!(row.text().contains("error: division by zero"), "{}", row.text());
    let lines = panel(&rows, &b);
    assert!(lines.iter().all(|t| !t.starts_with("enter")), "nothing to copy: {lines:?}");
}

/// One prefixed query per mode: the row's text and icon, the help line, the panel's first line,
/// the panel lines that must be there, and the panel line (if any) that starts with a prefix.
#[test]
fn a_prefixed_query_draws_its_row_its_help_and_its_panel() {
    struct Case {
        query: &'static str,
        row: &'static [&'static str],
        icon: Option<char>,
        help: &'static str,
        first: &'static str,
        second_starts: Option<&'static str>,
        lines: &'static [&'static str],
    }
    let cases = [
        Case {
            query: "? rust",
            row: &["Search the web: rust", "web"],
            icon: Some(SEARCH_ICON),
            help: "enter search · esc close",
            first: "rust",
            second_starts: Some("https://duckduckgo.com/?q=rust"),
            lines: &["enter  search"],
        },
        Case {
            query: ":flag: France",
            row: &["flag: France", "\u{1f1eb}\u{1f1f7}"],
            icon: None,
            help: "enter copy \u{b7} ctrl+enter copy name \u{b7} esc close",
            first: "flag: France",
            second_starts: None,
            lines: &["\u{1f1eb}\u{1f1f7}", "enter  copy", "ctrl+enter  copy name"],
        },
        Case {
            query: "$ ls -la",
            row: &["Run in a shell: ls -la", "shell"],
            icon: None,
            help: "enter run \u{b7} ctrl+enter run in terminal \u{b7} esc close",
            first: "ls -la",
            second_starts: None,
            lines: &["enter  run in background", "ctrl+enter  run in terminal"],
        },
    ];
    for c in cases {
        let mut l = launcher();
        typed(&mut l, c.query);
        let (b, rows) = draw(&mut l, 100);
        let row = rows.rows[usize::from(b.list_top) - 1].text();
        assert!(c.row.iter().all(|t| row.contains(t)), "{}: {row}", c.query);
        if let Some(icon) = c.icon {
            assert!(row.contains(icon), "{}: {row}", c.query);
        }
        assert_eq!(help_text(&l), c.help, "{}", c.query);
        let lines: Vec<String> = panel(&rows, &b).iter().map(|t| t.trim().to_string()).collect();
        assert_eq!(lines[0], c.first, "{}: {lines:?}", c.query);
        if let Some(start) = c.second_starts {
            assert!(lines[1].starts_with(start), "{}: {lines:?}", c.query);
        }
        for want in c.lines {
            assert!(lines.iter().any(|t| t == want), "{}: {lines:?}", c.query);
        }
    }
}

#[test]
fn an_emoji_with_no_copy_target_offers_only_close() {
    let config = LauncherConfig { copy: vec![], ..LauncherConfig::default() };
    let mut c = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    typed(&mut c, ":flag");
    assert_eq!(help_text(&c), "esc close");
}

#[test]
fn a_bare_prefix_shows_its_hint_not_scanning() {
    for (query, hint) in [("?", "type to search the web"), (":", "type an emoji name"), ("$", "type a command to run in a shell")] {
        let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
        assert!(l.catalog.is_none());
        typed(&mut l, query);
        let (b, rows) = draw(&mut l, 100);
        let row = rows.rows[usize::from(b.list_top) - 1].text();
        assert!(row.contains(hint), "{query}: {}", snapshot(&rows));
        assert!(!snapshot(&rows).contains("scanning"), "{query}");
    }
    let mut l = launcher();
    typed(&mut l, ":zzqx");
    let (_, rows) = draw(&mut l, 100);
    assert!(snapshot(&rows).contains("no match"));
}

#[test]
fn the_empty_history_shows_its_hint() {
    let mut l = clip_box(vec![]);
    let (b, rows) = draw(&mut l, 100);
    assert!(result_text(&rows, &b, 0).contains("the clipboard history is empty"), "{}", snapshot(&rows));
    assert_eq!(b.preview_columns, 0, "no panel for the history alone");
    assert_eq!(help_text(&l), "esc close", "nothing to act on");
    let mut l = clip_box(vec![clip_row(1, "milk", "milk", 0, false)]);
    typed(&mut l, "zzqx");
    let (b, rows) = draw(&mut l, 100);
    assert!(result_text(&rows, &b, 0).contains("no match"));
}

#[test]
fn a_multi_line_row_shows_its_first_line_and_more_lines_and_a_pinned_one_its_glyph() {
    let mut l = clip_box(vec![
        clip_row(1, "fn main second line", "fn main", 2, true),
        clip_row(2, "plain", "plain", 0, false),
        clip_row(3, "one more", "one more", 1, false),
    ]);
    let (b, rows) = draw(&mut l, 100);
    let (r0, r1, r2) = (result_text(&rows, &b, 0), result_text(&rows, &b, 1), result_text(&rows, &b, 2));
    assert!(r0.contains("fn main") && r0.contains("+2 lines") && r0.contains(PIN_ICON), "{r0}");
    assert!(!r0.contains("second line"), "only the first line is shown: {r0}");
    assert!(r1.contains("plain") && !r1.contains("lines") && !r1.contains(PIN_ICON), "{r1}");
    assert!(r2.contains("+1 line") && !r2.contains("+1 lines"), "{r2}");
}

#[test]
fn the_clear_row_reads_its_question() {
    let mut l = clip_box(vec![clip_row(1, "milk", "milk", 0, false)]);
    let (b, rows) = draw(&mut l, 100);
    let clear = result_text(&rows, &b, 1);
    assert!(clear.contains("Clear history") && clear.contains("pins kept"), "{}", snapshot(&rows));
    assert!(clear.trim_end().ends_with("pins kept"), "dim, on the right: {clear}");
    l.selected = 1;
    l.key(Key::Enter);
    let (b, rows) = draw(&mut l, 100);
    assert!(result_text(&rows, &b, 1).contains("Clear? ⏎"), "{}", snapshot(&rows));
    assert!(!result_text(&rows, &b, 1).contains("Clear history"), "the question replaces the label");
}

#[test]
fn the_history_help_lines() {
    let l = clip_box(vec![clip_row(1, "milk", "milk", 0, false)]);
    assert_eq!(help_text(&l), "enter copy · ctrl+enter pin · del forget · esc close");
    let mut l = launcher();
    l.clipboard = true;
    typed(&mut l, "\"");
    l.set_clips(vec![clip_row(1, "milk", "milk", 0, false)]);
    assert_eq!(help_text(&l), "enter copy · ctrl+enter pin · del forget · esc close");
}

#[test]
fn the_clipboard_mode_has_its_placeholder_until_something_is_typed() {
    let mut l = clip_box(vec![clip_row(1, "milk", "milk", 0, false)]);
    let (b, rows) = draw(&mut l, 100);
    let input = rows.rows[usize::from(b.list_top) - 2].text();
    assert!(input.contains("type to filter the clipboard history"), "{input}");
    typed(&mut l, "m");
    let (b, rows) = draw(&mut l, 100);
    assert!(!rows.rows[usize::from(b.list_top) - 2].text().contains("type to filter"));
}

/// The kill list's rows: the fields each shows, which of them are dimmed, and what a sent signal
/// changes on its row. One `kill_box` setup per part.
#[test]
fn a_kill_list_row_reads_its_fields_dims_the_command_line_and_marks_a_signal() {
    use crate::launcher::processes::Sig;
    // The row reads name, command line, pid, cpu and memory.
    {
        let mut l = kill_box();
        let (b, rows) = draw(&mut l, 100);
        assert!(!l.has_modes() && l.is_bare(), "no modes row and no preview panel");
        let texts = row_texts(&rows, &b);
        let first = &texts[0];
        assert!(first.contains("firefox") && first.contains("/nix/store/x-firefox"), "{first:?}");
        assert!(first.contains("4242") && first.contains("12.3 %") && first.contains("148 MB"), "{first:?}");
        assert!(
            texts[1].contains("sleep 600") && texts[1].contains("77") && texts[1].contains("-") && texts[1].contains("640 KB"),
            "{:?}",
            texts[1]
        );
        assert!(texts[2].contains("2.0 GB") && texts[2].contains("0.0 %"), "{:?}", texts[2]);
    }
    // The command line and the stats are dim.
    {
        let mut l = kill_box();
        l.key(Key::Down);
        let (b, rows) = draw(&mut l, 100);
        let top = usize::from(b.list_top) - 1;
        let styles = rows.rows[top].styles();
        // Row 0 is not selected: the name is normal text, the command line and the stats are muted.
        let text = rows.rows[top].text();
        let at = text.find("/nix/store").unwrap();
        let name_at = text.find("firefox").unwrap();
        let style_at = |col: usize| styles.chars().nth(col).unwrap();
        assert_ne!(style_at(name_at), style_at(at), "the command line has its own, dimmer style");
    }
    // A signalled row is dim and says what it was sent.
    {
        let mut l = kill_box();
        l.signal_result(4242, Sig::Term, Ok(()));
        let (b, rows) = draw(&mut l, 100);
        let texts = row_texts(&rows, &b);
        assert!(texts[0].contains("firefox") && texts[0].contains("asked to quit"), "{:?}", texts[0]);
        assert!(!texts[0].contains("/nix/store"), "the marked row drops its stats and command line: {:?}", texts[0]);
        l.signal_result(77, Sig::Kill, Ok(()));
        let (b, rows) = draw(&mut l, 100);
        assert!(row_texts(&rows, &b)[1].contains("killed"));
    }
}

#[test]
fn a_force_kill_question_replaces_the_row_and_the_help_line() {
    let mut l = kill_box();
    l.set_now(std::time::Instant::now());
    assert_eq!(l.key(Key::CtrlEnter), crate::launcher::model::Outcome::Asked);
    let (b, rows) = draw(&mut l, 100);
    let texts = row_texts(&rows, &b);
    assert!(texts[0].contains("Force kill firefox? Enter again"), "{:?}", texts[0]);
    assert!(texts[1].contains("sleep 600"), "the other rows stay");
    let help = rows.rows[usize::from(b.list_top) - 1 + usize::from(b.list_rows)].text();
    assert!(help.contains("enter again to force kill"), "{help:?}");
}

#[test]
fn the_kill_list_has_its_own_help_empty_states_and_a_filter_hint() {
    let mut l = kill_box();
    assert_eq!(help_text(&l), "enter quit · ctrl+enter force kill · esc close");
    let (b, rows) = draw(&mut l, 100);
    assert!(rows.rows[usize::from(b.list_top) - 2].text().contains("type to filter the processes"));
    typed(&mut l, "zzzz");
    let (b, rows) = draw(&mut l, 100);
    assert!(rows.rows[usize::from(b.list_top) - 1].text().contains("no match"));
    let empty = Launcher::for_processes(LauncherConfig::default(), vec![]);
    assert_eq!(help_text(&empty), "esc close");
    let mut empty = empty;
    let (b, rows) = draw(&mut empty, 100);
    assert!(rows.rows[usize::from(b.list_top) - 1].text().contains("no process"));
}

#[test]
fn the_kill_list_fits_the_narrowest_box() {
    let mut l = kill_box();
    for columns in [MIN_COLUMNS, 30, 40] {
        let _ = draw(&mut l, columns);
    }
    let limit = usize::from(layout(200, 40, l.config.rows, true, false).pane_end().saturating_sub(3));
    for text in ["enter again to force kill · any other key cancels", "enter quit · ctrl+enter force kill · esc close"] {
        assert!(text.chars().count() <= limit, "{text:?} is {} chars, limit {limit}", text.chars().count());
    }
}

#[test]
fn a_hostile_process_name_never_misaligns_the_box() {
    use crate::launcher::processes::ProcRow;
    let hostile = ProcRow {
        pid: 5,
        start: 1,
        name: "bad\u{1b}[31m\u{200b}name日本".into(),
        cmdline: "a\tb\u{7}c".into(),
        rss_kb: 1,
        cpu_pct: Some(1.0),
    };
    let mut l = Launcher::for_processes(LauncherConfig::default(), vec![hostile]);
    let (_, rows) = draw(&mut l, 60);
    assert_no_raw_hostile_characters(&rows);
}

#[test]
fn with_nothing_selected_no_row_is_highlighted() {
    let mut l = kill_box();
    l.key(Key::Down);
    let (b, rows) = draw(&mut l, 100);
    let top = usize::from(b.list_top) - 1;
    let selected_cells = |r: &Grid| r.styles().chars().filter(|c| *c == Style::SELECTED.code()).count();
    assert!(selected_cells(&rows.rows[top + 1]) > 0, "the second row is highlighted");
    use crate::launcher::processes::ProcRow;
    let row = |pid, name: &str| ProcRow { pid, start: 1, name: name.into(), cmdline: String::new(), rss_kb: 1, cpu_pct: Some(0.0) };
    l.set_procs(vec![row(4242, "firefox"), row(9, "browser")]);
    assert!(l.selection_lost());
    let (b, rows) = draw(&mut l, 100);
    let top = usize::from(b.list_top) - 1;
    assert!((0..2).all(|i| selected_cells(&rows.rows[top + i]) == 0), "no highlight when nothing is selected");
}
