//! What gpg-agent has said so far in one pinentry run, and what each of its lines asks for.
//!
//! Pure: `line` takes one line without its end and returns a `Step`, the program writes the answer
//! and shows the card. The texts (`SETDESC` and the rest) are kept unescaped until a `GETPIN`,
//! `CONFIRM` or `MESSAGE` asks for a card; `SETERROR` and `SETREPEAT` last until that card is
//! answered (`answered`), as in the reference pinentry.
//!
//! Never:
//! - answer `S PASSWORD_FROM_CACHE`: `OPTION allow-external-password-cache` is accepted and
//!   ignored, the PIN is always asked;
//! - keep a timeout past `LIMIT`: `SETTIMEOUT` can only shorten the 5 minutes.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-pinentry".

use std::time::Duration;

use crate::assuan::{Line, parse, unescape};

/// The longest a card waits for its answer, whatever `SETTIMEOUT` says.
pub const LIMIT: Duration = Duration::from_secs(5 * 60);
/// libassuan's answer to a command it does not know (`GPG_ERR_ASS_UNKNOWN_CMD` from its source).
pub const ERR_UNKNOWN: &str = "ERR 536871187 Unknown IPC command";
/// libassuan's answer to a line past `MAX_LINE` (`GPG_ERR_ASS_LINE_TOO_LONG`).
pub const ERR_LINE_TOO_LONG: &str = "ERR 536871175 Line too long";
/// libassuan's answer to a bad argument (`GPG_ERR_ASS_PARAMETER`): a `GETINFO` it cannot give.
pub const ERR_PARAMETER: &str = "ERR 536871192 IPC parameter error";

/// gpg-agent's texts for the next card.
#[derive(Default)]
pub struct Texts {
    pub title: String,
    pub desc: String,
    pub prompt: String,
    pub error: Option<String>,
    pub ok: Option<String>,
    pub cancel: Option<String>,
    pub notok: Option<String>,
    pub repeat: Option<String>,
    pub repeat_error: Option<String>,
}

/// The card a line asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAsk {
    Pin,
    Confirm { one_button: bool },
}

/// What the program does with a line.
#[derive(Debug)]
pub enum Step {
    /// Write this line: `OK` or a fixed `ERR`.
    Reply(&'static str),
    /// Write `D <text>`, then `OK`.
    Info(String),
    /// Show the card; the program answers when it is answered.
    Card(CardAsk),
    /// Write `OK` and end.
    Bye,
    /// Nothing to write: an empty line or an Assuan comment (`#`).
    Quiet,
}

#[derive(Default)]
pub struct Session {
    pub texts: Texts,
    /// `SETTIMEOUT`'s, already capped at `LIMIT`; None when it was never set (or set to 0).
    pub timeout: Option<Duration>,
}

impl Session {
    pub fn greeting() -> &'static str {
        "OK Pleased to meet you"
    }

    /// How long the next card waits for its answer.
    pub fn deadline(&self) -> Duration {
        self.timeout.unwrap_or(LIMIT)
    }

    /// The card was answered (or cancelled, or timed out): the error and the repeat were for it.
    pub fn answered(&mut self) {
        self.texts.error = None;
        self.texts.repeat = None;
    }

    pub fn line(&mut self, line: &str) -> Step {
        let Line::Command { name, arg } = parse(line) else { return Step::Reply(ERR_LINE_TOO_LONG) };
        if name.is_empty() || name.starts_with('#') {
            return Step::Quiet;
        }
        let texts = &mut self.texts;
        let some = || Some(unescape(arg));
        match name.to_ascii_uppercase().as_str() {
            "SETDESC" => texts.desc = unescape(arg),
            "SETPROMPT" => texts.prompt = unescape(arg),
            "SETTITLE" => texts.title = unescape(arg),
            "SETERROR" => texts.error = some(),
            "SETOK" => texts.ok = some(),
            "SETCANCEL" => texts.cancel = some(),
            "SETNOTOK" => texts.notok = some(),
            "SETREPEAT" => texts.repeat = some(),
            "SETREPEATERROR" => texts.repeat_error = some(),
            "SETTIMEOUT" => {
                let secs = arg.trim().parse::<u64>().unwrap_or(0);
                self.timeout = (secs > 0).then(|| Duration::from_secs(secs).min(LIMIT));
            }
            "GETPIN" => return Step::Card(CardAsk::Pin),
            "CONFIRM" => return Step::Card(CardAsk::Confirm { one_button: arg.split_whitespace().any(|a| a == "--one-button") }),
            "MESSAGE" => return Step::Card(CardAsk::Confirm { one_button: true }),
            "GETINFO" => {
                return match arg.trim() {
                    "flavor" => Step::Info("alpheus".to_string()),
                    "version" => Step::Info(env!("CARGO_PKG_VERSION").to_string()),
                    "pid" => Step::Info(std::process::id().to_string()),
                    _ => Step::Reply(ERR_PARAMETER),
                };
            }
            "BYE" => return Step::Bye,
            // Accepted and unused: the options (the external cache among them), the key's grip, the
            // quality bar, the generate button, a reset, a no-op, the repeat's success text.
            "OPTION" | "SETKEYINFO" | "SETQUALITYBAR" | "SETQUALITYBAR_TT" | "SETGENPIN" | "SETGENPIN_TT" | "SETREPEATOK" | "RESET"
            | "NOP" | "CLEARPASSPHRASE" => {}
            _ => return Step::Reply(ERR_UNKNOWN),
        }
        Step::Reply("OK")
    }
}

#[cfg(test)]
mod tests;
