//! The card's input field: what the keys do to the password, the prompt text and the notice.
//!
//! Pure state, no drawing and no I/O. The field holds the PAM prompt the helper asked, the echo
//! mode, a `Secret` and one notice line; `key` says what a key means (`Action`) and `view` what
//! to draw: dots for a hidden answer, the text itself for a visible one (a verification code).
//! Enter submits only once a prompt was asked; the caller sends `secret()` and calls `submitted`.
//! A new password is asked twice (`ask_new`): Enter on the first entry parks it in a second
//! `Secret` and asks again; Enter on the repeat submits when both match, else wipes both.
//!
//! Never:
//! - derive `Debug` or `Clone` on `Field`, `Notice` or `Key`: they carry PAM text or the password;
//! - keep the password anywhere but the `Secret`: `view` borrows it, it never copies it into a
//!   `String`.
//!
//! See: docs/features/polkit.md.

use crate::secret::Secret;

pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
    /// Ctrl+U: clear what is typed (the lock screen's meaning of the chord).
    ClearLine,
    Text(char),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Echo {
    Hidden,
    Visible,
}

pub enum Notice {
    Info(String),
    Error(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Submit,
    Cancel,
    NextUser,
    /// The repeated new password differed: both entries are wiped, the first is asked again.
    Mismatch,
}

/// Where a new password is: a single entry, the first of two, or its repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Single,
    NewFirst,
    NewRepeat,
}

pub enum Shown<'a> {
    Dots(usize),
    Text(&'a str),
}

pub struct FieldView<'a> {
    pub prompt: &'a str,
    pub shown: Shown<'a>,
}

pub struct Field {
    secret: Box<Secret>,
    echo: Echo,
    prompt: String,
    notice: Option<Notice>,
    asked: bool,
    stage: Stage,
    repeat_prompt: String,
    /// The first entry of a new password while its repeat is typed; empty otherwise. Allocated
    /// by the first `ask_new` only, so a field that never asks for a new password costs nothing.
    first: Option<Box<Secret>>,
}

impl Field {
    pub fn new() -> Field {
        Field {
            secret: Secret::new(),
            echo: Echo::Hidden,
            prompt: String::new(),
            notice: None,
            asked: false,
            stage: Stage::Single,
            repeat_prompt: String::new(),
            first: None,
        }
    }

    /// The helper asked a question: show `prompt` and accept Enter. A new password's parked first
    /// entry, if any, is wiped.
    pub fn ask(&mut self, prompt: String, echo: Echo) {
        self.wipe_first();
        self.prompt = prompt;
        self.echo = echo;
        self.asked = true;
        self.stage = Stage::Single;
    }

    /// A new password is wanted: ask `prompt`, then `repeat_prompt`; both entries stay hidden.
    pub fn ask_new(&mut self, prompt: String, repeat_prompt: String) {
        self.wipe_first();
        self.secret.wipe();
        self.prompt = prompt;
        self.repeat_prompt = repeat_prompt;
        self.echo = Echo::Hidden;
        self.asked = true;
        self.stage = Stage::NewFirst;
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    fn wipe_first(&mut self) {
        if let Some(first) = self.first.as_mut() {
            first.wipe();
        }
    }

    /// Enter in a new-password stage: park the first entry, or compare it with the repeat.
    fn enter_new(&mut self) -> Action {
        if self.stage == Stage::NewFirst {
            // Swapping the boxes moves no byte: the typed entry becomes `first`, the buffer left
            // behind is the wiped one.
            let first = self.first.get_or_insert_with(Secret::new);
            std::mem::swap(&mut self.secret, first);
            self.stage = Stage::NewRepeat;
            return Action::Redraw;
        }
        let same = self.first.as_ref().is_some_and(|f| f.bytes() == self.secret.bytes());
        if same {
            return Action::Submit;
        }
        self.secret.wipe();
        self.wipe_first();
        self.stage = Stage::NewFirst;
        Action::Mismatch
    }

    pub fn key(&mut self, key: Key, users: usize) -> Action {
        match key {
            Key::Enter if self.asked && self.stage != Stage::Single => self.enter_new(),
            Key::Enter if self.asked => Action::Submit,
            Key::Escape => Action::Cancel,
            Key::Tab if users > 1 => Action::NextUser,
            Key::Enter | Key::Tab => Action::None,
            Key::Backspace => changed(self.secret.pop()),
            Key::ClearLine => {
                let had = !self.secret.is_empty();
                self.secret.wipe();
                changed(had)
            }
            Key::Text(c) if c.is_control() => Action::None,
            Key::Text(c) => changed(self.secret.push(c)),
        }
    }

    /// What Enter sends.
    pub fn secret(&self) -> &[u8] {
        self.secret.bytes()
    }

    /// The answer went to the helper: wipe it and wait for the next question.
    pub fn submitted(&mut self) {
        self.secret.wipe();
        self.wipe_first();
        self.stage = Stage::Single;
        self.asked = false;
        self.echo = Echo::Hidden;
    }

    pub fn notice(&mut self, n: Notice) {
        self.notice = Some(n);
    }

    pub fn clear_notice(&mut self) {
        self.notice = None;
    }

    /// A new helper session or another user: nothing asked, nothing typed, no prompt.
    pub fn reset(&mut self) {
        self.secret.wipe();
        self.wipe_first();
        self.stage = Stage::Single;
        self.asked = false;
        self.echo = Echo::Hidden;
        self.prompt.clear();
    }

    pub fn view(&self) -> FieldView<'_> {
        let shown = match self.echo {
            Echo::Hidden => Shown::Dots(self.secret.chars()),
            Echo::Visible => Shown::Text(std::str::from_utf8(self.secret.bytes()).unwrap_or("")),
        };
        let prompt = if self.stage == Stage::NewRepeat { &self.repeat_prompt } else { &self.prompt };
        FieldView { prompt, shown }
    }

    pub fn notice_ref(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

fn changed(did: bool) -> Action {
    if did { Action::Redraw } else { Action::None }
}

#[cfg(test)]
mod tests;
