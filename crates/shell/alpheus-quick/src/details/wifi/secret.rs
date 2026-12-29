//! `Secret`, the Wi-Fi password's buffer, and the bytes it may take.
//!
//! Never: format the password or the field with `Debug`, run a command, read a clock, or panic.
//! See: docs/features/quick-settings.md

/// Bytes a Wi-Fi password may take.
pub const CAPACITY: usize = 256;

/// The password's buffer: the common one, on a page of its own.
pub type Secret = alpheus_common::secret::buffer::Secret<CAPACITY>;
