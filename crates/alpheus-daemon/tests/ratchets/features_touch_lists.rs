//! The listed features of `features_touch.rs`. Data only; the counting is in the sibling file.

/// Per feature: accesses to another feature's object through `App`, and deep paths into another
/// feature. Sorted by feature. A figure only goes down, target 0.
pub const TOUCHES_BY_FEATURE: &[(&str, usize, usize)] = &[
    ("auto", 13, 0),
    ("captures", 2, 0),
    ("center", 1, 2),
    ("clipboard", 6, 1),
    ("dnd", 3, 0),
    ("failed", 2, 0),
    ("hooks", 1, 0),
    ("launcher", 25, 5),
    ("media", 4, 0),
    ("notes", 3, 2),
    ("notify", 18, 7),
    ("osd", 1, 0),
    ("power", 0, 1),
    ("privacy", 1, 0),
    ("processes", 1, 0),
    ("quick", 17, 2),
    ("settings", 3, 4),
    ("shield", 2, 1),
    ("timer", 1, 1),
    ("tools", 13, 5),
    ("voice", 3, 3),
    ("wallpaper", 2, 2),
    ("wifi", 0, 4),
];

/// Per file, the methods of `App` that return a `&` or `&mut` of a feature's object (daemon-relative
/// path, count), sorted by path. A row only goes down, target none.
pub const ACCESSORS_BY_FILE: &[(&str, usize)] = &[];
