//! Tests of the figures: their colours, their pieces, their width.

use crate::resources::{
    layout::WIDTH,
    popup::ResourcesPopup,
    series::series,
    tests::support::{newest_point_of, resources_with_history, row_texts},
};
use alpheus_bar::layout::grid::hue::Hue;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::widgets::boxed::Boxed;
use alpheus_config::modules::resources::{
    ResourcesConfig,
    resource_item::ResourceItem::{Gpu, Net, Temperature},
};
use alpheus_sources::resources::{gpu_busy::GpuBusy, history::HISTORY, net_rate::NetRate, sample::Sample};

#[test]
fn a_temperature_from_85_is_in_the_error_colour_and_the_net_figure_leads_with_its_peak() {
    let c = ResourcesConfig { show: vec![Temperature], ..ResourcesConfig::default() };
    let figure_styles = |t: i16| {
        let b = ResourcesPopup::default().render(&resources_with_history(&[Sample { temperature: Some(t), ..Sample::default() }]), &c);
        let cells = b.rows[1].cells();
        let text = b.rows[1].text();
        let at = text.trim_end().chars().count() - format!("{t}°").chars().count();
        cells[at..at + format!("{t}°").chars().count()].iter().map(|x| x.style).collect::<Vec<_>>()
    };
    assert!(figure_styles(85).iter().all(|s| *s == Style::ERROR));
    assert!(figure_styles(84).iter().all(|s| *s == Style::hue(Hue::Red)));
    let c = ResourcesConfig { show: vec![Net], ..ResourcesConfig::default() };
    let peak = Sample { net: Some(NetRate { down: 3_565_158, up: 0 }), ..Sample::default() };
    let now = Sample { net: Some(NetRate { down: 1_258_291, up: 81_920 }), ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[peak, now]), &c);
    let row = &row_texts(&b)[1];
    assert!(row.ends_with("peak 3.4M \u{f01da} 1.2M \u{f0552} 80K"), "{row:?}");
    let style_of = |needle: &str| {
        let chars = b.rows[1].text().chars().collect::<Vec<_>>();
        let hay: String = chars.iter().collect();
        let col = hay[..hay.find(needle).expect(needle)].chars().count();
        b.rows[1].cells()[col].style
    };
    assert_eq!(style_of("peak"), Style::MUTED);
    assert_eq!(style_of("1.2M"), Style::hue(Hue::Cyan));
}

#[test]
fn the_intel_estimate_reads_active() {
    let c = ResourcesConfig { show: vec![Gpu], ..ResourcesConfig::default() };
    let s = Sample { gpu_busy: Some(GpuBusy { percent: 25, idle_based: true }), ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[s]), &c);
    assert!(row_texts(&b)[1].ends_with("active 25%"), "{:?}", row_texts(&b)[1]);
    let row = b.rows[1].text();
    let col = row[..row.find("active").unwrap()].chars().count();
    assert_eq!(b.rows[1].cells()[col].style, Style::MUTED, "the word is dim");
    let col = row[..row.find("25%").unwrap()].chars().count();
    assert_eq!(b.rows[1].cells()[col].style, Style::hue(Hue::Purple));
    let exact = Sample { gpu_busy: Some(GpuBusy { percent: 25, idle_based: false }), ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[exact]), &c);
    assert!(!b.rows[1].text().contains("active"), "amdgpu's busy share is no estimate");
}

#[test]
fn the_gpu_block_shows_vram_and_plots_usage() {
    let busy = |p| Some(GpuBusy { percent: p, idle_based: false });
    let c = ResourcesConfig { show: vec![Gpu], ..ResourcesConfig::default() };
    let s = Sample { gpu_busy: busy(23), vram: Some(41), ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[s]), &c);
    let row = &row_texts(&b)[1];
    assert!(row.ends_with("vram 41% 23%"), "{row:?}");
    let style_of = |b: &Boxed, needle: &str| {
        let hay = b.rows[1].text();
        let col = hay[..hay.find(needle).expect(needle)].chars().count();
        b.rows[1].cells()[col].style
    };
    assert_eq!(style_of(&b, "vram"), Style::MUTED);
    assert_eq!(style_of(&b, "23%"), Style::hue(Hue::Purple));
    // Usage and degrees together: the degrees follow, in the error colour from 85 °C.
    let both = Sample { gpu_busy: busy(23), vram: Some(41), gpu: Some(90), ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[both]), &c);
    assert!(row_texts(&b)[1].ends_with("vram 41% 23% 90°"), "{:?}", row_texts(&b)[1]);
    assert_eq!(style_of(&b, "90°"), Style::ERROR);
    // The graph plots usage when any sample of the ring has it, the degrees otherwise.
    let h = resources_with_history(&[Sample { gpu: Some(54), ..Sample::default() }, both]).history;
    let points = &series(Gpu, 0, &h)[0];
    assert_eq!(&points[HISTORY - 2..], &[None, Some(230)], "usage permille, a sample without usage is a gap");
    assert_eq!(newest_point_of(Gpu, Sample { gpu: Some(54), ..Sample::default() }), Some(540), "no usage anywhere: degrees");
}

/// The widest net row: `peak` and both rates at the five-cell cap (`9999G`; 1023 MiB/s itself reads
/// `1.0G`). It must fit the inner cells and leave the icon and the name untouched.
#[test]
fn the_net_row_fits_at_the_maximum_rate() {
    let c = ResourcesConfig { show: vec![Net], ..ResourcesConfig::default() };
    let max = 10_000 * 1024 * 1024 * 1024;
    let s = Sample { net: Some(NetRate { down: max, up: max }), ..Sample::default() };
    let b = ResourcesPopup::default().render(&resources_with_history(&[s]), &c);
    let row = &row_texts(&b)[1];
    assert!(row.ends_with("peak 9999G \u{f01da} 9999G \u{f0552} 9999G"), "{row:?}");
    let width = text_width(row.trim_start());
    assert!(width <= WIDTH - 2, "{width} cells in {row:?}: the inner width is {}", WIDTH - 2);
    let name = row.find("Network").expect("the name survives");
    let figure = row.find("peak").expect("the figure");
    assert!(name + "Network".len() < figure, "the figure overwrote the name: {row:?}");
}
