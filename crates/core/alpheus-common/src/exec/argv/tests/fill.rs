//! Tests of the placeholders of a command: whole elements, or parts of one, and the re-check.

use super::super::{Argv, ArgvError, substitute};

#[test]
fn fill_replaces_whole_elements_only() {
    let template = Argv::fixed(&["{p}", "{name}", "x={name}", "{other}"]);
    let filled = template.fill(&[("{p}", "prog"), ("{name}", "-a b {p}")]).unwrap();
    assert_eq!(filled.as_slice(), ["prog", "-a b {p}", "x={name}", "{other}"]);
}

#[test]
fn fill_checks_what_it_built() {
    let template = Argv::fixed(&["{p}", "{a}"]);
    assert_eq!(template.fill(&[("{p}", " ")]), Err(ArgvError::BlankProgram));
    assert_eq!(template.fill(&[("{a}", "x\0")]), Err(ArgvError::Nul));
}

#[test]
fn substitute_replaces_inside_elements_in_a_single_pass() {
    let template = Argv::fixed(&["{p}", "--tab={tab}{tab}", "{none}"]);
    let filled = template.substitute(&[("{p}", "prog"), ("{tab}", "{p}")]).unwrap();
    assert_eq!(filled.as_slice(), ["prog", "--tab={p}{p}", "{none}"]);
}

#[test]
fn substitute_checks_what_it_built() {
    let template = Argv::fixed(&["{p}", "v={a}"]);
    assert_eq!(template.substitute(&[("{p}", "")]), Err(ArgvError::BlankProgram));
    assert_eq!(template.substitute(&[("{a}", "x\0")]), Err(ArgvError::Nul));
}

#[test]
fn a_brace_that_opens_no_placeholder_is_kept() {
    assert_eq!(substitute("a{b{q}{", &[("{q}", "v")]), "a{bv{");
}
