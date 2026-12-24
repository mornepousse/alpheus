//! Tests of the blocks of a configuration and of a mount's label.

use crate::resources::{
    layout::{BLOCK, blocks, monitor_row, mount_label},
    popup::ResourcesPopup,
    tests::support::{resources_with_history, row_texts},
};
use alpheus_bar::layout::grid::text_width;
use alpheus_config::modules::resources::{
    DISKS, ResourcesConfig,
    resource_item::ResourceItem::{Cpu, Disk},
};
use alpheus_sources::resources::{history::HISTORY, sample::Sample};
use std::path::{Path, PathBuf};

#[test]
fn one_block_per_mount_and_monitor_row_follows() {
    let mounts = ["/fictional/a", "/fictional/b", "/fictional/c"];
    let c =
        ResourcesConfig { show: vec![Disk, Cpu], disk_mounts: mounts.iter().map(PathBuf::from).collect(), ..ResourcesConfig::default() };
    assert_eq!(blocks(&c), [(Disk, 0), (Disk, 1), (Disk, 2), (Cpu, 0)]);
    let s = Sample { cpu: Some(12), disks: [Some(40), None, Some(87), None], ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[s]), &c);
    let t = row_texts(&b);
    assert_eq!(monitor_row(&c), 2 + 3 * 4);
    assert_eq!(t[usize::from(monitor_row(&c))], " Monitor…");
    assert_eq!(b.graphs.len(), 4);
    for (i, g) in b.graphs.iter().enumerate() {
        assert_eq!(g.row, 2 + BLOCK * i, "graph {i}");
    }
    // Each block its own path and figure, in order; a path with no reading shows `—`.
    assert!(t[1].contains("/fictional/a") && t[1].ends_with("40%"), "{:?}", t[1]);
    assert!(t[4].contains("/fictional/b") && t[4].ends_with('—'), "{:?}", t[4]);
    assert!(t[7].contains("/fictional/c") && t[7].ends_with("87%"), "{:?}", t[7]);
    assert!(t[10].contains("CPU") && t[10].ends_with("12%"), "{:?}", t[10]);
    assert_eq!(b.graphs[2].series[0].points[HISTORY - 1], Some(870), "the third block plots the third disk");
    assert_eq!(b.graphs[1].series[0].points[HISTORY - 1], None);
}

#[test]
fn a_mount_block_is_named_by_its_path_left_truncated() {
    let l = mount_label(Path::new("/fictional/very/long/path/to/a/mount"), 12);
    assert!(l.starts_with('…') && l.ends_with("a/mount"), "{l:?}");
    assert!(text_width(&l) <= 12, "{l:?}");
    assert_eq!(mount_label(Path::new("/"), 12), "/", "a short path is kept whole");
    assert_eq!(mount_label(Path::new("/fictional/a"), 0), "");
    // A long path on a full popup row still leaves the figure its place.
    let long = "/fictional/a/path/far/too/long/for/the/popup/row/to/hold/whole";
    let c = ResourcesConfig { show: vec![Disk], disk_mounts: vec![PathBuf::from(long)], ..ResourcesConfig::default() };
    let s = Sample { disks: [Some(87), None, None, None], ..Sample::default() };
    let t = row_texts(&ResourcesPopup::default().render(&resources_with_history(&[s]), &c));
    assert!(t[1].ends_with(" 87%") && t[1].contains("…") && t[1].contains("to/hold/whole"), "{:?}", t[1]);
}

#[test]
fn no_mounts_keeps_the_disk_block_name() {
    let c = ResourcesConfig { show: vec![Disk], ..ResourcesConfig::default() };
    assert_eq!(blocks(&c), [(Disk, 0)]);
    let s = Sample { disks: [Some(62), None, None, None], ..Sample::default() };
    let t = row_texts(&ResourcesPopup::default().render(&resources_with_history(&[s]), &c));
    assert!(t[1].contains("Disk") && t[1].ends_with("62%"), "{:?}", t[1]);
    assert_eq!(DISKS, 4);
}
