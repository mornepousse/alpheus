//! The tests of the wallpaper's decoder.

use super::format::Format;
use super::from_jpeg::{MAX_SEGMENTS, coefficient_bytes, frame_sampling, jpeg_target};
use super::image::{Image, cover, cover_request};
use super::*;
use alpheus_base::files::testing::TempDir;
use std::path::PathBuf;

fn png_file(
    dir: &Path,
    name: &str,
    size: Size,
    color: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
    setup: impl FnOnce(&mut png::Encoder<std::io::BufWriter<File>>),
) -> PathBuf {
    let path = dir.join(name);
    let file = std::io::BufWriter::new(File::create(&path).unwrap());
    let mut e = png::Encoder::new(file, size.0, size.1);
    e.set_color(color);
    e.set_depth(depth);
    setup(&mut e);
    e.write_header().unwrap().write_image_data(data).unwrap();
    path
}

fn rgb_png(dir: &Path, name: &str, size: Size, pixel: impl Fn(u32, u32) -> [u8; 3]) -> PathBuf {
    let mut data = Vec::new();
    for y in 0..size.1 {
        for x in 0..size.0 {
            data.extend(pixel(x, y));
        }
    }
    png_file(dir, name, size, png::ColorType::Rgb, png::BitDepth::Eight, &data, |_| {})
}

fn jpeg_file(dir: &Path, name: &str, size: Size, color: jpeg_encoder::ColorType, data: &[u8]) -> PathBuf {
    let path = dir.join(name);
    jpeg_encoder::Encoder::new_file(&path, 95).unwrap().encode(data, size.0 as u16, size.1 as u16, color).unwrap();
    path
}

type Frames = Vec<(Size, Vec<u8>)>;

/// Every frame `decode` hands over, with the verdict.
fn frames(path: &Path, sizes: &[Size], under: u32) -> (Result<(), Refused>, Frames) {
    let mut got = Vec::new();
    let r = decode(path, sizes, under, &mut |s, fill| {
        let mut f = vec![0; s.0 as usize * s.1 as usize * 4];
        fill(&mut f);
        got.push((s, f));
        true
    });
    (r, got)
}

fn pixel(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * width + x) * 4) as usize;
    [frame[i + 2], frame[i + 1], frame[i]]
}

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

#[test]
fn cover_request_covers_the_largest_size() {
    let (w, h) = cover_request((3840, 2160), &[(1366, 768)]);
    assert!(w >= 1366 && h >= 768 && w <= 3840 && h <= 2160, "{w}x{h}");
    assert!((f64::from(w) / f64::from(h) - 16.0 / 9.0).abs() < 0.01, "aspect kept: {w}x{h}");
    let (w, h) = cover_request((3840, 2160), &[(1920, 1080), (2560, 1440)]);
    assert!(w >= 2560 && h >= 1440, "{w}x{h}");
    // A taller output than the image: the height binds.
    let (w, h) = cover_request((4000, 1000), &[(1000, 1000)]);
    assert!(w >= 1000 && h >= 1000 && h <= 1000, "{w}x{h}");
    // Never more than the source.
    assert_eq!(cover_request((100, 50), &[(1920, 1080)]), (100, 50));
}

#[test]
fn jpeg_scale_is_the_smallest_covering_one() {
    assert_eq!(jpeg_target((3840, 2160), &[(1920, 1080)]), (1920, 1080));
    assert_eq!(jpeg_target((3840, 2160), &[(2560, 1440)]), (3840, 2160));
    assert_eq!(jpeg_target((3840, 2160), &[(480, 270)]), (480, 270));
    assert_eq!(jpeg_target((3840, 2160), &[(900, 500)]), (960, 540));
    // 800 x 600 needs 1067 x 600 of the source: a quarter (960 x 540) would be upscaled.
    assert_eq!(jpeg_target((3840, 2160), &[(800, 600)]), (1920, 1080));
}

#[test]
fn cover_crops_wide_tall_and_exact() {
    let wide = Image {
        size: (4, 2),
        format: Format::Rgb,
        data: (0..2).flat_map(|_| (0..4).flat_map(|x| if x < 2 { RED } else { BLUE })).collect(),
    };
    let f = cover(&wide, (2, 2), 0);
    assert_eq!((pixel(&f, 2, 0, 0), pixel(&f, 2, 1, 0), pixel(&f, 2, 0, 1), pixel(&f, 2, 1, 1)), (RED, BLUE, RED, BLUE));
    let tall = Image {
        size: (2, 4),
        format: Format::Rgb,
        data: (0..4).flat_map(|y| (0..2).flat_map(move |_| if y < 2 { RED } else { BLUE })).collect(),
    };
    let f = cover(&tall, (2, 2), 0);
    assert_eq!((pixel(&f, 2, 0, 0), pixel(&f, 2, 1, 0), pixel(&f, 2, 0, 1), pixel(&f, 2, 1, 1)), (RED, RED, BLUE, BLUE));
    let exact = Image { size: (2, 2), format: Format::Rgb, data: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] };
    let f = cover(&exact, (2, 2), 0);
    assert_eq!(f, vec![3, 2, 1, 0, 6, 5, 4, 0, 9, 8, 7, 0, 12, 11, 10, 0]);
}

#[test]
fn cover_into_fills_the_given_buffer_in_place() {
    let image = Image { size: (2, 2), format: Format::Rgb, data: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] };
    // A dirty buffer, as a pool's recycled page could be: every byte is written.
    let mut out = vec![0xaa; 16];
    cover_into(&image, (2, 2), 0, &mut out);
    assert_eq!(out, cover(&image, (2, 2), 0));
    let empty = Image { size: (0, 0), format: Format::Rgb, data: vec![] };
    let mut out = vec![0xaa; 8];
    cover_into(&empty, (2, 1), 0x00ff8040, &mut out);
    assert_eq!(out, vec![0x40, 0x80, 0xff, 0, 0x40, 0x80, 0xff, 0]);
    // A short buffer is filled as far as it goes, never past it.
    let mut short = vec![0xaa; 6];
    cover_into(&image, (2, 2), 0, &mut short);
    assert_eq!(&short[..4], &[3, 2, 1, 0]);
}

#[test]
fn cover_handles_degenerate_aspects() {
    for size in [(1, 1), (10_000, 1), (1, 10_000)] {
        let image = Image { size, format: Format::Rgb, data: vec![9; (size.0 * size.1 * 3) as usize] };
        let f = cover(&image, (1920, 1080), 0);
        assert_eq!(f.len(), 1920 * 1080 * 4, "{size:?}");
        assert_eq!(pixel(&f, 1920, 1919, 1079), [9, 9, 9]);
    }
}

#[test]
fn every_png_format_decodes_to_the_same_colour() {
    use png::{BitDepth::*, ColorType::*};
    let dir = TempDir::new("decode-formats");
    let files = [
        png_file(&dir, "gray.png", (1, 1), Grayscale, Eight, &[100], |_| {}),
        png_file(&dir, "gray_alpha.png", (1, 1), GrayscaleAlpha, Eight, &[100, 255], |_| {}),
        png_file(&dir, "palette.png", (1, 1), Indexed, Eight, &[1], |e| e.set_palette(vec![0, 0, 0, 100, 100, 100])),
        // High byte 100, low byte 7: only a decoder that keeps the high byte gives 100.
        png_file(&dir, "rgb16.png", (1, 1), Rgb, Sixteen, &[100, 7, 100, 7, 100, 7], |_| {}),
        png_file(&dir, "rgba.png", (1, 1), Rgba, Eight, &[100, 100, 100, 255], |_| {}),
    ];
    for f in &files {
        let (r, got) = frames(f, &[(1, 1)], 0x00ff00);
        assert_eq!(r, Ok(()), "{f:?}");
        assert_eq!(got.first().map(|g| pixel(&g.1, 1, 0, 0)), Some([100, 100, 100]), "{f:?}");
    }
    let clear = png_file(&dir, "clear.png", (1, 1), Rgba, Eight, &[100, 100, 100, 0], |_| {});
    let (_, got) = frames(&clear, &[(1, 1)], 0x1e2a3b);
    assert_eq!(got.first().map(|g| pixel(&g.1, 1, 0, 0)), Some([0x1e, 0x2a, 0x3b]));
    // Half transparent, in the pixel and through a palette's tRNS: the mix of the two colours.
    let half = png_file(&dir, "half.png", (1, 1), Rgba, Eight, &[100, 100, 100, 128], |_| {});
    let trns = png_file(&dir, "trns.png", (1, 1), Indexed, Eight, &[1], |e| {
        e.set_palette(vec![0, 0, 0, 100, 100, 100]);
        e.set_trns(vec![0, 128]);
    });
    for f in [&half, &trns] {
        let (_, got) = frames(f, &[(1, 1)], 0x1e2a3b);
        let p = got.first().map(|g| pixel(&g.1, 1, 0, 0)).unwrap();
        for (a, u) in p.iter().zip([0x1eu32, 0x2a, 0x3b]) {
            let want = (100 * 128 + u * 127) as f32 / 255.0;
            assert!((f32::from(*a) - want).abs() <= 1.0, "{f:?}: {p:?}");
        }
    }
}

#[test]
fn a_cmyk_jpeg_decodes() {
    let dir = TempDir::new("decode-cmyk");
    // jpeg-decoder hands back plain ink (0 = no ink, 255 = full), whatever Adobe stored: no ink
    // is white, full magenta and yellow is red, half black halves the colour.
    for (ink, want) in [
        ([0u8, 0, 0, 0], [255u8, 255, 255]),
        ([0, 255, 255, 0], [255, 0, 0]),
        ([0, 0, 0, 255], [0, 0, 0]),
        ([0, 0, 0, 128], [127, 127, 127]),
    ] {
        let data: Vec<u8> = (0..64).flat_map(|_| ink).collect();
        let path = jpeg_file(&dir, "cmyk.jpg", (8, 8), jpeg_encoder::ColorType::Cmyk, &data);
        let (r, got) = frames(&path, &[(8, 8)], 0);
        assert_eq!(r, Ok(()));
        let p = got.first().map(|g| pixel(&g.1, 8, 4, 4)).unwrap();
        for (a, b) in p.iter().zip(want) {
            assert!(a.abs_diff(b) <= 8, "ink {ink:?} gave {p:?}, wanted {want:?}");
        }
    }
}

#[test]
fn a_jpeg_decodes_and_is_scaled_down() {
    let dir = TempDir::new("decode-jpeg");
    let data: Vec<u8> = (0..64 * 64).flat_map(|_| [30, 120, 200]).collect();
    let path = jpeg_file(&dir, "a.jpg", (64, 64), jpeg_encoder::ColorType::Rgb, &data);
    let (r, got) = frames(&path, &[(16, 16)], 0);
    assert_eq!(r, Ok(()));
    let g = got.first().unwrap();
    assert_eq!(g.0, (16, 16));
    assert_eq!(g.1.len(), 16 * 16 * 4);
    let p = pixel(&g.1, 16, 8, 8);
    for (a, b) in p.iter().zip([30u8, 120, 200]) {
        assert!(a.abs_diff(b) <= 4, "{p:?}");
    }
}

/// `bytes` of a JPEG with its frame header (SOF0 baseline, SOF2 progressive) claiming `size`.
fn claiming(bytes: &[u8], size: Size) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let at = out.windows(2).position(|w| w == [0xff, 0xc0] || w == [0xff, 0xc2]).unwrap();
    // marker (2), length (2), precision (1), then height and width, big endian.
    out.splice(at + 5..at + 9, (size.1 as u16).to_be_bytes().into_iter().chain((size.0 as u16).to_be_bytes()));
    out
}

fn jpeg_bytes(dir: &Path, name: &str, size: Size, progressive: bool) -> Vec<u8> {
    jpeg_sampled(dir, name, size, progressive, jpeg_encoder::SamplingFactor::F_1_1)
}

fn jpeg_sampled(dir: &Path, name: &str, size: Size, progressive: bool, sampling: jpeg_encoder::SamplingFactor) -> Vec<u8> {
    let data: Vec<u8> = (0..size.0 * size.1).flat_map(|_| [30, 120, 200]).collect();
    let path = dir.join(name);
    let mut e = jpeg_encoder::Encoder::new_file(&path, 90).unwrap();
    e.set_progressive(progressive);
    e.set_sampling_factor(sampling);
    e.encode(&data, size.0 as u16, size.1 as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    std::fs::read(path).unwrap()
}

#[test]
fn a_progressive_jpeg_is_held_to_the_coefficient_budget() {
    let dir = TempDir::new("decode-progressive");
    let small = dir.join("small.jpg");
    std::fs::write(&small, jpeg_bytes(&dir, "src.jpg", (64, 64), true)).unwrap();
    let (r, got) = frames(&small, &[(32, 32)], 0);
    assert_eq!((r, got.len()), (Ok(()), 1), "under the budget it decodes");
    // The header claims 4000 x 4000: 3 components x 16 M coefficients x 2 bytes = 96 MB.
    let big = dir.join("big.jpg");
    std::fs::write(&big, claiming(&jpeg_bytes(&dir, "src2.jpg", (64, 64), true), (4000, 4000))).unwrap();
    let mut called = false;
    let r = decode(&big, &[(32, 32)], 0, &mut |_, _| {
        called = true;
        true
    });
    assert_eq!(r, Err(Refused::TooLarge));
    assert!(!called);
    // A baseline file of that claimed size is not held to it (it has no coefficient planes).
    let base = dir.join("base.jpg");
    std::fs::write(&base, claiming(&jpeg_bytes(&dir, "src3.jpg", (64, 64), false), (4000, 4000))).unwrap();
    assert_ne!(decode(&base, &[(32, 32)], 0, &mut |_, _| true), Err(Refused::TooLarge));
}

#[test]
fn a_4k_progressive_jpeg_passes_when_its_chroma_is_subsampled() {
    use jpeg_encoder::SamplingFactor::{F_1_1, F_2_2};
    let dir = TempDir::new("decode-progressive-4k");
    let refused_for = |sampling, name: &str| {
        let path = dir.join(name);
        std::fs::write(&path, claiming(&jpeg_sampled(&dir, "src.jpg", (64, 64), true, sampling), (3840, 2160))).unwrap();
        decode(&path, &[(32, 32)], 0, &mut |_, _| true)
    };
    // 4:2:0: 24.9 MB of coefficients, under the 32 MiB budget; the file is a stub, so it may
    // fail later, but not on the budget.
    assert_ne!(refused_for(F_2_2, "420.jpg"), Err(Refused::TooLarge));
    // 4:4:4: 49.8 MB.
    assert_eq!(refused_for(F_1_1, "444.jpg"), Err(Refused::TooLarge));
}

fn sampling_of(bytes: &[u8]) -> Option<([(u8, u8); 4], usize)> {
    frame_sampling(&mut std::io::Cursor::new(bytes))
}

/// SOI, an APPn of `app` bytes, then a SOF2 header with these `(id, hv)` components.
fn header(app: usize, comps: &[(u8, u8)]) -> Vec<u8> {
    let mut v = vec![0xff, 0xd8, 0xff, 0xe1];
    v.extend(((app + 2) as u16).to_be_bytes());
    v.extend(std::iter::repeat_n(7, app));
    v.extend([0xff, 0xc2]);
    v.extend(((8 + 3 * comps.len()) as u16).to_be_bytes());
    v.extend([8, 0x08, 0x70, 0x0f, 0x00, comps.len() as u8]);
    for (i, (_, hv)) in comps.iter().enumerate() {
        v.extend([i as u8 + 1, *hv, 0]);
    }
    v
}

#[test]
fn the_frame_header_walk_reads_the_sampling_factors() {
    let (f, n) = sampling_of(&header(40_000, &[(1, 0x22), (2, 0x11), (3, 0x11)])).unwrap();
    assert_eq!((&f[..n], n), (&[(2, 2), (1, 1), (1, 1)][..], 3));
    assert_eq!(sampling_of(&header(0, &[(1, 0x21)])).map(|(f, n)| (f[0], n)), Some(((2, 1), 1)));
}

#[test]
fn the_frame_header_walk_gives_up_on_anything_odd() {
    let good = header(10, &[(1, 0x22), (2, 0x11), (3, 0x11)]);
    for cut in 0..good.len() {
        assert_eq!(sampling_of(&good[..cut]), None, "truncated at {cut}");
    }
    assert_eq!(sampling_of(&[]), None);
    assert_eq!(sampling_of(&[0x89, b'P', b'N', b'G']), None);
    assert_eq!(sampling_of(&header(0, &[(1, 0x52), (2, 0x11), (3, 0x11)])), None, "factor 5");
    assert_eq!(sampling_of(&header(0, &[(1, 0x02), (2, 0x11), (3, 0x11)])), None, "factor 0");
    // A scan before any frame, a length that does not fit the count, a segment length below 2.
    assert_eq!(sampling_of(&[0xff, 0xd8, 0xff, 0xda, 0, 2]), None);
    let mut bad = good.clone();
    let at = bad.windows(2).position(|w| w == [0xff, 0xc2]).unwrap();
    bad[at + 3] += 1;
    assert_eq!(sampling_of(&bad), None);
    assert_eq!(sampling_of(&[0xff, 0xd8, 0xff, 0xe1, 0, 1, 0, 0]), None);
    // Too many segments before the frame.
    let mut many = vec![0xff, 0xd8];
    for _ in 0..=MAX_SEGMENTS {
        many.extend([0xff, 0xe1, 0, 2]);
    }
    many.extend(&good[good.windows(2).position(|w| w == [0xff, 0xc2]).unwrap()..]);
    assert_eq!(sampling_of(&many), None);
}

#[test]
fn the_coefficient_bytes_follow_the_jpeg_decoder_block_sizes() {
    let s420 = [(2, 2), (1, 1), (1, 1)];
    // 4:2:0 4K: (240 * 2) * (135 * 2) + 2 * 240 * 135 = 194_400 blocks of 128 bytes.
    assert_eq!(coefficient_bytes((3840, 2160), Some(&s420), 3), 194_400 * 128);
    // MCU padding: 17 x 17 at 4:2:0 is 2 x 2 MCUs: 16 + 4 + 4 blocks.
    assert_eq!(coefficient_bytes((17, 17), Some(&s420), 3), 24 * 128);
    // No factors, or a count that is not the channels: full size.
    assert_eq!(coefficient_bytes((3840, 2160), None, 3), 388_800 * 128);
    assert_eq!(coefficient_bytes((3840, 2160), Some(&s420[..2]), 3), 388_800 * 128);
    assert_eq!(coefficient_bytes((8, 8), Some(&[(2, 1)]), 1), 2 * 128);
}

#[test]
fn a_jpeg_claiming_a_side_over_the_limit_is_refused() {
    let dir = TempDir::new("decode-jpeg-side");
    let path = dir.join("wide.jpg");
    std::fs::write(&path, claiming(&jpeg_bytes(&dir, "src.jpg", (64, 64), false), (20_000, 8))).unwrap();
    let mut called = false;
    let r = decode(&path, &[(32, 32)], 0, &mut |_, _| {
        called = true;
        true
    });
    assert_eq!(r, Err(Refused::TooLarge));
    assert!(!called);
}

/// A PNG that is only a signature and a header claiming `size`.
fn header_only_png(dir: &Path, name: &str, size: Size, color_type: u8) -> PathBuf {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = !0u32;
        for b in bytes {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
            }
        }
        !c
    }
    let mut body = b"IHDR".to_vec();
    body.extend(size.0.to_be_bytes());
    body.extend(size.1.to_be_bytes());
    body.extend([8, color_type, 0, 0, 0]);
    let mut file = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    file.extend(&body);
    file.extend(crc(&body).to_be_bytes());
    let path = dir.join(name);
    std::fs::write(&path, file).unwrap();
    path
}

#[test]
fn refusals_without_the_image() {
    let dir = TempDir::new("decode-refused");
    let huge = header_only_png(&dir, "huge.png", (20_000, 20_000), 6);
    let heavy = header_only_png(&dir, "heavy.png", (16_384, 1_100), 6);
    let full = rgb_png(&dir, "full.png", (64, 64), |x, y| [x as u8, y as u8, 0]);
    let bytes = std::fs::read(&full).unwrap();
    let cut = dir.join("cut.png");
    std::fs::write(&cut, bytes.get(..bytes.len() * 6 / 10).unwrap()).unwrap();
    let text = dir.join("x.png");
    std::fs::write(&text, "not an image at all").unwrap();
    let jtext = dir.join("x.jpg");
    std::fs::write(&jtext, "not an image at all").unwrap();
    let missing = dir.join("nothing.png");
    for (path, want) in [
        (&huge, Refused::TooLarge),
        (&heavy, Refused::TooLarge),
        (&cut, Refused::NotAnImage),
        (&text, Refused::NotAnImage),
        (&jtext, Refused::NotAnImage),
        (&missing, Refused::Unreadable),
    ] {
        let mut called = false;
        let r = decode(path, &[(64, 64)], 0, &mut |_, _| {
            called = true;
            true
        });
        assert_eq!(r, Err(want), "{path:?}");
        assert!(!called, "no frame for {path:?}");
    }
}

#[test]
fn a_fifo_is_refused_without_blocking() {
    let dir = TempDir::new("decode-fifo");
    let fifo = dir.join("pipe.png");
    let c_path = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    // SAFETY: `c_path` is a valid NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
    // On a thread: a regression blocks that thread (the test fails on the timeout), not the suite.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(decode(&fifo, &[(8, 8)], 0, &mut |_, _| true));
    });
    assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(1)), Ok(Err(Refused::NotAFile)));
}

#[test]
fn deliver_false_stops_after_one_frame() {
    let dir = TempDir::new("decode-stale");
    let path = rgb_png(&dir, "a.png", (32, 32), |_, _| RED);
    let mut calls = Vec::new();
    let r = decode(&path, &[(8, 8), (16, 16), (24, 24)], 0, &mut |s, _| {
        calls.push(s);
        false
    });
    assert_eq!(r, Ok(()));
    assert_eq!(calls, vec![(8, 8)]);
}

#[test]
fn one_frame_per_size_in_order() {
    let dir = TempDir::new("decode-order");
    let path = rgb_png(&dir, "a.png", (32, 32), |_, _| BLUE);
    let (r, got) = frames(&path, &[(8, 8), (16, 12)], 0);
    assert_eq!(r, Ok(()));
    assert_eq!(got.iter().map(|g| (g.0, g.1.len())).collect::<Vec<_>>(), vec![((8, 8), 256), ((16, 12), 768)]);
}
