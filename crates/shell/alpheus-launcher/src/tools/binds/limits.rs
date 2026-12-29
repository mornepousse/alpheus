//! The bounds of a walk through the compositor's config.

pub const MAX_FILES: usize = 8;
pub const MAX_BYTES: usize = 512 * 1024;
pub const MAX_BINDS: usize = 1000;
pub const MAX_GROUPS: usize = 32;
pub const MAX_LINE: usize = 1024;
/// Variables a load keeps (`env=`), and the bytes of a variable's name or value: `expand` scans
/// them for every `$`, so a config of thousands of definitions must not make it quadratic.
pub const MAX_VARS: usize = 64;
pub const MAX_VAR: usize = 128;
