//! The resources' segment: its items, their order and hues, the byte rate.

use super::super::segments::resources::*;
use super::segments::{ICONS, draw, resources, resources_with};
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_config::modules::resources::resource_item::ResourceItem;
use alpheus_sources::resources::net_rate::NetRate;
use alpheus_sources::resources::readings::Resources;
use alpheus_sources::resources::sample::Sample;

#[test]
fn resources_cpu_memory_temperature() {
    let s = Sample { cpu: Some(12), memory: Some(61), temperature: Some(45), ..Sample::default() };
    assert_eq!(
        draw(&resources(&resources_with(s)).unwrap()),
        ("\u{f061a}  12% \u{f035b} 6.1G \u{f050f}  45\u{b0}".into(), "....................".into())
    );
    let first = Sample { cpu: None, memory: None, temperature: Some(91), ..Sample::default() };
    let (t, st) = draw(&resources(&resources_with(first)).unwrap());
    assert!(t.starts_with("\u{f061a}   \u{2026}%"), "first reading: no CPU yet, its width kept: {t}");
    assert!(st.ends_with("eeeeeee"), "hot: error tint ({st})");
    assert!(resources(&Resources::default()).is_none(), "nothing read yet");
    let small = Sample { cpu: Some(9), memory: Some(5), temperature: None, ..Sample::default() };
    assert_eq!(draw(&resources(&resources_with(small)).unwrap()).0, "\u{f061a}   9% \u{f035b} 0.5G");
}

fn items(r: &Resources, show: &[ResourceItem], mc: ModuleColors) -> Option<(String, String)> {
    let cfg = alpheus_config::modules::resources::ResourcesConfig {
        show: show.to_vec(),
        ..alpheus_config::modules::resources::ResourcesConfig::default()
    };
    super::super::segments::resources::resources(r, &cfg, mc).map(|s| draw(&s))
}

#[test]
fn rate_units() {
    for (b, want) in [
        (0, "0B"),
        (512, "512B"),
        (999, "999B"),
        (1000, "1.0K"),
        (1229, "1.2K"),
        (10_240, "10K"),
        (81_920, "80K"),
        (1_022_976, "999K"),
        (1_023_488, "1.0M"),
        (1_258_291, "1.2M"),
        (5_368_709_120, "5.0G"),
        (2_000_000_000_000, "1863G"),
        (u64::MAX, "9999G"),
    ] {
        assert_eq!(rate(b), want, "{b}");
    }
}

#[test]
fn resources_extra_items_in_the_order_written() {
    use ResourceItem::*;
    let s = Sample {
        cpu: Some(12),
        memory: Some(61),
        temperature: Some(45),
        net: Some(NetRate { down: 1_258_291, up: 81_920 }),
        disks: [Some(62), None, None, None],
        gpu: Some(54),
        ..Sample::default()
    };
    let (t, _) = items(&resources_with(s), &[Gpu, Net, Disk, Cpu], ModuleColors::None).unwrap();
    assert_eq!(t, "\u{f08ae}  54\u{b0} \u{f01da} 1.2M \u{f0552}  80K \u{f02ca}  62% \u{f061a}  12%");
}

/// A byte rate changes all the time: its width is kept, so no icon follows it.
#[test]
fn a_rate_keeps_its_width() {
    let width = |down, up| {
        let s = Sample { net: Some(NetRate { down, up }), ..Sample::default() };
        items(&resources_with(s), &[ResourceItem::Net], ModuleColors::None).unwrap().1.len()
    };
    assert_eq!(width(0, 5), width(81_920, 1_258_291));
}

#[test]
fn the_bar_shows_the_fullest_disk() {
    let s = Sample { disks: [Some(40), Some(87), None, None], ..Sample::default() };
    let (t, _) = items(&resources_with(s), &[ResourceItem::Disk], ModuleColors::None).unwrap();
    assert_eq!(t, "\u{f02ca}  87%");
    let s = Sample { cpu: Some(12), disks: [None; alpheus_config::modules::resources::DISKS], ..Sample::default() };
    let (t, _) = items(&resources_with(s), &[ResourceItem::Cpu, ResourceItem::Disk], ModuleColors::None).unwrap();
    assert_eq!(t, "\u{f061a}  12%", "no reading, no disk figure");
}

#[test]
fn a_missing_source_hides_its_item() {
    use ResourceItem::*;
    let s = Sample { cpu: Some(12), ..Sample::default() };
    let (t, _) = items(&resources_with(s), &[Cpu, Net, Disk], ModuleColors::None).unwrap();
    assert_eq!(t, "\u{f061a}  12%");
    assert!(items(&resources_with(s), &[Net], ModuleColors::None).is_none());
}

#[test]
fn the_gpu_errs_from_85() {
    let at = |t| {
        let s = Sample { gpu: Some(t), ..Sample::default() };
        items(&resources_with(s), &[ResourceItem::Gpu], ModuleColors::None).unwrap().1
    };
    assert_eq!(at(84), ".".repeat(6));
    assert_eq!(at(85), "e".repeat(6));
}

#[test]
fn the_bar_shows_gpu_usage_then_both() {
    use alpheus_sources::resources::gpu_busy::GpuBusy;
    let busy = Some(GpuBusy { percent: 23, idle_based: false });
    let s = Sample { gpu_busy: busy, ..Sample::default() };
    let (t, _) = items(&resources_with(s), &[ResourceItem::Gpu], ModuleColors::None).unwrap();
    assert_eq!(t, "\u{f08ae}  23%");
    let s = Sample { gpu_busy: busy, gpu: Some(90), ..Sample::default() };
    let (t, st) = items(&resources_with(s), &[ResourceItem::Gpu], ModuleColors::None).unwrap();
    assert_eq!(t, "\u{f08ae}  23%  90\u{b0}");
    assert_eq!(st, ".".repeat(6) + &"e".repeat(5), "the degrees alone in the error colour");
    let s = Sample { gpu_busy: busy, gpu: Some(54), ..Sample::default() };
    let (_, st) = items(&resources_with(s), &[ResourceItem::Gpu], ModuleColors::Full).unwrap();
    assert_eq!(st, "p".repeat(11));
}

#[test]
fn extra_items_take_their_hues() {
    use ResourceItem::*;
    let s = Sample {
        net: Some(NetRate { down: 1_258_291, up: 81_920 }),
        disks: [Some(62), None, None, None],
        gpu: Some(54),
        ..Sample::default()
    };
    let r = resources_with(s);
    let (_, st) = items(&r, &[Net, Disk, Gpu], ModuleColors::Full).unwrap();
    assert_eq!(st, "c".repeat(13) + &"B".repeat(7) + &"p".repeat(7));
    let (_, st) = items(&r, &[Net, Disk, Gpu], ModuleColors::None).unwrap();
    assert_eq!(st, ".".repeat(27));
}

#[test]
fn net_icons_are_tinted_under_icons_and_the_figures_plain() {
    let s = Sample { net: Some(NetRate { down: 1_258_291, up: 81_920 }), ..Sample::default() };
    let (t, st) = items(&resources_with(s), &[ResourceItem::Net], ICONS).unwrap();
    assert_eq!(t, "\u{f01da} 1.2M \u{f0552}  80K");
    assert_eq!(st, "c......c.....");
}

#[test]
fn bars_and_auto_modes_emit_inline_gauges_and_spike_figures() {
    use crate::layout::bar::lay_out;
    use crate::layout::grid::style::Style;
    use alpheus_config::modules::resources::{ResourcesConfig, display::ResourceDisplay};

    let calm = Sample { cpu: Some(25), memory: Some(80), memory_total: Some(160), temperature: Some(55), ..Sample::default() };
    let cfg_bars = ResourcesConfig { display: ResourceDisplay::Bars, ..ResourcesConfig::default() };
    let seg = super::super::segments::resources::resources(&resources_with(calm), &cfg_bars, ModuleColors::None).unwrap();
    assert_eq!(seg.width(), 8, "three 2-cell gauges + two 1-cell spaces");
    let g = lay_out(std::slice::from_ref(&seg), 12, None);
    assert_eq!(g.gauges().len(), 3);
    assert_eq!((g.gauges()[0].percent, g.gauges()[1].percent), (25, 50));
    assert_eq!(g.gauges()[0].style, Style::MUTED, "calm under module_colors = none");
    assert!(g.text().trim().is_empty(), "bars mode writes no text");

    let cfg_auto = ResourcesConfig { display: ResourceDisplay::Auto, ..ResourcesConfig::default() };
    let calm_auto = super::super::segments::resources::resources(&resources_with(calm), &cfg_auto, ModuleColors::None).unwrap();
    assert_eq!(calm_auto.width(), 8, "auto at rest shows no spike figures");

    let hot = Sample { cpu: Some(92), memory: Some(80), memory_total: Some(160), temperature: Some(86), ..Sample::default() };
    let spike = super::super::segments::resources::resources(&resources_with(hot), &cfg_auto, ModuleColors::None).unwrap();
    let g = lay_out(std::slice::from_ref(&spike), 24, None);
    assert_eq!(g.gauges().len(), 3);
    assert_eq!(g.gauges()[0].style, Style::WARN, "CPU >= 85% warns");
    assert_eq!(g.gauges()[2].style, Style::ERROR, "temp >= 85 errs");
    assert!(g.text().contains("92%") && g.text().contains("86°"), "auto prints spike figures: {:?}", g.text());
}
