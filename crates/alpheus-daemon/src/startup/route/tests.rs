use super::outs::chain;
use super::*;
use crate::features::quick::Out as QuickOut;

/// The order of the readers of a bar message (`FEED_ORDER`), written out a second time on purpose:
/// a reorder fails here.
#[test]
fn feed_order_is_the_documented_order() {
    use Feeder::*;
    let mut ran = Vec::new();
    through(&FEED_ORDER, |f| ran.push(f));
    assert_eq!(ran, [Quick, Osd, Hooks, Privacy, Battery, Auto, Portal, Compositor, Bar, Failed]);
    assert_eq!(FEED_ORDER.len(), 10);
    let at = |f: Feeder| FEED_ORDER.iter().position(|x| *x == f).unwrap();
    assert!(at(Quick) < at(Osd), "the panel takes a sound message's sink list before anyone reads it");
    assert!(at(Osd) < at(Bar), "the OSD compares a message with the last one the bar kept");
    assert!(at(Hooks) < at(Privacy), "a source going down is known when the privacy indicators it clears reach the hooks");
    assert!(
        [Quick, Osd, Hooks, Privacy, Battery, Auto, Portal, Compositor].iter().all(|f| at(*f) < at(Bar)),
        "every feeder reads before the bar keeps the message"
    );
    assert!(at(Bar) < at(Failed), "the system count settles after the bar applied it");
}

/// A feeder that panics loses its own reading of the message, never the next feeders' nor the bar's.
#[test]
fn a_panicking_feeder_skips_only_itself() {
    let mut ran = Vec::new();
    through(&FEED_ORDER, |f| {
        if f == Feeder::Hooks {
            panic!("a feeder's bug");
        }
        ran.push(f);
    });
    let expected: Vec<Feeder> = FEED_ORDER.into_iter().filter(|f| *f != Feeder::Hooks).collect();
    assert_eq!(ran, expected);
}

/// A chain that never ends is cut at the bound, not looped.
#[test]
fn a_quick_chain_that_never_ends_is_cut_at_the_bound() {
    let mut links = 0;
    chain(QuickOut::Refresh, |_| {
        links += 1;
        QuickOut::Refresh
    });
    assert_eq!(links, 8);
    let mut ends = 0;
    chain(QuickOut::Refresh, |_| {
        ends += 1;
        QuickOut::Nothing
    });
    assert_eq!(ends, 1, "a chain that ends stops at once");
}
