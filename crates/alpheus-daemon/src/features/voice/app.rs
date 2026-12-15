//! The voice feature's object on `App`: its configuration and, for now, what it answers to the
//! verbs (each later task fills one in).

mod read;

use super::{Lexicon, Note, State, Verb, VoiceConfig, load_lexicon, prepare, verdict};
use crate::captures::{Plan, plan_read};
use crate::log::write as log;
use crate::wayland::App;
use alpheus_common::launcher_ipc::{ReadVerb, Reply, Request, wipe};
use std::time::Instant;

/// Where a text to read came from, stamped with the key press that asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Selection(Instant),
    Area(Instant),
}

/// What `[voice]` switched on, and the state of what runs. Nothing is bound or armed while both
/// halves are off.
pub(crate) struct VoiceApp {
    config: VoiceConfig,
    /// What the pill says for a moment (the pill reads it).
    note: Option<Note>,
    no_protocol_logged: bool,
}

impl VoiceApp {
    pub(crate) fn new(config: &VoiceConfig) -> VoiceApp {
        VoiceApp { config: config.clone(), note: None, no_protocol_logged: false }
    }

    /// The lexicon of `[voice] lexicon`, if set and readable; else the reading goes on without it.
    fn lexicon(&self) -> Option<Lexicon> {
        let path = alpheus_common::toggle_state::expand(&self.config.lexicon, &|k| std::env::var_os(k))?;
        load_lexicon(&path).map_err(|_| log("voice: lexicon skipped")).ok()
    }

    /// The sentences of a text to read, the text wiped; nothing to read leaves the note.
    fn sentences_of(&mut self, mut text: String, lexicon: Option<&Lexicon>) -> Vec<String> {
        let sentences = prepare(&text, lexicon);
        wipe(&mut text);
        if sentences.is_empty() {
            self.note = Some(Note::NothingToRead);
        }
        sentences
    }

    #[allow(dead_code)] // read by the pill (the pill)
    pub(crate) fn note(&self) -> Option<Note> {
        self.note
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
            _ => return Reply::Error("not a voice request".into()),
        };
        match verdict(verb, &self.state()) {
            Ok(()) => Reply::Done,
            Err(text) => Reply::Error(text.into()),
        }
    }
}

/// `alpheus-launch --read` and `--dictate` (`launcher/socket_glue.rs`): the answer, and for the
/// read key the selection's read. Without a data-control protocol it says so once, in fixed words.
pub(crate) fn request(app: &mut App, request: &Request) -> Reply {
    let reply = app.voice.answer(request);
    if reply == Reply::Done && matches!(request, Request::Read(ReadVerb::Area)) {
        return read_area(app);
    }
    if reply == Reply::Done && matches!(request, Request::Read(ReadVerb::Selection)) && !crate::clipboard::control::read_for_voice(app) {
        if app.clipboard.is_none() && !std::mem::replace(&mut app.voice.no_protocol_logged, true) {
            log("voice: no data-control protocol; the selection is not read");
        }
        app.voice.note = Some(Note::NothingToRead);
    }
    reply
}

/// `--read area`: the capture flow with the reading goal; refused as `--capture ocr` is.
fn read_area(app: &mut App) -> Reply {
    match plan_read(app.screencopy.is_some(), app.capture_tools()) {
        Plan::Capture(job) => {
            app.capture_guarded("verb", |app| app.capture_begin(job));
            Reply::Done
        }
        Plan::Refuse(why) => Reply::Error(why.text().into()),
        Plan::Select | Plan::Stop => Reply::Done,
    }
}

impl App {
    /// A text to read aloud, from the selection or an area: split, the lexicon applied, the text
    /// wiped, then handed to the reading.
    pub(crate) fn voice_read_text(&mut self, source: Source, text: String) {
        let lexicon = self.voice.lexicon();
        let sentences = self.voice.sentences_of(text, lexicon.as_ref());
        if !sentences.is_empty() {
            read::begin(self, source, sentences);
        }
    }
}

#[cfg(test)]
mod tests;
