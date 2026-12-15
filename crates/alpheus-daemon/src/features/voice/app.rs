//! The voice feature's object on `App`: its configuration and, for now, what it answers to the
//! verbs (each later task fills one in).

use super::{State, Verb, VoiceConfig, verdict};
use crate::wayland::App;
use alpheus_common::launcher_ipc::{Reply, Request};

/// What `[voice]` switched on, and the state of what runs. Nothing is bound or armed while both
/// halves are off.
pub(crate) struct VoiceApp {
    config: VoiceConfig,
}

impl VoiceApp {
    pub(crate) fn new(config: &VoiceConfig) -> VoiceApp {
        VoiceApp { config: config.clone() }
    }

    fn state(&self) -> State {
        State {
            reads: self.config.reads(),
            dictates: self.config.dictates(),
            reading: false,
            dictating: false,
            speed_at: self.config.speed_at(),
        }
    }

    /// The answer to `request`: the refusal's words, or Done. Pure; the verbs' effects come with
    /// their tasks.
    pub(crate) fn answer(&self, request: &Request) -> Reply {
        let verb = match request {
            Request::Read(v) => Verb::Read(*v),
            Request::Dictate(v) => Verb::Dictate(*v),
            _ => return Reply::Done,
        };
        match verdict(verb, &self.state()) {
            Ok(()) => Reply::Done,
            Err(text) => Reply::Error(text.into()),
        }
    }
}

impl App {
    /// `alpheus-launch --read` and `--dictate` (`launcher/socket_glue.rs`).
    pub(crate) fn voice_request(&mut self, request: &Request) -> Reply {
        self.voice.answer(request)
    }
}

#[cfg(test)]
mod tests;
