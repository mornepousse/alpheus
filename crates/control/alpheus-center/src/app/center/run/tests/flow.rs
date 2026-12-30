//! A worker that stopped ends the control center, whichever way the loop learns it; a turn waits in
//! short slices only while the worker owes answers.

use crate::app::center::App;
use crate::app::center::run::flow::{SLICE, TURN, turn};
use crate::app::center::run::front::Front;
use crate::app::center::testing::{FakeDisplays, ready_app};
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::tab::Tab;
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

struct Still;

impl Front for Still {
    fn draw(&mut self, _: &App) -> io::Result<()> {
        Ok(())
    }
    fn tools(&mut self, _: &mut App) -> io::Result<bool> {
        Ok(false)
    }
    fn wait(&mut self, _: &mut App, _: Duration) -> io::Result<bool> {
        Ok(false)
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

/// A front that records the limit of each wait, and on wait number `answer_on` (from 1) answers
/// every request the turn sent, as the worker does after a batch.
struct Timed {
    limits: Vec<Duration>,
    answer_on: usize,
    requests: Receiver<Request>,
    worker: Sender<Update>,
}

impl Front for Timed {
    fn draw(&mut self, _: &App) -> io::Result<()> {
        Ok(())
    }
    fn tools(&mut self, _: &mut App) -> io::Result<bool> {
        Ok(false)
    }
    fn wait(&mut self, _: &mut App, limit: Duration) -> io::Result<bool> {
        self.limits.push(limit);
        if self.limits.len() == self.answer_on {
            let n = self.requests.try_iter().count();
            self.worker.send(Update::Answered(n)).unwrap();
        }
        Ok(false)
    }
}

/// One turn of `app` with a `Timed` front: the limits it waited with, and the app after.
fn timed_turn(app: &mut App, answer_on: usize) -> Vec<Duration> {
    let (tx, requests) = channel::<Request>();
    let (worker, rx) = channel::<Update>();
    let mut front = Timed { limits: Vec::new(), answer_on, requests, worker };
    let fake = FakeDisplays::default();
    turn(&mut front, app, &AtomicBool::new(false), &tx, &rx, &fake).unwrap();
    front.limits
}

#[test]
fn at_rest_a_turn_waits_one_whole_turn() {
    let mut app = ready_app();
    let n = app.take_requests().len();
    app.on_update(Update::Answered(n), Instant::now());
    assert!(!app.awaits_answers());
    assert_eq!(timed_turn(&mut app, 0), [TURN]);
}

#[test]
fn while_the_worker_owes_answers_a_turn_waits_in_slices_until_one_comes() {
    let mut app = ready_app();
    app.go_tab(Tab::Sound, Instant::now());
    assert_eq!(timed_turn(&mut app, 3), [SLICE; 3], "the turn ends at the answer, drawn on the next");
    assert!(!app.awaits_answers(), "every request answered");
}

#[test]
fn a_worker_that_takes_long_costs_no_more_than_one_turn_of_slices() {
    let mut app = ready_app();
    app.go_tab(Tab::Sound, Instant::now());
    let limits = timed_turn(&mut app, 0);
    assert!(limits.iter().all(|l| *l == SLICE), "{limits:?}");
    assert_eq!(limits.iter().sum::<Duration>(), TURN, "no longer than a turn at rest");
    assert!(app.awaits_answers());
}
