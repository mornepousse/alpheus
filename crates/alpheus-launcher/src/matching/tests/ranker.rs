use crate::matching::hit::Hit;
use crate::matching::mode::Mode;
use crate::matching::program::{app_for_window, command_path, exec_program};
use crate::matching::query::Query;
use crate::matching::ranker;
use crate::matching::ranker::{MAX_RESULTS, Prepared, Ranker, SCORE_BUCKET, cmp_ci, finish, folded_eq, index, is_exact, kind, name};
use crate::matching::source::Source;
use crate::matching::tool_groups::{ToolGroups, group_by_category, holds_every_word};
use crate::matching::tool_hit_row::{ToolHitRow, group_choices};
use alpheus_compositor::state::toplevel::Toplevel;
use alpheus_config::launcher::source_config::SourceConfig;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::processes::proc_row::ProcRow;
use alpheus_launcher_kit::sources::source_entry::SourceEntry;
use alpheus_launcher_kit::usage::history::History;
use std::path::PathBuf;

const NOW: u64 = 1_800_000_000;

fn app(id: &str, name: &str, generic: Option<&str>, keywords: &[&str], exec: &str) -> DesktopEntry {
    DesktopEntry {
        id: id.into(),
        path: PathBuf::from(format!("/usr/share/applications/{id}")),
        name: name.into(),
        generic_name: generic.map(String::from),
        comment: None,
        keywords: keywords.iter().map(|k| k.to_string()).collect(),
        icon: None,
        exec: exec.into(),
        terminal: false,
        startup_wm_class: None,
        actions: vec![],
    }
}

fn window(selector: &str, class: &str, title: &str) -> Toplevel {
    Toplevel { selector: selector.into(), class: class.into(), title: title.into(), workspace: "1".into(), focused: false, pid: None }
}

fn apps() -> Vec<DesktopEntry> {
    vec![
        app("org.mozilla.firefox.desktop", "Firefox", Some("Web Browser"), &["Internet", "WWW"], "firefox %u"),
        app("org.gnome.Nautilus.desktop", "Files", Some("File Manager"), &["folder", "explorer"], "nautilus --new-window"),
        app("Alacritty.desktop", "Alacritty", Some("Terminal"), &["shell", "prompt"], "foot"),
        app("codium.desktop", "VSCodium", Some("Text Editor"), &["vscode"], "\"/opt/VS Codium/bin/codium\" %F"),
        app("cafe.desktop", "Café Noir", None, &[], "noir"),
    ]
}

fn history(uses: &[(&str, u32)]) -> History {
    let mut h = History::empty(200);
    for (id, n) in uses {
        for _ in 0..*n {
            h.record(id, NOW);
        }
    }
    h
}

struct Lists {
    apps: Vec<DesktopEntry>,
    commands: Vec<String>,
    windows: Vec<Toplevel>,
    lines: Vec<String>,
    entries: Vec<SourceEntry>,
    entry_sources: Vec<SourceConfig>,
    tools: Vec<ToolHitRow>,
    history: History,
}

impl Lists {
    fn new() -> Lists {
        Lists {
            apps: apps(),
            commands: vec![],
            windows: vec![],
            lines: vec![],
            entries: vec![],
            entry_sources: vec![],
            tools: vec![],
            history: History::empty(200),
        }
    }

    fn query<'a>(&'a self, mode: Mode, text: &'a str) -> Query<'a> {
        Query {
            text,
            mode,
            apps: &self.apps,
            commands: &self.commands,
            windows: &self.windows,
            lines: &self.lines,
            entries: &self.entries,
            entry_sources: &self.entry_sources,
            tools: &self.tools,
            history: &self.history,
            now: NOW,
        }
    }

    fn rank(&self, mode: Mode, text: &str) -> Vec<Hit> {
        Ranker::new().rank(&self.query(mode, text))
    }

    fn sources(&self, mode: Mode, text: &str) -> Vec<Source> {
        self.rank(mode, text).into_iter().map(|h| h.source).collect()
    }
}

#[test]
fn modes_cycle_and_labels() {
    let cycle = Mode::cycle(false);
    assert_eq!(Mode::All.next(cycle), Mode::Apps);
    assert_eq!(Mode::Commands.next(cycle), Mode::All, "wraps");
    assert_eq!(Mode::All.previous(cycle), Mode::Commands, "wraps backwards");
    assert_eq!(Mode::Windows.previous(cycle), Mode::Apps);
    assert_eq!((Mode::Script.next(cycle), Mode::Script.previous(cycle)), (Mode::Script, Mode::Script));
    let labels: Vec<&str> = cycle.iter().map(|m| m.label()).collect();
    assert_eq!(labels, ["All", "Apps", "Windows", "Commands"]);
    let with_files = Mode::cycle(true);
    assert_eq!(
        (Mode::Commands.next(with_files), Mode::Files.next(with_files), Mode::All.previous(with_files)),
        (Mode::Files, Mode::All, Mode::Files)
    );
    assert_eq!(Mode::Files.next(cycle), Mode::Files, "outside the cycle it stays");
    assert_eq!(Mode::Script.label(), "Script");
}

#[test]
fn each_mode_lists_only_its_sources() {
    let mut l = Lists::new();
    l.windows = vec![window("id:1", "firefox", "Mail")];
    l.commands = vec!["firejail".into()];
    l.lines = vec!["fire drill".into()];
    l.entry_sources = vec![outils()];
    l.entries = vec![SourceEntry::new(0, "Alarme · fire drill")];
    let kinds = |m: Mode| l.rank(m, "fire").iter().map(|h| kind(h.source)).collect::<Vec<_>>();
    assert_eq!(kinds(Mode::All), [1, 0, 3], "All: the app, its linked window, then source entries (kind 2 is the tools')");
    assert_eq!(kinds(Mode::Apps), [1]);
    assert_eq!(kinds(Mode::Windows), [0]);
    assert_eq!(kinds(Mode::Commands), [4]);
    assert_eq!(kinds(Mode::Script), [5]);
}

fn outils() -> SourceConfig {
    SourceConfig {
        name: "Outils".into(),
        list: alpheus_common::exec::argv::Argv::fixed(&["my-menu", "--list"]),
        run: alpheus_common::exec::argv::Argv::fixed(&["my-menu", "{line}"]),
    }
}

fn with_entries(lines: &[&str]) -> Lists {
    let mut l = Lists::new();
    l.entry_sources = vec![outils()];
    l.entries = lines.iter().map(|x| SourceEntry::new(0, x)).collect();
    l
}

#[test]
fn entries_show_on_a_typed_query_in_all_only() {
    let l = with_entries(&["Captures · Zone", "Verrouiller"]);
    assert!(l.sources(Mode::All, "").iter().all(|s| !matches!(s, Source::Entry(_))), "empty query: today's list");
    assert_eq!(l.sources(Mode::All, "verrouil"), [Source::Entry(1)]);
    for mode in [Mode::Apps, Mode::Windows, Mode::Commands, Mode::Script] {
        assert!(l.sources(mode, "verrouil").is_empty(), "{mode:?}");
    }
}

#[test]
fn an_entry_hit_ranks_before_every_hit_that_needs_the_path() {
    let mut l = with_entries(&["Captures · Zone", "Captures · Fenêtre", "Vieilles captures"]);
    l.history = history(&[("source:Outils:Captures · Zone", 50)]);
    assert_eq!(
        l.sources(Mode::All, "captures"),
        [Source::Entry(2), Source::Entry(0), Source::Entry(1)],
        "the entry named so first, then the group — frecency first within it"
    );
}

/// A hit that needs the path ranks below an App hit, even a weaker match.
#[test]
fn a_hit_that_needs_the_path_ranks_below_an_app_hit() {
    // The app matches by one of its keywords only (no name bonus), letters scattered, and the entry
    // is used often: only the tier keeps the app first.
    let mut l = with_entries(&["Captures · Zone"]);
    l.apps = vec![app("shots.desktop", "Shots", None, &["clip and paste tures"], "shots")];
    l.history = history(&[("source:Outils:Captures · Zone", 50)]);
    assert_eq!(l.sources(Mode::All, "captures"), [Source::App(0), Source::Entry(0)]);
}

#[test]
fn a_query_spanning_the_path_and_the_entry_finds_it() {
    let l = with_entries(&["Captures · Zone", "Affichage · Zoom"]);
    assert_eq!(l.sources(Mode::All, "captures zone"), [Source::Entry(0)]);
}

#[test]
fn ties_go_window_app_entry_command() {
    assert!(kind(Source::Window(0)) < kind(Source::App(0)));
    assert!(kind(Source::App(0)) < kind(Source::Entry(0)));
    assert!(kind(Source::Entry(0)) < kind(Source::Command(0)));
    let mut l = with_entries(&["Zone"]);
    l.apps = vec![app("x.desktop", "Xyz", Some("Zone"), &[], "xyz")];
    l.windows = vec![window("id:1", "unlinked", "Zone")];
    assert_eq!(l.sources(Mode::All, "zon"), [Source::Window(0), Source::App(0), Source::Entry(0)]);
}

#[test]
fn entry_frecency_is_kept_per_source_and_line() {
    let mut l = with_entries(&["Zone A", "Zone B"]);
    l.history = history(&[("source:Outils:Zone B", 3), ("source:Autre:Zone A", 9)]);
    assert_eq!(l.sources(Mode::All, "zone"), [Source::Entry(1), Source::Entry(0)], "Zone A's uses were another source's");
}

#[test]
fn an_app_matches_by_name_generic_name_keywords_or_binary() {
    let l = Lists::new();
    assert_eq!(l.sources(Mode::Apps, "files"), [Source::App(1)], "name");
    assert_eq!(l.sources(Mode::Apps, "browser"), [Source::App(0)], "generic name");
    assert_eq!(l.sources(Mode::Apps, "explorer"), [Source::App(1)], "one of its keywords");
    assert_eq!(l.sources(Mode::Apps, "nautilus"), [Source::App(1)], "binary of Exec");
    assert_eq!(l.sources(Mode::Apps, "codium"), [Source::App(3)], "binary from a quoted path with a space");
    assert!(l.sources(Mode::Apps, "zzzz").is_empty());
}

#[test]
fn a_name_match_beats_a_generic_name_match_despite_frecency() {
    let mut l = Lists::new();
    l.apps = vec![app("term.desktop", "Term", None, &[], "term"), app("console.desktop", "Console", Some("Term"), &[], "kgx")];
    l.history = history(&[("app:console.desktop", 50)]);
    assert_eq!(l.sources(Mode::Apps, "term"), [Source::App(0), Source::App(1)], "NAME_BONUS outweighs frecency");
}

/// Same rule as above, but with a partial query: "term" is not typed whole against
/// either app's name, so the "name typed whole" tie-break (which would otherwise also
/// pick Term first) cannot be what makes the test pass — only NAME_BONUS can.
#[test]
fn a_name_match_beats_a_generic_name_match_when_neither_is_typed_whole() {
    let mut l = Lists::new();
    l.apps = vec![app("xterm.desktop", "xterm", None, &[], "xterm"), app("zeta.desktop", "Zeta", Some("xterm"), &[], "zeta")];
    l.history = history(&[("app:zeta.desktop", 50)]);
    assert_eq!(l.sources(Mode::Apps, "term"), [Source::App(0), Source::App(1)], "NAME_BONUS outweighs frecency");
}

#[test]
fn frecency_breaks_ties_within_a_bucket() {
    let mut l = Lists::new();
    l.apps = vec![
        app("firefox.desktop", "Firefox", None, &[], "firefox"),
        app("firefox-dev.desktop", "Firefox Developer Edition", None, &[], "firefox-dev"),
    ];
    assert_eq!(l.sources(Mode::Apps, "fire"), [Source::App(0), Source::App(1)], "no history: by name");
    l.history = history(&[("app:firefox-dev.desktop", 3)]);
    let hits = l.rank(Mode::Apps, "fire");
    assert_eq!(hits.iter().map(|h| h.source).collect::<Vec<_>>(), [Source::App(1), Source::App(0)], "used more: first");
    assert_eq!((hits[0].frecency, hits[1].frecency), (300, 0));
}

#[test]
fn a_better_match_beats_frecency_across_buckets() {
    let mut l = Lists::new();
    l.apps = vec![app("cool-decoder.desktop", "Cool Decoder", None, &[], "cool-decoder"), app("code.desktop", "Code", None, &[], "code")];
    l.history = history(&[("app:cool-decoder.desktop", 1000)]);
    let hits = l.rank(Mode::Apps, "code");
    assert_eq!(hits[0].source, Source::App(1), "exact name first: {hits:?}");
    assert!(hits[0].score / SCORE_BUCKET > hits[1].score / SCORE_BUCKET, "{hits:?}");
}

#[test]
fn a_name_typed_whole_beats_frecency_within_its_bucket() {
    let mut l = Lists::new();
    l.commands = vec!["lsblk".into(), "ls".into()];
    l.history = history(&[("cmd:lsblk", 5)]);
    let hits = l.rank(Mode::Commands, "ls");
    assert_eq!(hits[0].score / SCORE_BUCKET, hits[1].score / SCORE_BUCKET, "same bucket: {hits:?}");
    assert_eq!(hits.iter().map(|h| h.source).collect::<Vec<_>>(), [Source::Command(1), Source::Command(0)], "ls, typed whole, first");
    assert_eq!(l.sources(Mode::Commands, "lsb"), [Source::Command(0)], "a partial name: nothing typed whole");
}

/// Commands mode with whitespace in the query is text the model runs through the shell
/// (`model/choose/mod.rs`'s `primary`/`secondary`), never a command to pick: ranking it would show a
/// row Enter then ignores. `gitlog` would otherwise fuzzy-match both atoms of "git log".
#[test]
fn commands_mode_does_not_rank_a_query_with_whitespace() {
    let mut l = Lists::new();
    l.commands = vec!["gitlog".into()];
    assert_eq!(l.sources(Mode::Commands, "git log"), [], "whitespace: nothing ranked, not even a fuzzy hit");
    assert_eq!(l.sources(Mode::Commands, "gitlog"), [Source::Command(0)], "no whitespace: ranked as usual");
    assert_eq!(
        l.sources(Mode::Commands, "  "),
        [Source::Command(0)],
        "blank (whitespace-only, nothing typed): still the empty-query listing, not suppressed"
    );
}

#[test]
fn per_list_facts_are_computed_once_until_the_lists_change() {
    let mut l = Lists::new();
    l.windows = vec![window("id:1", "firefox", "Mail")];
    l.commands = vec!["awk".into(), "btop".into()];
    l.history = history(&[("app:org.mozilla.firefox.desktop", 1), ("cmd:btop", 1)]);
    let mut r = Ranker::new();
    let mut last = Vec::new();
    for (mode, text) in [(Mode::All, ""), (Mode::All, "f"), (Mode::All, "fi"), (Mode::Commands, "t"), (Mode::Commands, "")] {
        last = r.rank(&l.query(mode, text));
        assert_eq!(last, l.rank(mode, text), "a reused Ranker ranks like a new one ({mode:?} {text:?})");
    }
    assert_eq!(last[0], Hit { source: Source::Command(1), score: 0, frecency: 100 });
    assert_eq!(r.preparations, 1, "frecency and window apps once per open, not per keystroke");
    l.commands.push("cat".into());
    r.rank(&l.query(Mode::Commands, ""));
    assert_eq!(r.preparations, 2, "another list length: computed again, never a stale index");
    r.forget();
    r.rank(&l.query(Mode::Commands, ""));
    assert_eq!(r.preparations, 3, "forget: computed again");
}

#[test]
fn script_lines_are_plain_text_not_fzf_operators() {
    let mut l = Lists::new();
    l.lines = vec!["!important".into(), "^start".into(), "it's".into(), "cost$".into(), "plain".into()];
    assert_eq!(l.sources(Mode::Script, "!imp"), [Source::Line(0)], "! is a character, not a negation");
    assert_eq!(l.sources(Mode::Script, "^st"), [Source::Line(1)]);
    assert_eq!(l.sources(Mode::Script, "'s"), [Source::Line(2)]);
    assert_eq!(l.sources(Mode::Script, "t$"), [Source::Line(3)]);
    l.commands = vec!["important".into(), "plain".into()];
    assert_eq!(l.sources(Mode::Commands, "!imp"), [Source::Command(1)], "elsewhere fzf syntax still holds");
}

#[test]
fn a_window_linked_to_an_app_by_its_class_ranks_below_the_app() {
    let mut l = Lists::new();
    l.windows = vec![window("address:0x1", "org.gnome.Nautilus", "Documents")];
    l.history = history(&[("app:org.gnome.Nautilus.desktop", 2)]);
    let hits = l.rank(Mode::All, "files");
    assert_eq!(hits.iter().map(|h| h.source).collect::<Vec<_>>(), [Source::App(1), Source::Window(0)], "the app row first");
    assert_eq!(hits[0].score, hits[1].score, "the window still matches through the app");
    assert_eq!(hits[1].frecency, 0, "but takes nothing of the app's frecency");
    l.history = history(&[]);
    assert_eq!(
        l.sources(Mode::All, "fil"),
        [Source::App(1), Source::Window(0)],
        "no exact name, no frecency: the tie still goes to the app, not the window kind"
    );
    assert_eq!(l.sources(Mode::Windows, "files"), [Source::Window(0)], "Windows mode still finds it");
    assert_eq!(l.sources(Mode::All, "docu"), [Source::Window(0)], "by its own title");
}

#[test]
fn a_window_cannot_pass_the_app_it_claims_through_its_class_or_frecency() {
    let mut l = Lists::new();
    // The class alone is the whole of the app's id: it would outscore the app's name match.
    l.windows = vec![window("id:1", "org.mozilla.firefox", "Login")];
    for text in ["firefox", "fire", "irefo"] {
        let order = l.sources(Mode::All, text);
        let at = |s: Source| order.iter().position(|o| *o == s);
        let (app, win) = (at(Source::App(0)), at(Source::Window(0)));
        assert!(app.is_some() && win.is_some(), "{text:?}: both rows are there: {order:?}");
        assert!(app < win, "{text:?}: {order:?}");
    }
    l.history = history(&[("app:org.mozilla.firefox.desktop", 1)]);
    let hits = l.rank(Mode::All, "");
    assert!(hits.iter().filter(|h| matches!(h.source, Source::Window(_))).all(|h| h.frecency == 0), "{hits:?}");
}

#[test]
fn a_class_that_matches_better_than_the_app_does_not_lift_the_window_over_it() {
    let mut l = Lists::new();
    l.apps = vec![DesktopEntry { startup_wm_class: Some("fire".into()), ..app("z.desktop", "Zzz", None, &["xxfirexx"], "zzz") }];
    l.windows = vec![window("id:1", "fire", "Login")];
    let hits = l.rank(Mode::All, "fire");
    assert_eq!(hits.iter().map(|h| h.source).collect::<Vec<_>>(), [Source::App(0), Source::Window(0)], "{hits:?}");
}

#[test]
fn same_score_and_frecency_sort_by_name_case_insensitively_then_index() {
    let mut l = Lists::new();
    l.commands = vec!["B-tool".into(), "a-tool".into()];
    assert_eq!(l.sources(Mode::Commands, "tool"), [Source::Command(1), Source::Command(0)], "a before B, whatever the case");
    l.lines = vec!["same".into(), "other".into(), "same".into()];
    assert_eq!(l.sources(Mode::Script, "same"), [Source::Line(0), Source::Line(2)], "duplicates keep their order");
}

#[test]
fn case_and_accents_fold_smartly() {
    let l = Lists::new();
    assert_eq!(l.sources(Mode::Apps, "fire"), [Source::App(0)], "lower case matches any case");
    assert!(l.sources(Mode::Apps, "FIRE").is_empty(), "an upper case letter makes it case sensitive (smart case)");
    assert_eq!(l.sources(Mode::Apps, "cafe"), [Source::App(4)], "café found by cafe");
}

#[test]
fn empty_query_orders_per_mode() {
    let mut l = Lists::new();
    l.windows = vec![window("id:2", "Alacritty", "zsh"), window("id:1", "firefox", "Mail")];
    l.commands = vec!["awk".into(), "btop".into(), "cat".into()];
    l.lines = vec!["z".into(), "a".into()];
    l.history = history(&[("app:Alacritty.desktop", 1), ("cmd:cat", 1)]);
    assert_eq!(
        l.sources(Mode::All, ""),
        [Source::App(2), Source::App(4), Source::App(1), Source::App(0), Source::App(3), Source::Window(0), Source::Window(1)],
        "apps by frecency then name (Alacritty, Café Noir, Files, Firefox, VSCodium), then windows as given"
    );
    assert_eq!(l.sources(Mode::Windows, ""), [Source::Window(0), Source::Window(1)]);
    assert_eq!(l.sources(Mode::Commands, ""), [Source::Command(2), Source::Command(0), Source::Command(1)]);
    assert_eq!(l.sources(Mode::Script, ""), [Source::Line(0), Source::Line(1)], "input order");
    assert_eq!(l.sources(Mode::All, "   "), l.sources(Mode::All, ""), "blanks are an empty query");
}

#[test]
fn no_catalog_yet_still_lists_windows() {
    let mut l = Lists::new();
    l.apps = vec![];
    l.windows = vec![window("id:1", "firefox", "Mail")];
    assert_eq!(l.sources(Mode::All, ""), [Source::Window(0)]);
    assert_eq!(l.sources(Mode::All, "mail"), [Source::Window(0)]);
}

#[test]
fn results_are_capped() {
    let mut l = Lists::new();
    l.commands = (0..MAX_RESULTS + 100).map(|i| format!("cmd-{i:04}")).collect();
    assert_eq!(l.rank(Mode::Commands, "cmd").len(), MAX_RESULTS);
    assert_eq!(l.rank(Mode::Commands, "").len(), MAX_RESULTS);
}

#[test]
fn app_for_window_by_class() {
    let mut a = apps();
    a.push(DesktopEntry { startup_wm_class: Some("VSCodium-Window".into()), ..app("vsc.desktop", "VSC", None, &[], "vsc") });
    assert_eq!(app_for_window(&a, "firefox"), Some(0), "last dot-segment of the id");
    assert_eq!(app_for_window(&a, "org.gnome.nautilus"), Some(1), "whole id, any case");
    assert_eq!(app_for_window(&a, "foot"), Some(2), "id without .desktop");
    assert_eq!(app_for_window(&a, "codium"), Some(3), "binary of Exec");
    assert_eq!(app_for_window(&a, "vscodium-window"), Some(5), "StartupWMClass");
    assert_eq!(app_for_window(&a, "unknown"), None);
    assert_eq!(app_for_window(&a, ""), None, "an empty class matches nothing");
}

#[test]
fn command_path_finds_the_first_dir_that_has_it() {
    let dir = alpheus_base::files::testing::TempDir::new("command-path");
    std::fs::write(dir.join("btop"), b"").unwrap();
    let empty = alpheus_base::files::testing::TempDir::new("command-path-empty");
    let dirs = [empty.to_path_buf(), dir.to_path_buf()];
    assert_eq!(command_path(&dirs, "btop").as_deref(), Some(dir.join("btop").as_path()), "skips the empty dir, finds it in the next");
    assert_eq!(command_path(&dirs, "missing"), None, "not in any dir");
    assert_eq!(command_path(&[], "btop"), None, "no dirs at all");
}

#[test]
fn exec_program_is_the_first_word_s_basename() {
    assert_eq!(exec_program("firefox %u").as_deref(), Some("firefox"));
    assert_eq!(exec_program("  /usr/bin/foot -e").as_deref(), Some("foot"));
    assert_eq!(exec_program("env FOO=1 bar").as_deref(), Some("env"));
    assert_eq!(exec_program("\"/opt/My App/bin/my-app\" --x").as_deref(), Some("my-app"));
    assert_eq!(exec_program("\"/opt/a\\\"b/c\\\"d\"").as_deref(), Some("c\"d"));
    assert_eq!(exec_program(""), None);
    assert_eq!(exec_program("/usr/bin/"), None);
}

/// `exec_program` follows `exec_argv`'s quoting (single quotes, a backslash outside
/// quotes, field codes), not a hand-rolled subset of it: a single-quoted first argument
/// (valid Exec, just not the common case) must not leave a stray leading quote in the
/// basename.
#[test]
fn exec_program_follows_exec_argv_s_quoting() {
    assert_eq!(exec_program("'my app' --x").as_deref(), Some("my app"), "single-quoted, like exec_argv");
    assert_eq!(exec_program("prog\\ it\\'s"), Some("prog it's".into()), "backslash escapes outside quotes too");
}

// --- The performance pass: precomputed orders, select_nth_unstable_by, a
// frecency map and a window → app index, plus two minor correctness fixes. ---

#[test]
fn a_dmenu_line_longer_than_nucleos_matrix_limit_does_not_panic() {
    let mut l = Lists::new();
    let long = "a".repeat(5_000);
    l.lines = vec![long, "other".into()];
    assert_eq!(l.sources(Mode::Script, "aaaa"), [Source::Line(0)], "scores the long line without panicking");
}

#[test]
fn name_typed_whole_folds_accents_like_nucleo() {
    let mut l = Lists::new();
    l.commands = vec!["cafeteria".into(), "café".into()];
    assert_eq!(
        l.sources(Mode::Commands, "cafe"),
        [Source::Command(1), Source::Command(0)],
        "café, typed whole with its accent folded, beats the longer name"
    );
}

#[test]
fn app_for_window_class_match_is_unicode_case_insensitive() {
    let mut a = apps();
    a.push(DesktopEntry { startup_wm_class: Some("Éditeur".into()), ..app("ed.desktop", "Editeur", None, &[], "ed") });
    assert_eq!(app_for_window(&a, "éditeur"), Some(5), "É and é fold the same, not just ASCII letters");
}

#[test]
fn forget_windows_refreshes_links_without_recomputing_the_catalog() {
    let mut l = Lists::new();
    l.windows = vec![window("id:1", "firefox", "Mail")];
    l.commands = vec!["awk".into(), "btop".into()];
    l.history = history(&[("app:org.mozilla.firefox.desktop", 1), ("cmd:btop", 1)]);
    let mut r = Ranker::new();
    r.rank(&l.query(Mode::All, ""));
    assert_eq!((r.preparations, r.window_preparations), (1, 0), "built fresh, windows included");

    // The window's class now names a different app ("Files"), itself with no history:
    // only `forget_windows` tells the Ranker its window → app link is stale.
    l.windows = vec![window("id:1", "org.gnome.Nautilus", "Docs")];
    r.forget_windows();
    let hits = r.rank(&l.query(Mode::All, ""));
    assert_eq!((r.preparations, r.window_preparations), (1, 1), "catalog kept, only the window link refreshed");
    let window_hit = hits.iter().find(|h| matches!(h.source, Source::Window(_))).copied().unwrap();
    assert_eq!(window_hit, Hit { source: Source::Window(0), score: 0, frecency: 0 }, "no longer linked to Firefox's frecency");

    r.rank(&l.query(Mode::All, ""));
    assert_eq!((r.preparations, r.window_preparations), (1, 1), "a second rank reuses what was just refreshed");
}

#[test]
fn rank_does_not_keep_a_catalog_sized_allocation_after_truncation() {
    // Windows: `everything()` still cannot bound this one while building it (every window
    // gets a `Hit` unconditionally — there is no frecency-ordered index to slice the way
    // apps/commands/lines now have, Script lines included since the fix below). `rank()`'s
    // own `shrink_to_fit()` is what keeps a session with many windows open from carrying a
    // 20,000-entry allocation after every keystroke.
    let mut l = Lists::new();
    l.windows = (0..20_000).map(|i| window(&format!("id:{i}"), "x", &format!("win-{i:05}"))).collect();
    let hits = Ranker::new().rank(&l.query(Mode::Windows, ""));
    assert_eq!(hits.len(), MAX_RESULTS);
    assert!(hits.capacity() <= MAX_RESULTS, "capacity {} must not carry the 20,000-window scan", hits.capacity());
}

/// `everything()` appends windows after the apps slice, and the windows loop is never
/// itself capped (there are rarely many open at once): with a catalog larger than
/// `MAX_RESULTS`, apps alone could fill the budget and `rank()`'s final truncation would
/// then cut every window off the tail. Apps must leave windows their room.
#[test]
fn an_empty_all_query_reserves_room_for_every_window() {
    let mut l = Lists::new();
    l.apps = (0..MAX_RESULTS + 50).map(|i| app(&format!("a{i}.desktop"), &format!("App {i:04}"), None, &[], "x")).collect();
    l.windows = (0..5).map(|i| window(&format!("id:{i}"), "x", &format!("win-{i}"))).collect();
    let hits = l.rank(Mode::All, "");
    assert_eq!(hits.len(), MAX_RESULTS, "still capped");
    let windows_kept = hits.iter().filter(|h| matches!(h.source, Source::Window(_))).count();
    assert_eq!(windows_kept, 5, "every window must survive, not get truncated away by the apps ahead of it");
}

/// Dmenu lines must not rebuild `everything()`'s old behaviour of
/// collecting every line before the final truncate — `.take(remaining)` bounds the
/// `Vec` from the first push, so this is observable on `everything()` alone, before
/// `rank()`'s `shrink_to_fit()` ever runs (which the test above still needs, for windows).
#[test]
fn everything_bounds_script_lines_without_building_the_whole_list() {
    let mut l = Lists::new();
    l.lines = (0..20_000).map(|i| format!("line-{i:05}")).collect();
    let q = l.query(Mode::Script, "");
    let pr = Prepared::new(&q);
    let hits = Ranker::new().everything(&q, &pr);
    assert_eq!(hits.len(), MAX_RESULTS);
    assert!(hits.capacity() <= MAX_RESULTS, "capacity {} must not have built all 20,000 lines", hits.capacity());
}

/// splitmix64: deterministic, no new dependency, good enough spread for a test fixture.
struct Lcg(u64);

impl Lcg {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

/// The optimized path (precomputed `name_rank`, `select_nth_unstable_by` then a partial
/// sort) must produce exactly the same order as an obviously-correct full sort over the
/// same hits, even on a large list with heavy ties in score, frecency and name, mixed
/// case and accents (a `fold_cow` bug that mistakes "no ASCII uppercase"
/// for "nothing to fold" is caught here: on a tied list is exactly where it would bite).
#[test]
fn optimized_ranking_matches_a_reference_full_sort_on_a_large_tied_list() {
    let mut rng = Lcg(0x5EED_C0FF_EEEE_1234);
    let words = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "École", "ÉCOLE", "Ångström", "ZEBRA"];
    let commands: Vec<String> = (0..4_000u64).map(|i| format!("{}-{}", words[rng.below(words.len() as u64) as usize], i % 12)).collect();
    let hits: Vec<Hit> = (0..commands.len())
        .map(|i| Hit { source: Source::Command(i), score: rng.below(12) as u32 * SCORE_BUCKET, frecency: rng.below(40) as u32 })
        .collect();
    let typed = commands[17].clone();
    let history = History::empty(0);
    let q = Query {
        text: &typed,
        mode: Mode::Commands,
        apps: &[],
        commands: &commands,
        windows: &[],
        lines: &[],
        entries: &[],
        entry_sources: &[],
        tools: &[],
        history: &history,
        now: 0,
    };
    let pr = Prepared::new(&q);

    let actual = finish(hits.clone(), &q, &pr);

    // Reference: reads names and the typed-whole check directly, never through the
    // precomputed `name_rank`/`exact` arrays this test exists to validate.
    let typed_trimmed = typed.trim();
    let mut expected = hits;
    expected.sort_by(|a, b| {
        let (Source::Command(ia), Source::Command(ib)) = (a.source, b.source) else { unreachable!() };
        (b.score / SCORE_BUCKET)
            .cmp(&(a.score / SCORE_BUCKET))
            .then_with(|| folded_eq(&commands[ib], typed_trimmed).cmp(&folded_eq(&commands[ia], typed_trimmed)))
            .then(b.frecency.cmp(&a.frecency))
            .then_with(|| cmp_ci(&commands[ia], &commands[ib]))
            .then(ia.cmp(&ib))
    });
    expected.truncate(MAX_RESULTS);

    assert_eq!(actual, expected, "a large, mixed-case/accented, heavily tied command list");

    // Mode::All through the real `rank()` pipeline, mixing windows and apps (not
    // synthetic Hits built by hand this time): every score, exact flag and frecency
    // comes from the production path; only the name tie-break is recomputed
    // independently of `name_rank`/`fold_cow`, against the real `name()`/`is_exact()`.
    let apps: Vec<DesktopEntry> = (0..120u64)
        .map(|i| {
            let w = words[rng.below(words.len() as u64) as usize];
            app(&format!("app{i}.desktop"), &format!("{w}-{}", i % 12), None, &[], &format!("prog{i}"))
        })
        .collect();
    let windows: Vec<Toplevel> = (0..40u64)
        .map(|i| {
            let w = words[rng.below(words.len() as u64) as usize];
            window(&format!("id:{i}"), "unlinked", &format!("{w}-{}", i % 12))
        })
        .collect();
    let empty_history = History::empty(0);
    let q2 = Query {
        text: "a",
        mode: Mode::All,
        apps: &apps,
        commands: &[],
        windows: &windows,
        lines: &[],
        entries: &[],
        entry_sources: &[],
        tools: &[],
        history: &empty_history,
        now: NOW,
    };
    let mut ranker = Ranker::new();
    let actual2 = ranker.rank(&q2);
    let mut expected2 = actual2.clone();
    expected2.sort_by(|a, b| {
        (b.score / SCORE_BUCKET)
            .cmp(&(a.score / SCORE_BUCKET))
            .then_with(|| is_exact(&q2, b.source, "a").cmp(&is_exact(&q2, a.source, "a")))
            .then(b.frecency.cmp(&a.frecency))
            .then(kind(a.source).cmp(&kind(b.source)))
            .then_with(|| cmp_ci(name(&q2, a.source), name(&q2, b.source)))
            .then(index(a.source).cmp(&index(b.source)))
    });
    assert_eq!(actual2, expected2, "All mode, mixing windows and apps, through rank()");

    // Empty query: `everything()`'s precomputed `apps_empty_order` (also built from
    // `name_ranks`/`fold_cow`) must match a reference order too — apps by frecency then
    // name first (2026-10-05), then windows as given (`everything()` never sorts them).
    let q3 = Query {
        text: "",
        mode: Mode::All,
        apps: &apps,
        commands: &[],
        windows: &windows,
        lines: &[],
        entries: &[],
        entry_sources: &[],
        tools: &[],
        history: &empty_history,
        now: NOW,
    };
    let actual3 = ranker.rank(&q3);
    let (app_frecency, _) = empty_history.frecency_maps(NOW);
    let fre = |i: usize| app_frecency.get(apps[i].id.as_str()).copied().unwrap_or(0);
    let mut expected_apps: Vec<usize> = (0..apps.len()).collect();
    expected_apps.sort_by(|&a, &b| fre(b).cmp(&fre(a)).then_with(|| cmp_ci(&apps[a].name, &apps[b].name)).then(a.cmp(&b)));
    let expected3: Vec<Source> = expected_apps.into_iter().map(Source::App).chain((0..windows.len()).map(Source::Window)).collect();
    assert_eq!(
        actual3.iter().map(|h| h.source).collect::<Vec<_>>(),
        expected3,
        "empty query: apps by frecency then name, then windows as given"
    );
}

fn tool_row(name: &str, path: &str) -> ToolHitRow {
    ToolHitRow {
        name: name.into(),
        path_text: if path.is_empty() { String::new() } else { format!("{path} {name}") },
        key: String::new(),
        parent: None,
        category: None,
    }
}

/// Tool rows join All on a typed query only, never the other modes.
#[test]
fn tool_rows_join_a_typed_all_query_only() {
    let mut l = Lists::new();
    l.apps = vec![];
    l.commands = vec!["fire".into()];
    l.lines = vec!["fire".into()];
    l.windows = vec![window("id:1", "fire", "fire")];
    l.tools = vec![tool_row("Fire it", "")];
    let tool = |m: Mode, text: &str| l.sources(m, text).contains(&Source::Tool(0));
    assert!(tool(Mode::All, "fire"));
    for m in [Mode::Apps, Mode::Windows, Mode::Commands, Mode::Script, Mode::Calc, Mode::Clipboard] {
        assert!(!tool(m, "fire"), "{m:?}");
    }
    assert!(!tool(Mode::All, ""), "an empty All shows what it shows today");
    assert!(tool(Mode::Tools, "fire") && tool(Mode::Tools, ""), "the Tools mode lists them, ranked or not");
}

/// Window, App, Tool, Source entry, Command, Line: the order between kinds at equal score.
#[test]
fn the_kind_order_puts_tools_between_apps_and_source_entries() {
    let mut l = Lists::new();
    // Every kind matches "fire" with the same score: the apps by a search term of theirs (no name bonus), the rest by "Fire it".
    l.apps = vec![app("z.desktop", "Zzz", None, &["fire it"], "zzz")];
    l.windows = vec![window("id:1", "unlinked", "Fire it")];
    l.entry_sources = vec![outils()];
    l.entries = vec![SourceEntry::new(0, "Fire it")];
    l.tools = vec![tool_row("Fire it", "")];
    let order: Vec<Source> = l.sources(Mode::All, "fire");
    assert_eq!(order, [Source::Window(0), Source::App(0), Source::Tool(0), Source::Entry(0)]);
}

#[test]
fn a_tool_that_needs_its_category_ranks_below_every_name_hit() {
    let mut l = Lists::new();
    l.apps = vec![];
    l.tools = vec![tool_row("Update", "Nix"), tool_row("Nixify", "Zed")];
    assert_eq!(l.sources(Mode::All, "nix"), [Source::Tool(1), Source::Tool(0)]);
}

#[test]
fn tool_frecency_orders_equal_hits_and_the_tools_mode_keeps_the_level_order_otherwise() {
    let mut l = Lists::new();
    l.apps = vec![];
    let key = |n: &str| ToolHitRow { key: format!("tool:user:/{n}"), ..tool_row(n, "") };
    l.tools = vec![key("Alpha one"), key("Beta one")];
    l.history = History::empty(10);
    l.history.record("tool:user:/Beta one", NOW);
    assert_eq!(l.sources(Mode::All, "one"), [Source::Tool(1), Source::Tool(0)], "frecency first, in All");
    assert_eq!(l.sources(Mode::Tools, "one"), [Source::Tool(1), Source::Tool(0)], "and in the Tools mode");
    l.history = History::empty(10);
    l.tools = vec![key("Zed one"), key("Beta one")];
    assert_eq!(l.sources(Mode::All, "one"), [Source::Tool(1), Source::Tool(0)], "All: by name between equals");
    assert_eq!(l.sources(Mode::Tools, "one"), [Source::Tool(0), Source::Tool(1)], "the Tools mode: the level's order");
}

/// The Tools search keeps an entry's choices right after it, whatever ranks between them; a
/// choice whose entry missed keeps its own place; All ranks them as they come.
#[test]
fn the_tools_search_groups_choices_after_their_entry() {
    let mut l = Lists::new();
    l.apps = vec![];
    let key = |n: &str| ToolHitRow { key: format!("tool:user:/{n}"), ..tool_row(n, "") };
    let choice = |n: &str, parent, k| ToolHitRow { parent: Some((parent, k)), ..key(n) };
    l.tools = vec![key("Lock one"), key("Zed one"), choice("Lock one · now", 0, 0), choice("Lock one · later", 0, 1)];
    l.history = History::empty(10);
    l.history.record("tool:user:/Lock one · later", NOW);
    l.history.record("tool:user:/Zed one", NOW - 10);
    l.history.record("tool:user:/Zed one", NOW - 20);
    assert_eq!(l.sources(Mode::All, "one"), [Source::Tool(1), Source::Tool(3), Source::Tool(0), Source::Tool(2)], "All: as ranked");
    let grouped =
        |text: &str| -> Vec<Source> { group_choices(l.rank(Mode::Tools, text), &l.tools).into_iter().map(|h| h.source).collect() };
    assert_eq!(
        grouped("one"),
        [Source::Tool(1), Source::Tool(0), Source::Tool(3), Source::Tool(2)],
        "the entry where it ranks, its choices after it in their own order"
    );
    assert_eq!(grouped("now"), [Source::Tool(2)], "a choice alone keeps its place");
}

/// The panel's search: groups by category, each where its best result ranks, its results in rank
/// order (here the frecency decides, every name matching alike).
#[test]
fn results_are_grouped_by_category_in_best_rank_order() {
    let mut l = Lists::new();
    l.apps = vec![];
    let tool = |n: &str, category| ToolHitRow { key: format!("tool:user:/{n}"), category, ..tool_row(n, "") };
    l.tools = vec![
        tool("Alpha one", Some(1)),
        tool("Beta one", Some(0)),
        tool("Gamma one", Some(1)),
        tool("Delta", Some(2)),
        tool("Eta one", None),
    ];
    l.history = History::empty(10);
    for (name, uses) in [("Gamma one", 4), ("Beta one", 3), ("Eta one", 2), ("Alpha one", 1)] {
        for k in 0..uses {
            l.history.record(&format!("tool:user:/{name}"), NOW - k);
        }
    }
    assert_eq!(l.sources(Mode::Tools, "one"), [Source::Tool(2), Source::Tool(1), Source::Tool(4), Source::Tool(0)], "as ranked");
    let g = grouped(&l, "one");
    let order: Vec<Source> = g.hits.iter().map(|h| h.source).collect();
    assert_eq!(order, [Source::Tool(2), Source::Tool(0), Source::Tool(1), Source::Tool(4)], "Gamma's group, then Beta's, then the root's");
    assert!(g.chips.is_empty());
}

/// The panel's search of `text` over `l`'s tools, choices found by a ranker as the model finds them.
fn grouped(l: &Lists, text: &str) -> ToolGroups {
    group_by_category(&l.rank(Mode::Tools, text), &l.tools, |choice| holds_every_word(text, choice))
}

/// A hit on a choice stands for its entry (listed once, where its best hit ranks) and picks that
/// choice, the best-ranked one of each entry, when the query finds the choice's own text.
#[test]
fn a_hit_on_a_choice_lists_its_entry_once_and_picks_the_choice() {
    let mut l = Lists::new();
    l.apps = vec![];
    let tool = |n: &str, category| ToolHitRow { key: format!("tool:user:/{n}"), category, ..tool_row(n, "") };
    let choice = |n: &str, parent, k| ToolHitRow { parent: Some((parent, k)), ..tool(n, Some(0)) };
    l.tools = vec![
        tool("Lock", Some(0)),
        tool("Sleep", Some(0)),
        choice("Lock · two", 0, 0),
        choice("Lock · one", 0, 1),
        choice("Sleep · zero", 1, 0),
        choice("Sleep · twofold", 1, 1),
    ];
    let g = grouped(&l, "two");
    let order: Vec<Source> = g.hits.iter().map(|h| h.source).collect();
    assert_eq!(order, [Source::Tool(0), Source::Tool(1)], "each entry once, never a choice row");
    assert_eq!(g.chips, [(0, 0), (1, 1)], "each entry's own matching choice");
    // `lock` finds the entry's own name: its choices match only through it, none is picked.
    let g = grouped(&l, "lock");
    assert_eq!(g.hits.iter().map(|h| h.source).collect::<Vec<_>>(), [Source::Tool(0)]);
    assert!(g.chips.is_empty(), "{:?}", g.chips);
}

/// A query that matches `Entry · choice` only across the separator (`sh`: the `S` of `Scan`, the
/// `h` of `Host`) picks no chip; one that finds the choice's own text does.
#[test]
fn a_choice_matched_only_across_its_entry_picks_no_chip() {
    let mut l = Lists::new();
    l.apps = vec![];
    let tool = |n: &str| ToolHitRow { category: Some(0), ..tool_row(n, "") };
    let choice = |n: &str, k| ToolHitRow { parent: Some((0, k)), ..tool(n) };
    l.tools = vec![tool("Scan"), choice("Scan · Host discovery", 0), choice("Scan · Quick", 1)];
    assert!(l.sources(Mode::Tools, "sh").contains(&Source::Tool(1)), "the composite name matches");
    let g = grouped(&l, "sh");
    assert_eq!(g.hits.iter().map(|h| h.source).collect::<Vec<_>>(), [Source::Tool(0)]);
    assert!(g.chips.is_empty(), "{:?}", g.chips);
    assert_eq!(grouped(&l, "host").chips, [(0, 0)]);
}

/// A query picks a chip only when each of its words is in the choice's own text, whatever the
/// case: a fuzzy match scattered over it (`sn` in `Quick scan`) picks nothing.
#[test]
fn a_chip_is_picked_only_by_words_found_in_its_text() {
    let mut l = Lists::new();
    l.apps = vec![];
    let tool = |n: &str| ToolHitRow { category: Some(0), ..tool_row(n, "") };
    let choice = |n: &str, k| ToolHitRow { parent: Some((0, k)), ..tool(n) };
    l.tools = vec![tool("Probe"), choice("Probe · Quick scan (common ports)", 0), choice("Probe · Host discovery", 1)];
    assert!(l.sources(Mode::Tools, "sn").contains(&Source::Tool(1)), "the fuzzy search finds it");
    assert!(grouped(&l, "sn").chips.is_empty(), "{:?}", grouped(&l, "sn").chips);
    assert_eq!(grouped(&l, "scan").chips, [(0, 0)]);
    assert!(holds_every_word("SCAN", "Quick scan"), "whatever the case");
    assert_eq!(grouped(&l, "quick ports").chips, [(0, 0)], "every word in it");
    assert!(holds_every_word("Scan", "Quick scan"));
    assert!(!holds_every_word("quick host", "Quick scan"), "one word missing");
    assert!(!holds_every_word("  ", "Quick scan"), "no word, no pick");
}

/// The characters a query matched in a name, as character positions, sorted, each once.
#[test]
fn matched_positions_are_the_characters_the_query_found() {
    let mut r = Ranker::new();
    assert_eq!(r.marks("sh", "Schedule shutdown"), [9, 10], "the word start wins over a scattered match");
    assert_eq!(r.marks("dn sch", "Schedule shutdown"), [0, 1, 2, 13, 16], "every atom's, sorted");
    assert!(r.marks("zz", "Schedule shutdown").is_empty(), "nothing matched: no position");
    assert_eq!(r.marks("cafe", "Café"), [0, 1, 2, 3], "folded as the ranking folds");
    // A decomposed `é` is one grapheme of two characters: no position rather than shifted ones.
    let decomposed = "Cafe\u{301} bar";
    let marks = r.marks("bar", decomposed);
    let chars: Vec<char> = decomposed.chars().collect();
    let found: String = marks.iter().map(|&i| chars[i as usize]).collect();
    assert!(marks.is_empty() || found == "bar", "{marks:?} marks {found:?}");
}

/// `fold` takes an ASCII fast path (no case-folding table search): it must give what nucleo's own
/// `normalize` then `to_lower_case` give for every ASCII character, and mixed case, accents and
/// non-ASCII upper case still compare equal as nucleo folds them.
#[test]
fn folded_eq_compares_mixed_case_and_accents_as_nucleo_folds() {
    for c in (0u8..128).map(char::from) {
        assert_eq!(ranker::fold(c), nucleo_matcher::chars::to_lower_case(nucleo_matcher::chars::normalize(c)), "{c:?}");
    }
    assert!(folded_eq("Firefox Developer Edition", "fIREFOX developer EDITION"));
    assert!(folded_eq("Café", "CAFE"));
    assert!(folded_eq("ÉCOLE", "école"));
    assert!(!folded_eq("Firefox", "Firefo"));
    assert!(!folded_eq("Firefox", "Firefoxx"));
    // A mixed-case name typed in lower case (smart case: an upper-case query would match case-sensitively)
    // is "typed whole": it ranks above the longer names it also matches, whatever their frecency.
    let mut lists = Lists::new();
    lists.apps = [("a", "Calc Plus"), ("b", "CALC"), ("c", "Calculator")].iter().map(|(id, n)| app(id, n, None, &[], id)).collect();
    let hits = lists.rank(Mode::Apps, "calc");
    assert_eq!(hits.first().map(|h| h.source), Some(Source::App(1)), "{hits:?}");
}

/// The kill list's rows are searched by name and by command line.
#[test]
fn search_matches_the_name_and_the_full_command_line() {
    let row =
        |pid, name: &str, cmdline: &str| ProcRow { pid, start: 1, name: name.into(), cmdline: cmdline.into(), rss_kb: 10, cpu_pct: None };
    let list = [
        row(1, "firefox", "/nix/store/x-firefox/bin/firefox --new-window"),
        row(2, "sleep", "sleep 600"),
        row(3, "helper", "node server.js --port 8080"),
    ];
    let mut ranker = Ranker::new();
    let found = |ranker: &mut Ranker, text: &str| -> Vec<Source> { ranker.rank_procs(text, &list).iter().map(|h| h.source).collect() };
    assert_eq!(found(&mut ranker, ""), [Source::Proc(0), Source::Proc(1), Source::Proc(2)], "blank: every row, in order");
    assert_eq!(found(&mut ranker, "fire"), [Source::Proc(0)], "by name");
    assert_eq!(found(&mut ranker, "8080"), [Source::Proc(2)], "by the command line only");
    assert!(found(&mut ranker, "zzzz").is_empty());
}
