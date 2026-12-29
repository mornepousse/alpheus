//! The lens of the colour picker: its size, its zoom and where it goes.
//!
//! Never: put it off the output as far as its size allows; log, or panic.
//! See: docs/features/captures.md

/// The lens's side, in source pixels: the pointer's and four on each side.
pub const LENS: usize = 9;
/// Logical px per source pixel in the lens: 9 pixels make a 90 px lens.
pub const ZOOM: u32 = 10;
/// Logical px between the pointer and the lens, so the pixel being picked stays in view.
pub const LENS_GAP: i32 = 24;

/// Where the lens block (`block`: width, height, logical px) goes for a pointer at `pointer` on an
/// output of `bounds`: right of and below the pointer, past `LENS_GAP`; left of it or above it when
/// it would leave the output; kept on the output as far as its size allows.
pub fn lens_origin(pointer: (i32, i32), block: (u32, u32), bounds: (u32, u32)) -> (i32, i32) {
    let (bw, bh) = (block.0 as i32, block.1 as i32);
    let (ow, oh) = (bounds.0 as i32, bounds.1 as i32);
    let place = |at: i32, size: i32, room: i32| {
        let after = at + LENS_GAP;
        let spot = if after + size <= room { after } else { at - LENS_GAP - size };
        spot.min(room - size).max(0)
    };
    (place(pointer.0, bw, ow), place(pointer.1, bh, oh))
}
