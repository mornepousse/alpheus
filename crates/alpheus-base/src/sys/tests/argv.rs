//! Tests of the argv template.

use crate::sys::argv::fill;

fn argv(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_whole_element_is_replaced_and_stays_one_argument() {
    let out = fill(&argv(&["tool", "{a}", "x{a}"]), &[("{a}", "/run/a b/-c")]);
    assert_eq!(out, argv(&["tool", "/run/a b/-c", "x{a}"]));
}
