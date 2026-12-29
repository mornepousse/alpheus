//! What a whole `bar.toml` gives for `resources.rs`.

use crate::bar::bar_config::BarConfig;
use crate::modules::resources::gpu_metric::GpuMetric;
use crate::modules::resources::{DISKS, NET_INTERFACE_MAX};
use std::path::PathBuf;

#[test]
fn actions_and_resources_defaults_and_settings() {
    let d = BarConfig::default();
    assert!(d.actions.open_tab.is_none());
    assert_eq!(d.actions.resources.as_slice(), ["foot", "-e", "btop"]);
    assert_eq!((d.resources.interval, d.resources.sensor.as_str()), (2, ""));
    let text = "[actions]\nopen_tab = [\"my-panel\", \"--tab\", \"{tab}\"]\nresources = [\"foot\", \"htop\"]\n[resources]\ninterval = 5\nsensor = \"k10temp\"\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!(alpheus_common::exec::argv::words(c.actions.open_tab.as_ref()), ["my-panel", "--tab", "{tab}"]);
    assert_eq!(c.actions.resources.as_slice(), ["foot", "htop"]);
    assert_eq!((c.resources.interval, c.resources.sensor.as_str()), (5, "k10temp"));
}

#[test]
fn net_interface_defaults_empty_and_parses() {
    assert_eq!(BarConfig::default().resources.net_interface, "");
    let c = BarConfig::from_text("[resources]\nnet_interface = \"wlan0\"\n").unwrap();
    assert_eq!(c.resources.net_interface, "wlan0");
    let longest = "a".repeat(NET_INTERFACE_MAX);
    let c = BarConfig::from_text(&format!("[resources]\nnet_interface = \"{longest}\"\n")).unwrap();
    assert_eq!(c.resources.net_interface, longest, "15 bytes accepted");
}

#[test]
fn net_interface_rejects_a_bad_name_without_naming_it() {
    for bad in ["a".repeat(NET_INTERFACE_MAX + 1), "a/b".into(), "a:b".into(), "a b".into()] {
        let e = BarConfig::from_text(&format!("[resources]\nnet_interface = \"{bad}\"\n")).unwrap_err();
        assert!(e.contains("resources.net_interface"), "{e}");
        assert!(!e.contains(&bad), "the value stays out of the message: {e}");
    }
}

#[test]
fn gpu_metric_parses_its_four_words() {
    assert_eq!(BarConfig::default().resources.gpu_metric, GpuMetric::Auto);
    for (word, want) in [("auto", GpuMetric::Auto), ("usage", GpuMetric::Usage), ("temp", GpuMetric::Temp), ("both", GpuMetric::Both)] {
        let c = BarConfig::from_text(&format!("[resources]\ngpu_metric = \"{word}\"\n")).unwrap();
        assert_eq!(c.resources.gpu_metric, want, "{word}");
    }
    assert!(BarConfig::from_text("[resources]\ngpu_metric = \"load\"\n").is_err());
}

#[test]
fn disk_keys_default_and_parse() {
    let d = BarConfig::default().resources;
    assert_eq!((d.disk_mounts.len(), d.disk_interval), (0, 15));
    let c = BarConfig::from_text("[resources]\ndisk_mounts = [\"/\", \"/fictional/data\"]\ndisk_interval = 60\n").unwrap();
    assert_eq!(c.resources.disk_mounts, [PathBuf::from("/"), PathBuf::from("/fictional/data")]);
    assert_eq!(c.resources.disk_interval, 60);
    let c = BarConfig::from_text("[resources]\ndisk_interval = 1\n").unwrap();
    assert_eq!(c.resources.disk_interval, 1, "the lower bound is accepted");
    let c = BarConfig::from_text("[resources]\ndisk_interval = 300\n").unwrap();
    assert_eq!(c.resources.disk_interval, 300, "the upper bound is accepted");
    let four = "disk_mounts = [\"/fictional/a\", \"/fictional/b\", \"/fictional/c\", \"/fictional/d\"]";
    assert_eq!(BarConfig::from_text(&format!("[resources]\n{four}\n")).unwrap().resources.disk_mounts.len(), DISKS);
}

#[test]
fn disk_mounts_rejects_bad_entries_without_naming_them() {
    let five = "[\"/fictional/a\", \"/fictional/b\", \"/fictional/c\", \"/fictional/d\", \"/fictional/e\"]";
    let e = BarConfig::from_text(&format!("[resources]\ndisk_mounts = {five}\n")).unwrap_err();
    assert!(e.contains("resources.disk_mounts"), "{e}");
    assert!(!e.contains("/fictional"), "no path in the message: {e}");
    let e = BarConfig::from_text("[resources]\ndisk_mounts = [\"/fictional/a\", \"fictional\"]\n").unwrap_err();
    assert!(e.contains("resources.disk_mounts") && e.contains("entry 2"), "{e}");
    assert!(!e.contains("fictional"), "no path in the message: {e}");
    let e = BarConfig::from_text("[resources]\ndisk_mounts = [\"/fictional/a\", \"/fictional/b\", \"/fictional/a\"]\n").unwrap_err();
    assert!(e.contains("resources.disk_mounts") && e.contains("entry 3"), "{e}");
    assert!(!e.contains("fictional"), "no path in the message: {e}");
    // A `..` would let a path escape the mount point it is matched against without being resolved.
    let e = BarConfig::from_text("[resources]\ndisk_mounts = [\"/fictional/data/../nfs\"]\n").unwrap_err();
    assert!(e.contains("resources.disk_mounts") && e.contains("entry 1") && e.contains(".."), "{e}");
    assert!(!e.contains("fictional"), "no path in the message: {e}");
    for bad in [0, 301] {
        let e = BarConfig::from_text(&format!("[resources]\ndisk_interval = {bad}\n")).unwrap_err();
        assert!(e.contains("resources.disk_interval"), "{e}");
    }
}

#[test]
fn resources_show_defaults_and_validation() {
    use crate::modules::resources::resource_item::ResourceItem::*;
    let d = BarConfig::default();
    assert_eq!(d.resources.show, [Cpu, Memory, Temperature]);
    assert_eq!(d.resources.gpu_sensor, "");
    assert_eq!(BarConfig::from_text("[resources]\nshow = [\"gpu\", \"net\"]\n").unwrap().resources.show, [Gpu, Net]);
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[resources]\nshow = [\"cpu\", \"cpu\"]").contains("resources.show: duplicate \"cpu\""));
    assert!(err("[resources]\nshow = [\"fan\"]").contains("unknown variant"));
    let e = err("[resources]\nshow = []");
    assert!(e.contains("resources.show empty") && e.contains("remove \"resources\" from modules instead"), "{e}");
}

#[test]
fn actions_and_resources_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[resources]\ninterval = 0").contains("resources.interval"));
    assert!(err("[resources]\ninterval = 61").contains("resources.interval"));
    assert_eq!(err("[actions]\nopen_tab = [\" \"]"), "a command's program is blank, line 2");
    assert_eq!(err("[actions]\nresources = []"), "a command is empty (expected: a list such as [program, argument]), line 2");
    assert_eq!(err("[actions]\nresources = [\" \"]"), "a command's program is blank, line 2");
    assert!(err("[resources]\nperiod = 2").contains("period"), "unknown key refused");
    let c = BarConfig::from_text("[resources]\ninterval = 60").unwrap();
    assert_eq!(c.resources.interval, 60, "bound included");
}

/// `[resources] graph` (retired in 0.4.5) is refused as any unknown key, whatever its value.
#[test]
fn resources_graph_is_refused_as_an_unknown_key() {
    for text in ["[resources]\ngraph = 20", "[resources]\ngraph = 0", "[resources]\ngraph = 61"] {
        let e = BarConfig::from_text(text).unwrap_err();
        assert!(e.contains("unknown field `graph`"), "{text:?}: {e}");
    }
    assert!(BarConfig::from_text("[resources]\ninterval = 5").unwrap().notes.is_empty());
}
