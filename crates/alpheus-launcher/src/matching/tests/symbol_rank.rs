use crate::matching::hit::Hit;
use crate::matching::ranker::Ranker;
use crate::matching::source::Source;
use crate::matching::symbol_rank::{Tier, prefix_tier, rank, starts_a_word, words};
use alpheus_launcher_kit::symbols;
use alpheus_launcher_kit::symbols::line::{self};
use alpheus_launcher_kit::symbols::lookup::line;
use alpheus_launcher_kit::symbols::row::Row;
use alpheus_launcher_kit::symbols::set::Set;
use alpheus_launcher_kit::symbols::table::Table;
use nucleo_matcher::Config;
use nucleo_matcher::Matcher;
use std::collections::HashMap;
use std::fmt::Write as _;

const EMOJI_EN: &str = "😂\tface with tears of joy\tlol|laugh|tears\t\tt\n🍭\tlollipop\tcandy|sweet\t\t\n🪷\tlotus leaf\tplant\t\t\n";
const EMOJI_FR: &str = "😂\t\t\t\n🍭\t\t\t\n🪷\t\t\t\n";
const MARKS_EN: &str = "🅰\tmark\t\t\t\n🅱\tmark\t\t\t\n";
const MARKS_FR: &str = "🅰\t\t\t\n🅱\t\t\t\n";
const ARROW_EN: &str = "→\trightwards arrow\tdirection\t\t\n";
const ARROW_FR: &str = "→\tflèche droite\tdirection\tfleche droite\n";

fn table(set: Set, en: &'static str, fr: &'static str) -> Table {
    Table { set, en, fr }
}

fn run(tables: &[Table], needle: &str, limit: usize, frecency: &[(&str, u32)]) -> Vec<Hit> {
    let frecency: HashMap<&str, u32> = frecency.iter().copied().collect();
    rank(&mut Matcher::new(Config::DEFAULT), needle, tables, limit, &frecency)
}

/// The English symbols of `hits`, read back from the fixture tables.
fn symbols_of(tables: &[Table], hits: &[Hit]) -> Vec<&'static str> {
    hits.iter()
        .map(|h| {
            let Source::Symbol(row) = h.source else { panic!("{h:?}") };
            let en = tables.iter().find(|t| t.set == row.set).map(|t| t.en).unwrap_or_default();
            line::at(en, row.en).map(|l| l.symbol).unwrap_or_default()
        })
        .collect()
}

fn row(hit: &Hit) -> Row {
    let Source::Symbol(row) = hit.source else { panic!("{hit:?}") };
    row
}

#[test]
fn words_split_on_anything_but_letters_and_digits() {
    assert_eq!(words("a|b c-d_e1").collect::<Vec<_>>(), ["a", "b", "c", "d", "e1"]);
    assert_eq!(words("  ").count(), 0);
    assert_eq!(words("d'oeil").collect::<Vec<_>>(), ["d", "oeil"]);
}

#[test]
fn prefix_tier_wants_every_needle_word() {
    assert_eq!(prefix_tier(&["red", "he"], "red heart", ""), Some(Tier::Name));
    assert_eq!(prefix_tier(&["red", "xx"], "red heart", "xx"), None);
    assert_eq!(prefix_tier(&["lol"], "lollipop", "lol"), Some(Tier::Name));
    assert_eq!(prefix_tier(&["lol"], "face", "lol|laugh"), Some(Tier::Alias));
    // A word is a prefix, never an infix.
    assert_eq!(prefix_tier(&["ear"], "heart", "heart"), None);
}

#[test]
fn name_prefix_before_alias_prefix() {
    let tables = [table(Set::Emoji, EMOJI_EN, EMOJI_FR)];
    let hits = run(&tables, "lol", 10, &[]);
    assert_eq!(
        symbols_of(&tables, &hits),
        ["🍭", "😂"],
        "lollipop (name) before the face (only in its keywords), though it is second in the table"
    );
}

#[test]
fn a_name_that_starts_with_the_needle_comes_first() {
    let tables = [table(
        Set::Emoji,
        "🌍\tglobe showing europe\t\t\t\n🇪🇺\tflag: european union\t\t\t\n💶\teuro banknote\t\t\t\n",
        "🌍\t\t\t\n🇪🇺\t\t\t\n💶\t\t\t\n",
    )];
    let hits = run(&tables, "euro", 10, &[]);
    assert_eq!(symbols_of(&tables, &hits)[0], "💶", "the others have it in their second word, though they come first in the table");
}

#[test]
fn on_equal_matches_the_shorter_name_comes_first() {
    let tables = [table(Set::Emoji, "🅰\tmark with a long name\t\t\t\n🅱\tmark\t\t\t\n", "🅰\t\t\t\n🅱\t\t\t\n")];
    assert_eq!(symbols_of(&tables, &run(&tables, "mark", 10, &[])), ["🅱", "🅰"]);
    // Frecency comes first.
    assert_eq!(symbols_of(&tables, &run(&tables, "mark", 10, &[("🅰", 3)])), ["🅰", "🅱"]);
}

#[test]
fn a_prefix_hit_keeps_fuzzy_rows_out() {
    let tables = [table(Set::Emoji, EMOJI_EN, EMOJI_FR)];
    // `lotus leaf` matches `lol` fuzzily, and does not while a prefix row exists.
    assert!(!symbols_of(&tables, &run(&tables, "lol", 10, &[])).contains(&"🪷"));
    let only_fuzzy = [table(Set::Emoji, "🪷\tlotus leaf\tplant\t\t\n", "🪷\t\t\t\n")];
    assert_eq!(symbols_of(&only_fuzzy, &run(&only_fuzzy, "lol", 10, &[])), ["🪷"]);
}

#[test]
fn french_and_english_are_both_found() {
    let tables = [table(Set::Unicode, ARROW_EN, ARROW_FR)];
    let french = run(&tables, "fleche", 10, &[]);
    assert_eq!((symbols_of(&tables, &french), row(&french[0]).french), (["→"].to_vec(), true));
    let english = run(&tables, "arrow", 10, &[]);
    assert_eq!((symbols_of(&tables, &english), row(&english[0]).french), (["→"].to_vec(), false));
    // The same tier and score in both languages is the English one.
    assert!(!row(&run(&tables, "direction", 10, &[])[0]).french);
    // Accents and capitals in the needle fold.
    assert_eq!(run(&tables, "FLÈCHE", 10, &[]), french);
}

#[test]
fn ties_go_by_frecency_then_set_then_order() {
    let tables = [table(Set::Unicode, "→\tmark\t\t\t\n", "→\t\t\t\n"), table(Set::Emoji, MARKS_EN, MARKS_FR)];
    let hits = run(&tables, "mark", 10, &[]);
    assert_eq!(symbols_of(&tables, &hits), ["🅰", "🅱", "→"], "the emoji set first, then the table's order");
    let hits = run(&tables, "mark", 10, &[("→", 100)]);
    assert_eq!(symbols_of(&tables, &hits), ["→", "🅰", "🅱"]);
    assert_eq!(hits[0].frecency, 100);
    let hits = run(&tables, "mark", 10, &[("🅱", 7)]);
    assert_eq!(symbols_of(&tables, &hits), ["🅱", "🅰", "→"]);
}

#[test]
fn at_most_limit() {
    let en: &'static str = Box::leak(
        (0..30)
            .fold(String::new(), |mut out, i| {
                let _ = writeln!(out, "{}\tmark {i}\t\t\t", char::from(b'a' + (i % 26) as u8));
                out
            })
            .into_boxed_str(),
    );
    let fr: &'static str = Box::leak(
        (0..30)
            .fold(String::new(), |mut out, i| {
                let _ = writeln!(out, "{}\t\t\t", char::from(b'a' + (i % 26) as u8));
                out
            })
            .into_boxed_str(),
    );
    let tables = [table(Set::Emoji, en, fr)];
    assert_eq!(run(&tables, "mark", 10, &[]).len(), 10);
    assert_eq!(run(&tables, "mark", 100, &[]).len(), 30);
    assert!(run(&tables, "mark", 0, &[]).is_empty());
}

#[test]
fn a_bare_needle_lists_the_recent_symbols_by_frecency() {
    let tables = [table(Set::Emoji, EMOJI_EN, EMOJI_FR), table(Set::Unicode, ARROW_EN, ARROW_FR)];
    let recents = [("→", 5), ("🍭", 9), ("\u{e000}", 99)];
    let hits = run(&tables, "", 10, &recents);
    assert_eq!(symbols_of(&tables, &hits), ["🍭", "→"], "frecency first; a symbol no table holds is skipped");
    assert!(hits.iter().all(|h| !row(h).french));
    // A needle that folds to nothing is the same list.
    assert_eq!(run(&tables, " -\u{b4}", 10, &recents), hits);
    assert_eq!(run(&tables, "", 1, &recents).len(), 1);
    assert!(run(&tables, "", 10, &[]).is_empty());
}

fn names(text: &str, limit: usize) -> Vec<&'static str> {
    let hits = Ranker::new().rank_symbols(text, limit, false, &HashMap::new());
    hits.iter().filter_map(|h| symbols::lookup::shown(row(h))).map(|l| l.name).collect()
}

#[test]
fn real_tables_find_everyday_symbols() {
    let first = |text: &str, n: usize| -> Vec<&'static str> {
        let hits = Ranker::new().rank_symbols(text, n, false, &HashMap::new());
        hits.iter().filter_map(|h| line(row(h))).map(|l| l.symbol).collect()
    };
    assert!(first("euro", 3).contains(&"\u{20ac}"), "{:?}", first("euro", 3));
    // Two dozen hearts tie on name and score: the table order puts the red one 8th.
    let hearts = first("coeur", 30);
    assert_eq!(hearts.iter().position(|s| *s == "\u{2764}\u{fe0f}"), Some(7), "{hearts:?}");
    assert_eq!(
        Ranker::new().rank_symbols("COEUR", 10, false, &HashMap::new()),
        Ranker::new().rank_symbols("coeur", 10, false, &HashMap::new())
    );
    assert_eq!(names("red heart", 5)[0], "red heart", "best first, not the first of the table");
    assert!(names("zzqx", 10).is_empty());
    assert_eq!(names("face", 3).len(), 3);
}

#[test]
fn real_tables_match_non_ascii_names() {
    assert_eq!(names("åland", 50)[0], "flag: Åland Islands", "typed with the accent");
    assert_eq!(names("Åland", 50)[0], "flag: Åland Islands", "a capital folds");
    assert!(names("côte", 50).contains(&"flag: Côte d’Ivoire"));
    assert!(names("cote", 50).contains(&"flag: Côte d’Ivoire"), "typed without the accent");
    let hits = Ranker::new().rank_symbols("d’ivoire", 50, false, &HashMap::new());
    assert!(hits.iter().any(|h| line(row(h)).is_some_and(|l| l.symbol == "\u{1F1E8}\u{1F1EE}")), "a curly apostrophe folds");
}

#[test]
fn nerd_rows_come_after_every_emoji_and_unicode_row() {
    // The Nerd id is a name-prefix hit, the Unicode symbol only an alias one, and the Nerd glyph
    // is the more used: the Nerd row still comes last.
    let tables = [
        table(Set::Nerd, "\u{f02d1}\tnf-md-arrow\t\t\t\n", ""),
        table(Set::Unicode, "→\tpointer\tarrow\t\t\n", "→\t\t\t\n"),
        table(Set::Emoji, "🏹\tbow and arrow\t\t\t\n", "🏹\t\t\t\n"),
    ];
    let hits = run(&tables, "arrow", 10, &[("\u{f02d1}", 50)]);
    assert_eq!(symbols_of(&tables, &hits), ["🏹", "→", "\u{f02d1}"]);
}

#[test]
fn nf_heart_reaches_nerd_rows() {
    let hits = Ranker::new().rank_symbols("nf heart", 5, true, &HashMap::new());
    let first = row(&hits[0]);
    assert_eq!(first.set, Set::Nerd, "{hits:?}");
    assert!(line(first).is_some_and(|l| l.name.contains("heart")));
    // The Nerd rows end the list: an emoji hit of the same needle comes before them.
    let hits = Ranker::new().rank_symbols("heart", 3000, true, &HashMap::new());
    let sets: Vec<Set> = hits.iter().map(|h| row(h).set).collect();
    let first_nerd = sets.iter().position(|s| *s == Set::Nerd).expect("a Nerd heart");
    assert!(sets[first_nerd..].iter().all(|s| *s == Set::Nerd), "a Nerd row before an emoji or Unicode one");
    assert!(first_nerd > 0);
}

#[test]
fn nerd_absent_without_a_nerd_font() {
    for needle in ["nf heart", "heart", "nf-md-heart"] {
        let hits = Ranker::new().rank_symbols(needle, 3000, false, &HashMap::new());
        assert!(hits.iter().all(|h| row(h).set != Set::Nerd), "{needle}");
    }
}

#[test]
fn a_nerd_recent_without_a_nerd_font_is_skipped() {
    let recents: HashMap<&str, u32> = [("\u{f02d1}", 9), ("\u{20ac}", 1)].into();
    let symbols = |nerd: bool| -> Vec<&'static str> {
        let hits = Ranker::new().rank_symbols("", 10, nerd, &recents);
        hits.iter().filter_map(|h| line(row(h))).map(|l| l.symbol).collect()
    };
    assert_eq!(symbols(false), ["\u{20ac}"]);
    assert_eq!(symbols(true), ["\u{f02d1}", "\u{20ac}"]);
}

#[test]
fn a_word_prefix_is_found_after_a_non_word_character_only() {
    assert!(starts_a_word("red heart", "he"));
    assert!(starts_a_word("nf-cod-heart", "heart"));
    assert!(starts_a_word("heart", "heart"));
    // An infix that precedes the real word start, and one inside a word.
    assert!(starts_a_word("heart ear", "ear"));
    assert!(!starts_a_word("heart", "ear"));
    // A letter before it, even a non-ASCII one, makes it an infix.
    assert!(!starts_a_word("éa", "a"));
    assert!(starts_a_word("é a", "a"));
    assert!(starts_a_word("α1 1b", "1b"));
    assert!(!starts_a_word("", "a"));
    assert!(starts_a_word("a", "") && !starts_a_word("--", ""));
}

/// The rows the `limit` keeps are the first of the whole ranking: a row with `limit` rows of a
/// better group ahead is not scored, and that must not change what is shown.
#[test]
fn a_small_limit_shows_the_head_of_the_whole_ranking() {
    for needle in ["c", "a", "ar", "he", "nf c", "flech", "e"] {
        let all = Ranker::new().rank_symbols(needle, usize::MAX >> 1, true, &HashMap::new());
        for limit in [1, 5, 10, 50] {
            let few = Ranker::new().rank_symbols(needle, limit, true, &HashMap::new());
            assert_eq!(few, all[..limit.min(all.len())], "{needle:?} limit {limit}");
        }
    }
}
