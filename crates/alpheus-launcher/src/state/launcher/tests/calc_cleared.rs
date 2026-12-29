//! The calculator's answer does not outlive the query that made it.

use super::launcher::{launcher, typed};
use crate::state::launcher::*;

#[test]
fn a_prefix_query_after_a_sum_leaves_no_answer() {
    let mut l = launcher();
    typed(&mut l, "2+2");
    assert!(l.calc.is_some(), "a sum has an answer");
    l.set_query(":smile");
    assert_eq!(l.calc, None, "the emoji prefix ranks its own rows only");
}
