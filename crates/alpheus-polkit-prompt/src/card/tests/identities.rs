//! Tests of the identity resolution, on a fake account database.

use std::collections::HashMap;

use alpheus_common::polkit_request::identity::Identity;

use crate::card::accounts::Accounts;
use crate::card::identities::users;
use crate::card::system::System;

#[derive(Default)]
struct FakeAccounts {
    users: HashMap<u32, String>,
    groups: HashMap<u32, Vec<String>>,
}

impl FakeAccounts {
    fn new() -> Self {
        let mut a = FakeAccounts::default();
        for (uid, name) in [(0, "root"), (1000, "ann"), (1001, "bob")] {
            a.users.insert(uid, name.to_owned());
        }
        a.groups.insert(10, vec!["bob".into(), "ghost".into(), "ann".into()]);
        a
    }
}

impl Accounts for FakeAccounts {
    fn user_name(&self, uid: u32) -> Option<String> {
        self.users.get(&uid).cloned()
    }
    fn group_members(&self, gid: u32) -> Option<Vec<String>> {
        self.groups.get(&gid).cloned()
    }
    fn user_exists(&self, name: &str) -> bool {
        self.users.values().any(|n| n == name)
    }
}

fn names(ids: &[Identity], me: u32) -> Option<Vec<String>> {
    users(ids, &FakeAccounts::new(), me)
}

#[test]
fn current_user_listed_comes_first() {
    let got = names(&[Identity::User(0), Identity::User(1001), Identity::User(1000)], 1000);
    assert_eq!(got, Some(vec!["ann".into(), "root".into(), "bob".into()]));
}

#[test]
fn without_the_current_user_the_first_listed_leads() {
    let got = names(&[Identity::User(0), Identity::User(1001)], 1000);
    assert_eq!(got, Some(vec!["root".into(), "bob".into()]));
}

#[test]
fn a_group_expands_in_member_order() {
    let got = names(&[Identity::Group(10)], 5000);
    assert_eq!(got, Some(vec!["bob".into(), "ann".into()]));
}

#[test]
fn a_member_that_is_no_user_is_dropped() {
    let got = names(&[Identity::Group(10)], 5000).unwrap();
    assert!(!got.iter().any(|n| n == "ghost"));
}

#[test]
fn a_name_appears_once() {
    let got = names(&[Identity::User(1000), Identity::Group(10)], 5000);
    assert_eq!(got, Some(vec!["ann".into(), "bob".into()]));
}

#[test]
fn an_unknown_uid_is_dropped() {
    let got = names(&[Identity::User(4242), Identity::User(0)], 5000);
    assert_eq!(got, Some(vec!["root".into()]));
}

#[test]
fn nothing_left_is_none() {
    assert_eq!(names(&[Identity::User(4242), Identity::Group(99)], 0), None);
    assert_eq!(names(&[], 0), None);
}

#[test]
fn system_resolves_root() {
    assert_eq!(System.user_name(0).as_deref(), Some("root"));
    assert!(System.user_exists("root"));
}
