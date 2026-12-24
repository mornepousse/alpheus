//! The tab row's tests.

use super::support::{L12, named, span, spans};
use crate::draw::look::Look;
use crate::draw::row::{Row, fit};
use crate::tabs::list::Tabs;
use crate::tabs::name::READ_ONLY_NAME;

#[test]
fn fit_step_one_at_46() {
    let t = named(&["courses", "todo", "new"], 0);
    assert_eq!(
        spans(fit(&t, "courses", 46)),
        [
            span(0, 0, "1 ", Look::Current),
            span(0, 2, "courses", Look::Current),
            span(1, 11, "2 ", Look::Other),
            span(1, 13, "todo", Look::Other),
            span(2, 19, "3 ", Look::Other),
            span(2, 21, "new", Look::Other),
        ]
    );
}

#[test]
fn fit_step_three_at_38() {
    let t = named(&[L12; 9], 0);
    let s = spans(fit(&t, L12, 38));
    assert_eq!(s[0], span(0, 0, "1 ", Look::Current));
    assert_eq!(s[1], span(0, 2, L12, Look::Current));
    assert_eq!(s[2], span(1, 16, "2", Look::Other));
    assert_eq!(s[3], span(2, 19, "3", Look::Other));
    assert_eq!(s[9], span(8, 37, "9", Look::Other));
    assert_eq!(s.len(), 10);
}

#[test]
fn fit_step_two_at_30() {
    let t = named(&[L12; 3], 1);
    let s = spans(fit(&t, L12, 30));
    let at = |i: usize| (s[i].column, s[i].text.as_str());
    assert_eq!([at(0), at(1)], [(0, "1 "), (2, "abc…")]);
    assert_eq!([at(2), at(3)], [(8, "2 "), (10, L12)]);
    assert_eq!([at(4), at(5)], [(24, "3 "), (26, "abc…")]);
}

#[test]
fn fit_step_four_at_20() {
    let t = named(&[L12; 9], 2);
    assert_eq!(fit(&t, L12, 20), Row::Narrow("3/9 abcdefghijkl".to_string()));
    assert_eq!(fit(&t, L12, 10), Row::Narrow("3/9 abcde…".to_string()));
}

#[test]
fn the_current_tab_is_always_named() {
    let t = named(&[L12; 9], 4);
    for room in [46, 38, 30, 20] {
        let shown = match fit(&t, L12, room) {
            Row::Tabs(s) => s.iter().any(|x| x.tab == 4 && x.text == L12),
            Row::Narrow(s) => s.contains(L12),
            Row::Title => false,
        };
        assert!(shown, "room {room}");
    }
}

#[test]
fn one_tab_is_the_title() {
    assert_eq!(fit(&Tabs::single(), "courses", 46), Row::Title);
}

#[test]
fn a_read_only_name_is_warn() {
    let mut t = named(&["courses", "x", "todo"], 0);
    t.refresh(1, READ_ONLY_NAME.to_string(), true);
    let s = spans(fit(&t, "courses", 46));
    assert_eq!(s[2], span(1, 11, "2 ", Look::Other));
    assert_eq!(s[3].look, Look::Warn);
    assert_eq!(s[3].text, READ_ONLY_NAME);
}

#[test]
fn the_others_names_never_go_below_three_cells() {
    // Cut to 3 the row is 35 wide: too wide for 34, so the others fall back to their digits.
    let t = named(&[L12; 4], 0);
    let s = spans(fit(&t, L12, 34));
    assert!(s.iter().filter(|x| x.tab != 0).all(|x| x.text.len() == 1), "{s:?}");
}
