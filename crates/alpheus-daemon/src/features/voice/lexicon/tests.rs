use super::*;

fn lex(text: &str) -> Lexicon {
    Lexicon::parse(text)
}

#[test]
fn whole_words_only() {
    assert_eq!(lex("git = guite").apply("git et github"), "guite et github");
    assert_eq!(lex("écrit = écrite").apply("réécrit"), "réécrit");
    assert_eq!(lex("git = guite").apply("(git)"), "(guite)");
}

#[test]
fn case_does_not_matter() {
    assert_eq!(lex("git = guite").apply("Git"), "guite");
    assert_eq!(lex("GIT = guite").apply("git"), "guite");
}

#[test]
fn the_longest_entry_wins() {
    let l = lex("pull = poule\npull request = poule riqouest");
    assert_eq!(l.apply("une pull request"), "une poule riqouest");
    // whatever the order of the lines
    let l = lex("pull request = poule riqouest\npull = poule");
    assert_eq!(l.apply("une pull request"), "une poule riqouest");
}

#[test]
fn a_replacement_is_not_matched_again() {
    assert_eq!(lex("a = b\nb = c").apply("a b"), "b c");
}

#[test]
fn broken_lines_and_comments_are_skipped() {
    assert_eq!(lex("# x\nrien\n= vide\nvide =\n").len(), 0);
    let l = lex("# x\nrien\n= vide\nvide =\ngit = guite\n");
    assert_eq!(l.len(), 1);
    assert_eq!(l.apply("git"), "guite");
}

#[test]
fn the_caps_hold() {
    let many: String = (0..2001).map(|i| format!("mot{i} = x\n")).collect();
    assert_eq!(lex(&many).len(), MAX_ENTRIES);
    let dir = crate::launcher::testing::TempDir::new("voice-lexicon");
    let big = dir.join("big");
    std::fs::write(&big, vec![b'a'; MAX_BYTES + 1]).unwrap();
    assert!(load(&big).is_err());
    let ok = dir.join("ok");
    std::fs::write(&ok, "git = guite\n").unwrap();
    assert_eq!(load(&ok).unwrap().len(), 1);
    std::fs::write(&ok, [0xff, 0xfe]).unwrap();
    assert!(load(&ok).is_err());
    assert!(load(&dir.join("absent")).is_err());
}
