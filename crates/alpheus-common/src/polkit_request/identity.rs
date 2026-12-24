//! `Identity`, a user or a group polkit lets authenticate.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    User(u32),
    Group(u32),
}
