//! The card's password buffer: the common one, at the size polkit's helper reads.
//!
//! Never: keep a password in a growable type; the buffer is `alpheus_common::secret`.
//! See: docs/features/polkit.md

pub use alpheus_common::secret::buffer::wipe_bytes;

/// What polkit's helper `fgets` reads: 510 bytes. The polkit prompt's `helper_protocol::MAX_RESPONSE`
/// is the same figure, and a test there asserts they agree.
pub const CAPACITY: usize = 510;

/// The password's buffer, on a page of its own: the field holds two (the first entry and its
/// confirmation), and one's drop never unlocks the other.
pub type Secret = alpheus_common::secret::buffer::Secret<CAPACITY>;
