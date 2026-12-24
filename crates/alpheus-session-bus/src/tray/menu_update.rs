//! `MenuUpdate`, what an open menu became when an answer or a signal reached it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuUpdate {
    Nothing,
    Changed,
    Close,
}
