//! A text cut to a number of cells, at its end or in its middle.

use alpheus_base::width::{char_width, nfc_chars, text_width};

/// `s` cut to `max` cells, ending with "…" if it was cut.
pub fn truncate(s: &str, max: u16) -> String {
    if text_width(s) <= max {
        // Already an allocation anyway (we return a `String`): we recompose
        // here too, to stay consistent with `write`.
        return nfc_chars(s).collect();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut l = 0u16;
    for c in nfc_chars(s) {
        let w = char_width(c);
        if l.saturating_add(w) > max - 1 {
            break;
        }
        out.push(c);
        l += w;
    }
    out.push('…');
    out
}

/// `s` cut to `max` cells in the middle, "…" in its place: both ends stay (a path's root and its
/// last folder). Whole characters only, so a wide one that straddles the cut is left out.
pub fn truncate_middle(s: &str, max: u16) -> String {
    if text_width(s) <= max {
        return nfc_chars(s).collect();
    }
    if max == 0 {
        return String::new();
    }
    let room = max - 1;
    let (head, tail) = (room.div_ceil(2), room / 2);
    let mut out = String::new();
    let mut l = 0u16;
    for c in nfc_chars(s) {
        let w = char_width(c);
        if l.saturating_add(w) > head {
            break;
        }
        out.push(c);
        l += w;
    }
    out.push('…');
    let chars: Vec<char> = nfc_chars(s).collect();
    let mut at = chars.len();
    let mut l = 0u16;
    while let Some(c) = at.checked_sub(1).and_then(|i| chars.get(i)) {
        let w = char_width(*c);
        if l.saturating_add(w) > tail {
            break;
        }
        l += w;
        at -= 1;
    }
    out.extend(chars.iter().skip(at));
    out
}
