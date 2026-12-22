//! The vocab snapshot (split-in-place §a.4): every `pub ` line of the `alpheus-vocab` sources in an
//! `insta` snapshot `vocab.api`, and `vocab_is_data` (at most 14 files, no `fn` body over five
//! lines). Neither exists before wave A creates the crate: until then this module holds one
//! tripwire, so the crate cannot appear without its snapshot being written in the same judge commit.

use crate::source::root;

#[test]
fn the_vocab_checks_wait_for_the_vocab_crate() {
    assert!(
        !root().join("crates/alpheus-vocab").exists(),
        "alpheus-vocab exists: write `vocab_api_is_snapshotted` and `vocab_is_data` here (split-in-place §a.4)"
    );
}
