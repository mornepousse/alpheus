//! The shapes of Mango's snapshot lines, as serde reads them.

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Tag {
    #[serde(default)]
    pub(super) index: u32,
    #[serde(default)]
    pub(super) is_active: bool,
    #[serde(default)]
    pub(super) is_urgent: bool,
    #[serde(default)]
    pub(super) client_count: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct ActiveClient {
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(default)]
    pub(super) appid: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Monitor {
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) active: bool,
    #[serde(default)]
    pub(super) tag_num: Option<u32>,
    #[serde(default)]
    pub(super) tags: Vec<Tag>,
    #[serde(default)]
    pub(super) active_tags: Vec<i64>,
    #[serde(default)]
    pub(super) active_client: Option<ActiveClient>,
    /// The bind mode ("default"); published only with `Model::keyboard`.
    #[serde(default)]
    pub(super) keymode: Option<String>,
    /// The layout's name ("English (US)"); published only with `Model::keyboard`.
    #[serde(default)]
    pub(super) keyboardlayout: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Client {
    #[serde(default)]
    pub(super) id: Option<u64>,
    #[serde(default)]
    pub(super) title: Option<String>,
    #[serde(default)]
    pub(super) appid: Option<String>,
    #[serde(default)]
    pub(super) pid: Option<u32>,
    #[serde(default)]
    pub(super) tags: Vec<u32>,
    #[serde(default)]
    pub(super) is_focused: bool,
}

/// One line of either watch: its list, or Mango's refusal.
#[derive(Deserialize)]
pub(super) struct Line {
    #[serde(default)]
    pub(super) error: Option<Value>,
    #[serde(default)]
    pub(super) monitors: Option<Vec<Monitor>>,
    #[serde(default)]
    pub(super) clients: Option<Vec<Client>>,
}
