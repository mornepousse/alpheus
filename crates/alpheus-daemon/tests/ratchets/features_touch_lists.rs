//! The listed features of `features_touch.rs`. Data only; the counting is in the sibling file.

/// Per feature: accesses to another feature's object through `App`, and deep paths into another
/// feature. Sorted by feature. A figure only goes down, target 0. A call to another feature's
/// `with_<feature>` lender counts as an access (L1e): the lenders only moved the touch.
pub const TOUCHES_BY_FEATURE: &[(&str, usize, usize)] = &[
    ("auto", 0, 0),
    ("captures", 1, 0),
    ("center", 1, 0),
    ("clipboard", 0, 1),
    ("dnd", 0, 0),
    ("failed", 0, 0),
    ("hooks", 1, 0),
    ("launcher", 17, 4),
    ("media", 0, 0),
    ("notes", 2, 0),
    // 2026-12-23: the six paths into `media::popup`, unseen since wave C re-exported it (7 before).
    ("notify", 6, 6),
    ("osd", 0, 0),
    ("power", 0, 0),
    ("privacy", 0, 0),
    ("processes", 1, 0),
    ("quick", 14, 0),
    ("settings", 2, 1),
    ("shield", 0, 0),
    ("timer", 1, 0),
    // 2026-12-23: the three paths into `timer::shutdown`, unseen since wave D re-exported it (5 before).
    ("tools", 13, 4),
    ("wallpaper", 2, 0),
];

/// Per file, the methods of `App` that return a `&` or `&mut` of a feature's object (daemon-relative
/// path, count), sorted by path. A row only goes down, target none.
pub const ACCESSORS_BY_FILE: &[(&str, usize)] = &[];
