//! The login page's address and the bubble that offers it.

use alpheus_sources::session::clamp::action;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;

/// The address opened when NetworkManager reported no usable check URI.
pub const FALLBACK_URL: &str = "http://nmcheck.gnome.org/check_network_status.txt";

/// The page to open: the check URI, else `FALLBACK_URL`.
pub fn login_url(uri: Option<&str>) -> &str {
    uri.unwrap_or(FALLBACK_URL)
}

/// The notice of an episode: normal, until it is answered (`expire_ms: 0`), with one action, the
/// `default` one (a click on the bubble).
pub fn bubble(wifi: bool) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary: if wifi { "Wi-Fi login needed" } else { "Network login needed" }.into(),
        body: "Click to open the login page".into(),
        actions: action("default", "Open").into_iter().collect(),
        urgency: Urgency::Normal,
        expire_ms: 0,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: Some("portal".into()),
        value: None,
    }
}
