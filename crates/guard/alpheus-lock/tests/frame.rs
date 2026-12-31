//! The lock screen's whole frame as a checksum: the figure was recorded before the surface crate
//! took the painting, and never changes with a move: a different hash is a different pixel.

use alpheus_common::config::font::FontConfig;
use alpheus_common::theme::roles::Roles;
use alpheus_lock::password::show::Show;
use alpheus_lock::password::tone::Tone;
use alpheus_lock::screen::painter::Painter;
use alpheus_lock::screen::view::View;

const LOCK_FRAME: u64 = 2_625_272_832_152_690_933;

/// FNV-1a over the buffer: enough to tell one pixel apart, with no dependency.
fn hash(px: &[u8]) -> u64 {
    px.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn the_lock_content_paints_the_same_pixels() {
    let (mut painter, warnings) = Painter::new(Roles::default(), &FontConfig::default());
    assert!(warnings.is_empty(), "{warnings:?}");
    let view = View { time: "12:34", date: "Friday 9 October", field: Some(Show::Dots(5)), caps: true, layout: None, detail: None };
    let wrong = View { field: Some(Show::Message("Wrong password", Tone::Error)), caps: false, ..view };
    let mut all = Vec::new();
    for (scale, v) in [(1, view), (2, wrong)] {
        let (w, h) = painter.content_size(scale).unwrap();
        let mut px = vec![0u8; (w * h * 4) as usize];
        painter.content(&mut px, w, h, scale, &v);
        all.extend_from_slice(&px);
    }
    assert_eq!(hash(&all), LOCK_FRAME);
}
