//! `FakeChargeAct`, a charge-limit connection that records its calls.

use crate::battery::charge::act::charge_act::ChargeAct;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

/// What `FakeChargeAct` records and answers.
#[derive(Default)]
struct Acted {
    /// (owner, paths, enable) of every `send`.
    sent: Vec<(String, Vec<String>, bool)>,
    /// The outcomes `answer` gives, in order, to calls in flight (true: every battery answered).
    answers: VecDeque<bool>,
    waiting: bool,
    closes: usize,
    /// `send` fails (no connection could be made).
    refuse_send: bool,
}

/// The acting connection in memory: records the calls, answers from a queue. Never a bus.
#[derive(Clone, Default)]
pub struct FakeChargeAct(Arc<Mutex<Acted>>);

impl FakeChargeAct {
    fn state(&self) -> std::sync::MutexGuard<'_, Acted> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn with_answers(answers: &[bool]) -> FakeChargeAct {
        let act = FakeChargeAct::default();
        act.state().answers = answers.iter().copied().collect();
        act
    }

    pub fn refusing_to_send() -> FakeChargeAct {
        let act = FakeChargeAct::default();
        act.state().refuse_send = true;
        act
    }

    pub fn sent(&self) -> Vec<(String, Vec<String>, bool)> {
        self.state().sent.clone()
    }

    pub fn closes(&self) -> usize {
        self.state().closes
    }
}

impl ChargeAct for FakeChargeAct {
    fn send(&mut self, owner: &str, paths: &[String], enable: bool) -> io::Result<()> {
        let mut s = self.state();
        s.sent.push((owner.to_string(), paths.to_vec(), enable));
        if s.refuse_send {
            return Err(io::Error::other("no connection"));
        }
        s.waiting = true;
        Ok(())
    }

    fn answer(&mut self) -> Option<io::Result<()>> {
        let mut s = self.state();
        if !s.waiting {
            return None;
        }
        let ok = s.answers.pop_front()?;
        s.waiting = false;
        Some(if ok { Ok(()) } else { Err(io::Error::other("refused")) })
    }

    fn close(&mut self) {
        let mut s = self.state();
        s.waiting = false;
        s.closes += 1;
    }
}
