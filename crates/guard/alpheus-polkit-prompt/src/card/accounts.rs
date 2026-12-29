//! `Accounts`, the account database the identities are resolved against.

pub trait Accounts {
    fn user_name(&self, uid: u32) -> Option<String>;
    /// `gr_mem`, in order.
    fn group_members(&self, gid: u32) -> Option<Vec<String>>;
    fn user_exists(&self, name: &str) -> bool;
}
