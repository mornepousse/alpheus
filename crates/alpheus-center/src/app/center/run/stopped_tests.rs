//! A worker that stopped ends the control center, whichever way the loop learns it.

use crate::app::center::App;
use crate::app::center::run::flow::turn;
use crate::app::center::run::front::Front;
use crate::app::center::testing::{FakeDisplays, ready_app};
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::tab::Tab;
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::time::Instant;

struct Still;

impl Front for Still {
    fn draw(&mut self, _: &App) -> io::Result<()> {
        Ok(())
    }
    fn tools(&mut self, _: &mut App) -> io::Result<bool> {
        Ok(false)
    }
    fn wait(&mut self, _: &mut App) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_closed_channel_ends_the_loop_with_the_worker_stopped() {
    let never = AtomicBool::new(false);
    let fake = FakeDisplays::default();
    let ended = |app: &mut App, keep_requests: bool, keep_updates: bool| {
        let (tx, requests) = channel::<Request>();
        let (updates, rx) = channel::<Update>();
        let _requests = keep_requests.then_some(requests);
        let _updates = keep_updates.then_some(updates);
        turn(&mut Still, app, &never, &tx, &rx, &fake).map_err(|e| e.to_string())
    };
    let stopped = Err("the worker stopped".to_string());

    let mut asking = ready_app();
    asking.go_tab(Tab::Sound, Instant::now());
    assert_eq!(ended(&mut asking, false, true), stopped, "a request finds no worker");
    assert_eq!(ended(&mut ready_app(), true, false), stopped, "no answer will ever come");
    assert!(ended(&mut ready_app(), true, true).is_ok(), "a live worker goes on");
}
