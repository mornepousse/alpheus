//! The listed offenders of `file_order.rs`: workspace path (or `path::name`) and the figure it only lowers
//! from. Data only; the counting is in the sibling file.

/// Production files whose items are out of order (workspace path, breaks).
pub const OUT_OF_ORDER: &[(&str, usize)] = &[
    ("crates/alpheus-keyring-prompt/src/exchange/mod.rs", 1),
    ("crates/alpheus-launch/src/lib.rs", 4),
    ("crates/alpheus-lock/src/layout.rs", 1),
    ("crates/alpheus-lock/src/pam.rs", 8),
];
