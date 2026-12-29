//! The tests of `sources/lines.rs`.

use crate::sources::lines::{clean, lines, run_argv, split};
use alpheus_common::exec::argv::Argv;

#[test]
fn clean_keeps_a_flag_and_turns_separators_into_spaces() {
    assert_eq!(clean("a\u{2028}b\u{2029}c\td"), "a b cd", "the tab is dropped as before");
    let flag = "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}";
    assert_eq!(clean(flag), flag);
}

#[test]
fn split_gives_the_entry_and_its_path() {
    assert_eq!(split("Captures · Screenshot zone"), (Some("Captures".to_string()), "Screenshot zone"));
    assert_eq!(split("Apparence · Schéma couleurs · Vibrant"), (Some("Apparence › Schéma couleurs".to_string()), "Vibrant"));
    assert_eq!(split("Verrouiller"), (None, "Verrouiller"));
    assert_eq!(split("Wi-Fi·Off"), (None, "Wi-Fi·Off"), "a middle dot without its spaces is text");
}

#[test]
fn split_handles_odd_separators() {
    assert_eq!(split("Captures · "), (None, "Captures · "), "nothing after the last separator: the whole line");
    assert_eq!(split(" · Zone"), (None, "Zone"), "an empty path is no path");
    assert_eq!(split("A ·  · B"), (Some("A".to_string()), "B"), "a blank segment is dropped");
}

#[test]
fn lines_drop_a_cut_fragment_but_keep_a_last_line() {
    assert_eq!(lines(b"a\nb\npart", true), ["a", "b"], "cut off: the fragment may be half a line");
    assert_eq!(lines(b"a\nb\nlast", false), ["a", "b", "last"], "ended by itself: a last line without a newline");
}

#[test]
fn run_argv_puts_the_whole_line_in_one_argument() {
    let run = Argv::fixed(&["my-menu", "--run", "{line}", "--then"]);
    for line in ["Captures · Screenshot zone", "it's \"quoted\" $HOME `x`", "{line}", "-rf", "a  b"] {
        assert_eq!(run_argv(&run, line).unwrap().as_slice(), ["my-menu", "--run", line, "--then"], "{line:?}");
    }
    // Only the element that is exactly `{line}` is replaced: one that merely contains it passes
    // through unchanged (launcher.toml refuses it anyway; this keeps run_argv honest on its own).
    let run = Argv::fixed(&["my-menu", "--line={line}", "{line}"]);
    assert_eq!(run_argv(&run, "Verrouiller").unwrap().as_slice(), ["my-menu", "--line={line}", "Verrouiller"]);
}
