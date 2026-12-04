//! The card's input field: what the keys do to the password, the prompt text and the notice.
//!
//! Pure state, no drawing and no I/O. The field holds the PAM prompt the helper asked, the echo
//! mode, a `Secret` and one notice line; `key` says what a key means (`Action`) and `view` what
//! to draw: dots for a hidden answer, the text itself for a visible one (a verification code).
//! Enter submits only once a prompt was asked; the caller sends `secret()` and calls `submitted`.
//!
//! Never:
//! - derive `Debug` or `Clone` on `Field`, `Notice` or `Key`: they carry PAM text or the password;
//! - keep the password anywhere but the `Secret`: `view` borrows it, it never copies it into a
//!   `String`.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use crate::secret::Secret;

pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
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
}

impl Field {
    pub fn new() -> Field {
        Field { secret: Secret::new(), echo: Echo::Hidden, prompt: String::new(), notice: None, asked: false }
    }

    /// The helper asked a question: show `prompt` and accept Enter.
    pub fn ask(&mut self, prompt: String, echo: Echo) {
        self.prompt = prompt;
        self.echo = echo;
        self.asked = true;
    }

    pub fn key(&mut self, key: Key, users: usize) -> Action {
        match key {
            Key::Enter if self.asked => Action::Submit,
            Key::Escape => Action::Cancel,
            Key::Tab if users > 1 => Action::NextUser,
            Key::Enter | Key::Tab => Action::None,
            Key::Backspace => changed(self.secret.pop()),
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
        self.asked = false;
        self.echo = Echo::Hidden;
        self.prompt.clear();
    }

    pub fn view(&self) -> FieldView<'_> {
        let shown = match self.echo {
            Echo::Hidden => Shown::Dots(self.secret.chars()),
            Echo::Visible => Shown::Text(std::str::from_utf8(self.secret.bytes()).unwrap_or("")),
        };
        FieldView { prompt: &self.prompt, shown }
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
