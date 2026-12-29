//! `[network]`: the program that opens a captive portal's login page.

use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

/// `[network]`, as the bar keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkConfig {
    /// The opener's argv; the login URL is appended as the last argument. `[]`: no bubble and no
    /// `Log in…` row.
    #[serde(deserialize_with = "optional")]
    pub portal: Option<Argv>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig { portal: Some(Argv::fixed(&["xdg-open"])) }
    }
}
