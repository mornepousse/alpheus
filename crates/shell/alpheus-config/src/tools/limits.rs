//! The bounds and the fixed words of `[tools]`.

/// At most this many `[[tools.category]]`; the first ones are kept.
pub const MAX_CATEGORIES: usize = 16;
/// At most this many `[[tools.entry]]`; the first ones are kept.
pub const MAX_ENTRIES: usize = 128;
/// Fixed `choices` per entry; the first ones are kept.
pub const MAX_CHOICES: usize = 32;
/// Entries whose `state` is read; past it an entry shows with no state.
pub const MAX_STATES: usize = 16;
/// A category's or an entry's name: 1 to TOOL_NAME_MAX characters (not bytes).
pub const TOOL_NAME_MAX: usize = 48;
/// An entry's `description`: 1 to DESCRIPTION_MAX characters.
pub const DESCRIPTION_MAX: usize = 80;
/// A fixed choice: 1 to CHOICE_MAX characters.
pub const CHOICE_MAX: usize = 64;
/// `order` is 0 to ORDER_MAX.
pub const ORDER_MAX: u16 = 1000;
/// The `order` of a category or an entry that sets none.
pub const DEFAULT_ORDER: u16 = 50;
/// The one element of `run` replaced by the chosen line, whole: never part of an argument.
pub const CHOICE_PLACEHOLDER: &str = "{choice}";
/// The one element of `run` replaced by the typed text (`ask`), whole: never part of an argument.
pub const TEXT_PLACEHOLDER: &str = "{text}";
/// At most this many `binds_files`.
pub const MAX_BINDS_FILES: usize = 8;
/// The built-in categories; an entry may name one, a `[[tools.category]]` may restyle one.
pub const BUILTIN_CATEGORIES: [&str; 7] = ["Quick settings", "Control center", "Utilities", "Captures", "System", "Session", "Diagnostics"];
