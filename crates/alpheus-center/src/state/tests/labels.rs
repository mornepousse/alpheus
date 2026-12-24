//! Tests of the actions' words (`state/labels.rs`).

use crate::run::worker::op::Op;
use crate::state::labels::op_label;

#[test]
fn the_profile_operation_reads_power_profile() {
    assert_eq!(op_label(&Op::SetProfile("balanced".into())), "Power profile");
}
