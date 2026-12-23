//! `Field`, the password field under its network: no byte of it shown, compared or derived.
//!
//! Never: format the password or the field with `Debug`, run a command, read a clock, or panic.
//! See: docs/features/quick-settings.md

use super::secret::Secret;
use alpheus_sources::network::wifi::access_point::AccessPoint;
use std::time::Instant;

/// The password field, under the network `ap`.
///
/// `Secret` shows no byte and cannot be copied, so `Debug` is written by hand (a fixed word for
/// the password) and the field is not `Clone`.
pub struct Field {
    /// Its network as listed when the field opened: listed still while the field waits for it.
    pub ap: AccessPoint,
    pub secret: Secret,
    /// A character did not fit: Enter is refused until Ctrl+U.
    pub overflow: bool,
    /// Since when its network is missing from the access points read: FIELD_KEPT later, the field
    /// goes.
    pub missing: Option<Instant>,
}

impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Field").field("ap", &self.ap).field("secret", &"…").field("overflow", &self.overflow).finish()
    }
}

/// Two fields are equal when their network and flags are; the password is never compared.
impl PartialEq for Field {
    fn eq(&self, other: &Self) -> bool {
        (&self.ap, self.overflow, self.missing) == (&other.ap, other.overflow, other.missing)
    }
}

impl Eq for Field {}

/// The panel is cloned by the tests (and by nothing else); the copy's password is typed again,
/// character by character, into a buffer and a page of its own, wiped on its own drop.
impl Clone for Field {
    fn clone(&self) -> Self {
        let mut secret = Secret::new();
        for c in std::str::from_utf8(self.secret.bytes()).unwrap_or_default().chars() {
            secret.push(c);
        }
        Field { ap: self.ap.clone(), secret, overflow: self.overflow, missing: self.missing }
    }
}
