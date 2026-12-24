//! The user names a request may authenticate as, from polkit's identities.
//!
//! Polkit lists users by uid and groups by gid. `users` turns that list into names in polkit's
//! order, a group becoming its members, and puts the current user first when listed, so the
//! card's first choice is the likeliest. The account database is behind `Accounts`: `System`
//! asks libc (NSS loads its modules into the process, which is why this lives in the prompt and
//! never in the resident), tests use a fake.
//!
//! Never:
//! - run in the resident agent: NSS would grow it for good (docs/features/polkit.md);
//! - derive `Debug` on anything holding names: they stay out of logs.
//!
//! See: docs/features/polkit.md.

use alpheus_common::polkit_request::identity::Identity;

use crate::card::accounts::Accounts;

/// The names to choose from, in polkit's order, each once, the current user (`me`) first when
/// listed. `None` when nothing is left. The chosen user is index 0.
pub fn users(ids: &[Identity], accounts: &impl Accounts, me: u32) -> Option<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if !names.contains(&name) {
            names.push(name);
        }
    };
    for id in ids {
        match *id {
            Identity::User(uid) => {
                if let Some(name) = accounts.user_name(uid) {
                    add(name);
                }
            }
            Identity::Group(gid) => {
                for member in accounts.group_members(gid).unwrap_or_default() {
                    if accounts.user_exists(&member) {
                        add(member);
                    }
                }
            }
        }
    }
    if let Some(mine) = accounts.user_name(me)
        && let Some(at) = names.iter().position(|n| *n == mine)
    {
        names[..=at].rotate_right(1);
    }
    (!names.is_empty()).then_some(names)
}
