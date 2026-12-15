//! Tests of the encoder against qrencode's own matrix.

use super::*;

const PAYLOAD: &str = "WIFI:S:Maison-Test;T:WPA;P:fake-pass-1234;;";
const FIXTURE: &str = include_str!("../../tests/fixtures/qr-medium.txt");

fn secret(text: &str) -> Box<Secret> {
    let mut s = Secret::new();
    assert!(text.chars().all(|c| s.push(c)));
    s
}

/// The fixture's matrix: after its command line, two characters a module, `##` dark.
fn fixture() -> Vec<Vec<bool>> {
    FIXTURE.lines().skip(1).map(|l| l.as_bytes().chunks(2).map(|m| m == b"##").collect()).collect()
}

/// The mask qrencode chose for `PAYLOAD`; qrcodegen's penalty picks another (the standard leaves the
/// choice to the encoder), so the byte-for-byte comparison forces this one.
const QRENCODE_MASK: u8 = 7;

#[test]
fn encodes_like_qrencode() {
    let want = fixture();
    let got = encode_with(&secret(PAYLOAD), Some(Mask::new(QRENCODE_MASK))).expect("a code");
    assert_eq!(usize::from(got.size()), want.len(), "the same version");
    for (y, row) in want.iter().enumerate() {
        for (x, dark) in row.iter().enumerate() {
            assert_eq!(got.dark(x as u16, y as u16), *dark, "module ({x}, {y})");
        }
    }
}

/// The standard's mask patterns: true where the mask inverts a data module.
fn inverts(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (x + y).is_multiple_of(3),
        4 => (x / 3 + y / 2).is_multiple_of(2),
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3).is_multiple_of(2),
        _ => ((x + y) % 2 + x * y % 3).is_multiple_of(2),
    }
}

/// The 15 format bits sit in row 8 and column 8 next to the finders, and as their second copy.
fn in_format_area(x: usize, y: usize, size: usize) -> bool {
    (y == 8 && (x <= 8 || x >= size - 8)) || (x == 8 && (y <= 8 || y >= size - 8))
}

#[test]
fn the_automatic_mask_only_differs_by_the_mask() {
    // Production keeps qrcodegen's own mask. Everything else is pinned by the test above: here the
    // automatic code must have the forced code's size and differ from it only where the two mask
    // patterns differ, or in the format bits that name the mask.
    let payload = secret(PAYLOAD);
    let auto = encode(&payload).expect("a code");
    let forced = encode_with(&payload, Some(Mask::new(QRENCODE_MASK))).expect("a code");
    assert_eq!(auto.size(), forced.size(), "the same version and error correction");
    let size = usize::from(auto.size());
    let segments = [QrSegment::make_bytes(payload.bytes())];
    let code = QrCode::encode_segments_advanced(&segments, QrCodeEcc::Medium, Version::MIN, Version::MAX, None, false).unwrap();
    assert_eq!(code.error_correction_level(), QrCodeEcc::Medium);
    let mask = code.mask().value();
    assert!(mask <= 7);
    for y in 0..size {
        for x in 0..size {
            let differs = auto.dark(x as u16, y as u16) != forced.dark(x as u16, y as u16);
            let patterns_differ = inverts(mask, x, y) != inverts(QRENCODE_MASK, x, y);
            assert!(!differs || patterns_differ || in_format_area(x, y, size), "module ({x}, {y}) differs outside the mask");
        }
    }
}
