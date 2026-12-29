//! Tests of the tab table (`state/tab_spec.rs`).

use crate::state::tab::Tab;
use crate::state::tab_spec::TABS;
use crate::state::tab_spec::digit;

#[test]
fn one_row_per_tab_in_order() {
    for (i, spec) in TABS.iter().enumerate() {
        assert_eq!(spec.tab.index(), i, "{}", spec.title);
        assert_eq!(Tab::ALL[i], spec.tab);
    }
    assert_eq!(Tab::ALL.len(), TABS.len());
}

#[test]
fn digits_one_to_nine_then_zero() {
    for i in 0..TABS.len() {
        assert_eq!(digit(i), Some(["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"][i]));
    }
    assert_eq!(digit(9), Some("0"));
    assert_eq!(digit(10), None);
    assert_eq!(digit(usize::MAX), None);
}

#[test]
fn aliases_are_folded_and_do_not_shadow_a_slug() {
    for spec in &TABS {
        for a in spec.aliases {
            assert_eq!(crate::fuzzy::fold_str(a), *a);
            assert!(TABS.iter().all(|s| s.slug != *a));
        }
    }
}
