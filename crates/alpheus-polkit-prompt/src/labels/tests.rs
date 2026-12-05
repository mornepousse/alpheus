//! Tests of the polkit card's labels.

use super::*;

#[test]
fn tab_is_offered_with_several_users_only() {
    assert_eq!(keys(1), KEYS);
    assert_eq!(keys(2), format!("{KEYS}{KEYS_TAB}"));
}
