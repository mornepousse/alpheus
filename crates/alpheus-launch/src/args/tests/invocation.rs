//! An invocation into its request.

use crate::args::end_arg::EndArg;
use crate::args::invocation::{Invocation, request_of};
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;

#[test]
fn request_of_converts_the_end() {
    assert_eq!(request_of(Invocation::Dnd(DndVerb::On, Some(EndArg::For(60))), 0), Ok(Request::DndOn(DndEnd::For(60))));
    assert_eq!(request_of(Invocation::Dnd(DndVerb::Off, None), 0), Ok(Request::Dnd(DndVerb::Off)));
    assert_eq!(request_of(Invocation::Dnd(DndVerb::On, None), 0), Ok(Request::Dnd(DndVerb::On)));
    let now = 1_763_000_000;
    match request_of(Invocation::Dnd(DndVerb::On, Some(EndArg::Until(7, 30))), now) {
        Ok(Request::DndOn(DndEnd::Until(t))) => assert!(t as i64 > now && t as i64 <= now + 90_000, "{t}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(request_of(Invocation::Toggle, 0), Ok(Request::Toggle));
}
