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
    let dir = crate::features::launcher::testing::TempDir::new("voice-lexicon");
    let at_cap: String = (0..MAX_ENTRIES).map(|i| format!("mot{i} = x\n")).collect();
    let file = dir.join("many");
    std::fs::write(&file, &at_cap).unwrap();
    assert_eq!(load(&file).unwrap().len(), MAX_ENTRIES, "2000 entries are kept");
    std::fs::write(&file, &many).unwrap();
    assert_eq!(load(&file), Err(LexiconError::TooBig), "past 2000 entries the reading goes on without the lexicon");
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

/// A path that is a FIFO is refused, and never waited on: the open must not block the loop.
#[test]
fn a_fifo_is_refused_without_blocking() {
    let dir = crate::features::launcher::testing::TempDir::new("voice-lexicon-fifo");
    let fifo = dir.join("pipe");
    let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    // SAFETY: `c` is a NUL-terminated path that lives through the call.
    let made = unsafe { libc::mkfifo(c.as_ptr(), 0o600) };
    assert_eq!(made, 0);
    let (tx, rx) = std::sync::mpsc::channel();
    let path = fifo.clone();
    std::thread::spawn(move || {
        let _ = tx.send(load(&path));
    });
    let answer = rx.recv_timeout(std::time::Duration::from_secs(2)).expect("load blocked on a FIFO");
    assert_eq!(answer, Err(LexiconError::Unreadable));
}
