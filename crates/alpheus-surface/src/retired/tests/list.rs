//! Tests of the retired list, on a real loop: the hazard and the drain.

use crate::retired::list::Retired;
use crate::retired::shared::Shared;
use smithay_client_toolkit::reexports::calloop::ping::{PingSource, make_ping};
use smithay_client_toolkit::reexports::calloop::{
    EventLoop, EventSource, LoopHandle, Poll, PostAction, Readiness, RegistrationToken, Token, TokenFactory,
};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

/// SCTK's `RepeatData`: its Drop removes its timer's token from the loop.
struct Repeat {
    handle: LoopHandle<'static, ()>,
    token: Option<RegistrationToken>,
    dropped: Rc<Cell<bool>>,
}

impl Drop for Repeat {
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            self.handle.remove(token);
        }
        self.dropped.set(true);
    }
}

impl Shared for Rc<Repeat> {
    fn shared(&self) -> bool {
        Rc::strong_count(self) > 1
    }
}

/// The Wayland source: in `before_handle_events` (where it reads `delete_id`), it drops its
/// reference, as wayland-backend's object map does.
struct Reader {
    ping: PingSource,
    map: Option<Rc<Repeat>>,
}

impl EventSource for Reader {
    type Event = ();
    type Metadata = ();
    type Ret = ();
    type Error = std::io::Error;
    const NEEDS_EXTRA_LIFECYCLE_EVENTS: bool = true;

    fn process_events<F>(&mut self, readiness: Readiness, token: Token, _: F) -> Result<PostAction, Self::Error>
    where
        F: FnMut((), &mut ()),
    {
        self.ping.process_events(readiness, token, |(), ()| {}).map_err(std::io::Error::other)
    }

    fn register(&mut self, poll: &mut Poll, f: &mut TokenFactory) -> smithay_client_toolkit::reexports::calloop::Result<()> {
        self.ping.register(poll, f)
    }

    fn reregister(&mut self, poll: &mut Poll, f: &mut TokenFactory) -> smithay_client_toolkit::reexports::calloop::Result<()> {
        self.ping.reregister(poll, f)
    }

    fn unregister(&mut self, poll: &mut Poll) -> smithay_client_toolkit::reexports::calloop::Result<()> {
        self.ping.unregister(poll)
    }

    fn before_handle_events(&mut self, _: smithay_client_toolkit::reexports::calloop::EventIterator<'_>) {
        self.map = None;
    }
}

/// A loop with a Reader holding `repeat`'s other reference, and that repeat, whose token names a
/// timer source that already ran out (as SCTK's does once a key's repeat delay has passed).
fn setup() -> (EventLoop<'static, ()>, Rc<Repeat>, Rc<Cell<bool>>) {
    let event_loop: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
    let handle = event_loop.handle();
    let (_ping, ping_source) = make_ping().unwrap();
    let token = handle.insert_source(make_ping().unwrap().1, |(), (), ()| {}).unwrap();
    handle.remove(token);
    let dropped = Rc::new(Cell::new(false));
    let repeat = Rc::new(Repeat { handle: handle.clone(), token: Some(token), dropped: dropped.clone() });
    handle.insert_source(Reader { ping: ping_source, map: Some(repeat.clone()) }, |(), (), ()| {}).unwrap();
    (event_loop, repeat, dropped)
}

/// The hazard itself, as calloop 0.14 has it: the last reference dropped inside
/// `before_handle_events` makes the Drop re-borrow the loop's sources and panic.
#[test]
fn a_last_reference_dropped_inside_before_handle_events_panics() {
    let (mut event_loop, repeat, dropped) = setup();
    drop(repeat); // the map's is now the last one
    let r = catch_unwind(AssertUnwindSafe(|| event_loop.dispatch(Some(Duration::ZERO), &mut ())));
    assert!(r.is_err(), "calloop no longer panics there: this module may no longer be needed");
    assert!(!dropped.get(), "the Drop panicked before its end");
}

/// The fix: retired, the object outlives the map's reference, then goes after the dispatch.
#[test]
fn a_retired_object_goes_after_the_dispatch_once_no_one_else_holds_it() {
    let (mut event_loop, repeat, dropped) = setup();
    let mut retired = Retired::default();
    retired.hold(repeat);
    retired.drain();
    assert_eq!(retired.len(), 1, "still in the map: kept");
    assert!(!dropped.get());
    event_loop.dispatch(Some(Duration::ZERO), &mut ()).unwrap();
    assert!(!dropped.get(), "the map's reference went inside the dispatch, not the last one");
    retired.drain();
    assert!(retired.is_empty(), "no one else holds it: dropped");
    assert!(dropped.get(), "the last reference went after the dispatch");
    // And the loop still runs.
    event_loop.dispatch(Some(Duration::ZERO), &mut ()).unwrap();
}
