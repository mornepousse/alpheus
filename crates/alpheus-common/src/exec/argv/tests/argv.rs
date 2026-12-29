//! Tests of `Argv`: what it refuses, what it hands out, and its size.

use super::super::{Argv, ArgvError, Override};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[test]
fn a_program_and_its_arguments_are_kept_as_written() {
    let argv = Argv::new(words(&["foot", "-e", "", "a b"])).unwrap();
    assert_eq!(argv.program(), "foot");
    assert_eq!(argv.args(), ["-e", "", "a b"]);
    assert_eq!(argv.as_slice(), ["foot", "-e", "", "a b"]);
    assert_eq!(Argv::new(words(&["-x"])).map(|a| a.program().to_string()), Ok("-x".to_string()));
}

#[test]
fn an_empty_command_is_refused() {
    assert_eq!(Argv::new(Vec::new()), Err(ArgvError::Empty));
}

#[test]
fn a_blank_program_is_refused() {
    for program in ["", " ", "\t\n"] {
        assert_eq!(Argv::new(words(&[program, "x"])), Err(ArgvError::BlankProgram), "{program:?}");
    }
}

#[test]
fn a_nul_anywhere_is_refused() {
    for list in [&["a\0b"][..], &["a", "\0"], &["a", "b", "c\0"]] {
        assert_eq!(Argv::new(words(list)), Err(ArgvError::Nul), "{list:?}");
    }
}

#[test]
fn the_refusals_say_fixed_words() {
    assert_eq!(ArgvError::Empty.to_string(), "a command is empty (expected: a list such as [program, argument])");
    assert_eq!(ArgvError::BlankProgram.to_string(), "a command's program is blank");
    assert_eq!(ArgvError::Nul.to_string(), "an argument of a command holds a NUL");
}

#[test]
fn a_fixed_command_is_the_words_of_the_code() {
    assert_eq!(Argv::fixed(&["wpctl", "status"]).as_slice(), ["wpctl", "status"]);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "not a command")]
fn a_wrong_fixed_command_fails_its_test() {
    let _ = Argv::fixed(&[" "]);
}

#[test]
fn with_hands_the_program_apart_from_its_arguments() {
    let argv = Argv::fixed(&["a", "b", "c"]);
    let seen = argv.with(|program, args| format!("{program}|{}", args.join(",")));
    assert_eq!(seen, "a|b,c");
    assert_eq!(Argv::fixed(&["a"]).with(|_, args| args.len()), 0);
}

#[test]
fn after_puts_the_wrapper_in_front() {
    let front = Argv::fixed(&["foot", "-e"]);
    let wrapped = Argv::fixed(&["htop", "-d"]).after(&front);
    assert_eq!(wrapped.as_slice(), ["foot", "-e", "htop", "-d"]);
}

#[test]
fn a_command_is_no_bigger_than_a_list() {
    let list = size_of::<Vec<String>>();
    assert_eq!(size_of::<Argv>(), list);
    assert_eq!(size_of::<Option<Argv>>(), list);
    assert_eq!(size_of::<Override>(), list);
}

/// A file's errors have their quoted runs blanked before they are logged (bar.toml): the words
/// hold none, so they read the same in every file.
#[test]
fn the_refusals_hold_no_quote() {
    for e in [ArgvError::Empty, ArgvError::BlankProgram, ArgvError::Nul] {
        assert!(!e.to_string().contains('"'), "{e}");
    }
}
