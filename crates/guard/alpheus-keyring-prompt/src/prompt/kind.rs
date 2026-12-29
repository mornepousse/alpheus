//! `Kind`, what a prompt asks for: a password or a confirmation.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Password,
    Confirm,
}
