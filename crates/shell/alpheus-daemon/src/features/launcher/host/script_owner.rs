//! Who a script session answers.

/// Who a script menu's answer belongs to: a client's `--dmenu` (the chosen line goes back to it), or the
/// daemon's own Shield picker (the chosen position runs `allow` for that device's id, announced by its
/// name; nothing else ever does: the ids never reach the box).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ScriptOwner {
    #[default]
    Client,
    Shield(Vec<(u32, String)>),
}
