//! Tests of the graphs' scales and their edges.

use crate::resources::{
    series::{NET_FLOOR, net_top, series},
    tests::support::{history_of_one, newest_point_of, resources_with_history},
};
use alpheus_config::modules::resources::resource_item::ResourceItem::{Cpu, Disk, Gpu, Memory, Net, Temperature};
use alpheus_sources::resources::{history::HISTORY, net_rate::NetRate, sample::Sample};

#[test]
fn each_item_scales_to_permille_and_the_edges_never_overflow_or_divide_by_zero() {
    for (cpu, want) in [(0u8, 0u16), (50, 500), (100, 1000)] {
        assert_eq!(newest_point_of(Cpu, Sample { cpu: Some(cpu), ..Sample::default() }), Some(want), "cpu {cpu}");
    }
    assert_eq!(newest_point_of(Disk, Sample { disks: [Some(62), None, None, None], ..Sample::default() }), Some(620));
    let mem = Sample { memory: Some(61), memory_total: Some(155), ..Sample::default() };
    assert_eq!(newest_point_of(Memory, mem), Some(61 * 1000 / 155));
    assert_eq!(newest_point_of(Memory, Sample { memory: Some(61), memory_total: None, ..Sample::default() }), None, "no total, no point");
    assert_eq!(
        newest_point_of(Memory, Sample { memory: Some(61), memory_total: Some(0), ..Sample::default() }),
        None,
        "a zero total: no divide"
    );
    assert_eq!(newest_point_of(Memory, Sample { memory: Some(900), memory_total: Some(155), ..Sample::default() }), Some(1000), "capped");
    for (t, want) in [(-5i16, 0u16), (54, 540), (130, 1000)] {
        assert_eq!(newest_point_of(Temperature, Sample { temperature: Some(t), ..Sample::default() }), Some(want), "{t}°");
        assert_eq!(newest_point_of(Gpu, Sample { gpu: Some(t), ..Sample::default() }), Some(want), "gpu {t}°");
    }
    // The ring is always HISTORY long: leading gaps until it is full (a fixed time axis).
    let h = history_of_one(Sample { cpu: Some(50), ..Sample::default() });
    let s = &series(Cpu, 0, &h)[0];
    assert_eq!(s.len(), HISTORY);
    assert!(s[..HISTORY - 1].iter().all(Option::is_none) && s[HISTORY - 1] == Some(500));

    let zero = Sample { net: Some(NetRate { down: 0, up: 0 }), ..Sample::default() };
    let h = history_of_one(zero);
    assert_eq!(net_top(&h), Some(NET_FLOOR));
    let n = series(Net, 0, &h);
    assert_eq!(n.len(), 2, "down and up");
    assert!(n.iter().all(|s| s[HISTORY - 1] == Some(0)));
    let huge = Sample { net: Some(NetRate { down: u64::MAX, up: 1 }), ..Sample::default() };
    let h = history_of_one(huge);
    assert_eq!(net_top(&h), Some(u64::MAX));
    assert_eq!(series(Net, 0, &h)[0][HISTORY - 1], Some(1000), "no overflow");
    assert_eq!(series(Net, 0, &h)[1][HISTORY - 1], Some(0));
    let none = history_of_one(Sample::default());
    assert_eq!(net_top(&none), None);
    assert!(series(Net, 0, &none).iter().all(|s| s.iter().all(Option::is_none)));
    let half = history_of_one(Sample { net: Some(NetRate { down: NET_FLOOR * 2, up: NET_FLOOR }), ..Sample::default() });
    assert_eq!(series(Net, 0, &half)[1][HISTORY - 1], Some(500), "both over the one top");
}

/// A pass with no net reading (no route for a moment) is skipped: the search neither stops there
/// (the second case, where the highest comes after the gap) nor starts over there (the first, where
/// the highest comes before it and lower samples follow).
#[test]
fn the_network_top_skips_a_sample_with_no_reading_and_goes_on() {
    let rate = |down: u64, up: u64| Sample { net: Some(NetRate { down, up }), ..Sample::default() };
    let h =
        resources_with_history(&[rate(NET_FLOOR * 4, 0), Sample::default(), rate(NET_FLOOR * 2, NET_FLOOR * 3), Sample::default()]).history;
    assert_eq!(net_top(&h), Some(NET_FLOOR * 4), "the highest before a gap still counts, lower samples following it");
    let h = resources_with_history(&[rate(NET_FLOOR * 2, 0), Sample::default(), rate(NET_FLOOR * 5, 0)]).history;
    assert_eq!(net_top(&h), Some(NET_FLOOR * 5), "a higher sample after the gap counts too");
}
