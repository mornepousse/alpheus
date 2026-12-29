//! `Responses`, the raw answers to the four read requests.

/// Raw responses to the four read requests.
pub struct Responses<'a> {
    pub monitors: &'a str,
    pub workspaces: &'a str,
    pub clients: &'a str,
    pub active: &'a str,
}
