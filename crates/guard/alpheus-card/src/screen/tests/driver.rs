//! Tests of what a driver lends and answers: its view's kind, its clicks.

use super::super::body_kind::{BodyKind, kind_of};
use super::super::driver::Driver;
use super::super::next::Next;
use crate::card::body::Body;
use crate::card::view::View;
use crate::input::action::Action;
use crate::input::field::Field;

/// A driver whose view lends its own text: nothing is copied to draw a card.
struct Lender {
    message: String,
    users: Vec<String>,
    confirm: bool,
}

impl Driver for Lender {
    fn view<'a>(&'a self, field: &'a Field) -> View<'a> {
        View {
            title: "Title",
            message: &self.message,
            users: &self.users,
            chosen: 1,
            notice: field.notice_ref(),
            body: if self.confirm { Body::Confirm } else { Body::Field(field.view()) },
            keys: "Keys",
        }
    }
    fn action(&mut self, _: Action, _: &mut Field) -> Next {
        Next::Stay
    }
}

#[test]
fn kind_of_reads_the_body_a_driver_lends() {
    let f = Field::new();
    let mut d = Lender { message: "Message".into(), users: vec!["one".into(), "two".into()], confirm: false };
    let v = d.view(&f);
    assert_eq!((v.message, v.users.len()), ("Message", 2));
    assert_eq!(kind_of(&v.body), BodyKind::Field);
    d.confirm = true;
    assert_eq!(kind_of(&d.view(&f).body), BodyKind::Confirm);
}

#[test]
fn a_driver_without_clicks_binds_no_pointer() {
    let mut d = Lender { message: String::new(), users: Vec::new(), confirm: true };
    assert!(!d.clicks(), "the polkit card's driver does not override it");
    assert_eq!(d.click(), Next::Stay);
}
