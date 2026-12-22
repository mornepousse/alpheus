//! `[network]`: the program that opens a captive portal's login page.

use serde::Deserialize;

/// `[network]`, as the bar keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkConfig {
    /// The opener's argv; the login URL is appended as the last argument. `[]`: no bubble and no
    /// `Log in…` row.
    pub portal: Vec<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig { portal: vec!["xdg-open".to_string()] }
    }
}

/// The table after the refusals of `[network]`: a blank program, a NUL in an argument.
pub(crate) fn check_network(n: NetworkConfig) -> Result<NetworkConfig, String> {
    if n.portal.first().is_some_and(|p| p.trim().is_empty()) {
        return Err("network.portal: the program is blank".into());
    }
    if n.portal.iter().any(|a| a.contains('\0')) {
        return Err("network.portal: an argument holds a NUL".into());
    }
    Ok(n)
}
