//! The state of gcr's prompter (`org.gnome.keyring.internal.Prompter`), pure: no bus, no card.
//!
//! `step` takes what happened (a method call, a vanished caller, the card's answer, the deadline)
//! and returns what to do, in order. The flow is gcr's `gcr-system-prompter.c` in its single mode:
//! - `BeginPrompting` makes the caller active at once (`PromptReady("")` with the prompter's public
//!   key) or queues it behind the active one;
//! - `PerformPrompt` from the active caller reads its exchange, takes its properties and shows the
//!   card, or updates it when it is already up (a retry with a `warning`): never a second card;
//! - the answer goes back as `PromptReady("yes" | "no")`; a password travels in the exchange;
//! - `StopPrompting` closes the card, says `PromptDone` and activates the next caller;
//! - a caller that leaves the bus loses all its callbacks, and gets no message.
//!
//! Errors are the ones gcr's prompter sends (gcr `gcr/gcr-system-prompter.c` at 2709cd4c): a second
//! `BeginPrompting` of a callback (`prompter_method_begin_prompting`, l. 772-778), and a
//! `PerformPrompt` from a callback that is not active or whose card already asks
//! (`prompter_method_perform_prompt`, l. 889-899), are `org.freedesktop.DBus.Error.Failed`; an
//! exchange that cannot be read is `InvalidArgs` (l. 913-919). gcr's own
//! `org.gnome.keyring.Prompter.InProgress` never crosses the bus: its client raises it when its
//! open timeout expires (`gcr-system-prompt.c`, l. 896). A `"no"` carries the public key only, the
//! bytes of gcr's `send (NULL)`.
//!
//! Never:
//! - derive `Debug` on `Caller`, `In` or `Out`: they carry bus names, paths and the caller's texts;
//! - keep the typed password: it is borrowed for the one `step` that sends it.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-keyring-prompt".

use std::collections::VecDeque;

use crate::exchange::Exchange;
use crate::props::{Props, Variant, reply_props};

pub const FAILED: &str = "org.freedesktop.DBus.Error.Failed";
pub const INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";

/// A prompt's callback: the caller's unique bus name and the object it exports.
#[derive(Clone, PartialEq)]
pub struct Caller {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Password,
    Confirm,
}

pub enum In {
    Begin(Caller),
    Perform {
        caller: Caller,
        kind: Kind,
        changed: Vec<(String, Variant)>,
        exchange: String,
    },
    Stop(Caller),
    /// A unique name left the bus.
    Vanished(String),
    Answered(Answer),
    TimedOut,
}

/// The card's answer; the typed bytes stay in the shell's field and come with `step`'s `secret`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Password,
    Confirmed,
    Cancelled,
}

pub enum Out {
    /// `PromptReady(reply, props, exchange)` on the caller's callback; `reply` is `""`, `"yes"` or
    /// `"no"`.
    Ready {
        to: Caller,
        reply: &'static str,
        props: Vec<(String, Variant)>,
        exchange: String,
    },
    /// `PromptDone()` on the caller's callback.
    Done(Caller),
    /// The error reply of the method call just made.
    Error {
        to: Caller,
        name: &'static str,
    },
    ShowCard,
    UpdateCard,
    HideCard,
    ArmDeadline,
    DisarmDeadline,
    /// Nothing active and nobody waiting: the program may arm its exit.
    Idle,
}

/// The active prompt: its own exchange and properties, as gcr creates one prompt per callback.
struct Active {
    caller: Caller,
    props: Props,
    exchange: Exchange,
    asking: Option<Kind>,
    shown: bool,
}

impl Active {
    fn new(caller: Caller) -> Active {
        Active { caller, props: Props::default(), exchange: Exchange::new(), asking: None, shown: false }
    }
}

#[derive(Default)]
pub struct Prompter {
    active: Option<Active>,
    waiting: VecDeque<Caller>,
}

impl Prompter {
    pub fn new() -> Prompter {
        Prompter::default()
    }

    /// The properties of the active prompt, for the card.
    pub fn props(&self) -> Option<&Props> {
        self.active.as_ref().map(|a| &a.props)
    }

    /// What the card asks for, while it waits for an answer.
    pub fn asking(&self) -> Option<Kind> {
        self.active.as_ref().and_then(|a| a.asking)
    }

    /// One event; `secret` is the typed password with `Answered(Answer::Password)`.
    pub fn step(&mut self, input: In, secret: Option<&[u8]>) -> Vec<Out> {
        match input {
            In::Begin(caller) => self.begin(caller),
            In::Perform { caller, kind, changed, exchange } => self.perform(caller, kind, &changed, &exchange),
            In::Stop(caller) => self.stop(&caller),
            In::Vanished(name) => self.vanished(&name),
            In::Answered(answer) => self.answered(answer, secret),
            In::TimedOut => self.answered(Answer::Cancelled, None),
        }
    }

    fn begin(&mut self, caller: Caller) -> Vec<Out> {
        let active = self.active.as_ref().is_some_and(|a| a.caller == caller);
        if active || self.waiting.contains(&caller) {
            return vec![Out::Error { to: caller, name: FAILED }];
        }
        if self.active.is_some() {
            self.waiting.push_back(caller);
            return Vec::new();
        }
        vec![self.activate(caller)]
    }

    fn perform(&mut self, caller: Caller, kind: Kind, changed: &[(String, Variant)], exchange: &str) -> Vec<Out> {
        let Some(active) = self.active.as_mut().filter(|a| a.caller == caller && a.asking.is_none()) else {
            return vec![Out::Error { to: caller, name: FAILED }];
        };
        if !active.exchange.receive(exchange) {
            return vec![Out::Error { to: caller, name: INVALID_ARGS }];
        }
        active.props.merge(changed);
        active.asking = Some(kind);
        let card = if active.shown { Out::UpdateCard } else { Out::ShowCard };
        active.shown = true;
        vec![card, Out::ArmDeadline]
    }

    fn answered(&mut self, answer: Answer, secret: Option<&[u8]>) -> Vec<Out> {
        let Some(active) = self.active.as_mut() else {
            return Vec::new();
        };
        let Some(kind) = active.asking.take() else {
            return Vec::new();
        };
        let (reply, props, exchange) = match (answer, kind) {
            (Answer::Cancelled, _) => ("no", reply_props(None), active.exchange.begin()),
            (_, Kind::Confirm) => ("yes", reply_props(None), active.exchange.begin()),
            (_, Kind::Password) => {
                let secret = secret.unwrap_or_default();
                match active.exchange.send(secret) {
                    Some(sent) => ("yes", reply_props(Some(i32::from(!secret.is_empty()))), sent),
                    // Past the card's capacity: cannot happen with a `Secret`, refused if it does.
                    None => ("no", reply_props(None), active.exchange.begin()),
                }
            }
        };
        let to = active.caller.clone();
        vec![Out::Ready { to, reply, props, exchange }, Out::DisarmDeadline]
    }

    fn stop(&mut self, caller: &Caller) -> Vec<Out> {
        if self.active.as_ref().is_some_and(|a| a.caller == *caller) {
            let mut outs = self.close();
            outs.push(Out::Done(caller.clone()));
            outs.push(self.next());
            return outs;
        }
        let before = self.waiting.len();
        self.waiting.retain(|c| c != caller);
        if self.waiting.len() == before {
            return Vec::new();
        }
        vec![Out::Done(caller.clone())]
    }

    fn vanished(&mut self, name: &str) -> Vec<Out> {
        self.waiting.retain(|c| c.name != name);
        if !self.active.as_ref().is_some_and(|a| a.caller.name == name) {
            return Vec::new();
        }
        let mut outs = self.close();
        outs.push(self.next());
        outs
    }

    /// Drops the active prompt and takes its card down.
    fn close(&mut self) -> Vec<Out> {
        let mut outs = Vec::new();
        if let Some(active) = self.active.take() {
            if active.asking.is_some() {
                outs.push(Out::DisarmDeadline);
            }
            if active.shown {
                outs.push(Out::HideCard);
            }
        }
        outs
    }

    /// The next waiting caller's `PromptReady("")`, or `Idle`.
    fn next(&mut self) -> Out {
        match self.waiting.pop_front() {
            Some(caller) => self.activate(caller),
            None => Out::Idle,
        }
    }

    fn activate(&mut self, caller: Caller) -> Out {
        let active = Active::new(caller.clone());
        let exchange = active.exchange.begin();
        self.active = Some(active);
        Out::Ready { to: caller, reply: "", props: Vec::new(), exchange }
    }
}

#[cfg(test)]
mod tests;
