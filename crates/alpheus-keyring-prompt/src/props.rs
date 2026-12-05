//! The properties of one gcr prompt (`GcrPrompt`, gcr's `gcr-prompt.c`): what the caller sends with
//! `PerformPrompt`, and what the prompter sends back with `PromptReady`.
//!
//! The caller's `a{sv}` lists only what changed; `merge` folds it into what is kept for the card.
//! Kept: `title`, `message`, `description`, `warning`, `password-new`, `continue-label`,
//! `cancel-label`. Ignored: `choice-label` (the card never shows gcr's checkbox), `caller-window`
//! (a layer-shell card has no parent window), the prompter's own `password-strength` and
//! `choice-chosen`, and any key gcr may add.
//!
//! Never:
//! - derive `Debug` on `Props` or `Variant`: they carry the caller's texts, which no log may show;
//! - answer `choice-chosen` other than `false`.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-keyring-prompt".

/// The values a prompt property takes; the bus layer converts D-Bus variants to these and back.
#[derive(Clone, PartialEq)]
pub enum Variant {
    Str(String),
    Bool(bool),
    Int(i32),
}

/// What the card shows for the active prompt. Empty texts are `None`, as gcr treats them.
#[derive(Default)]
pub struct Props {
    pub title: Option<String>,
    pub message: Option<String>,
    pub description: Option<String>,
    pub warning: Option<String>,
    pub password_new: bool,
    pub continue_label: Option<String>,
    pub cancel_label: Option<String>,
}

impl Props {
    /// Folds the changed properties in; unknown keys, ignored keys and wrong types change nothing.
    pub fn merge(&mut self, changed: &[(String, Variant)]) {
        for (key, value) in changed {
            let text = match value {
                Variant::Str(s) => Some((!s.is_empty()).then(|| s.clone())),
                _ => None,
            };
            match (key.as_str(), text, value) {
                ("title", Some(t), _) => self.title = t,
                ("message", Some(t), _) => self.message = t,
                ("description", Some(t), _) => self.description = t,
                ("warning", Some(t), _) => self.warning = t,
                ("continue-label", Some(t), _) => self.continue_label = t,
                ("cancel-label", Some(t), _) => self.cancel_label = t,
                ("password-new", _, Variant::Bool(b)) => self.password_new = *b,
                _ => {}
            }
        }
    }
}

/// The properties of a `PromptReady` answer: `choice-chosen` always `false`, and
/// `password-strength` when a password was asked (0 for an empty one, 1 otherwise).
pub fn reply_props(password_strength: Option<i32>) -> Vec<(String, Variant)> {
    let mut props = vec![("choice-chosen".to_owned(), Variant::Bool(false))];
    if let Some(strength) = password_strength {
        props.push(("password-strength".to_owned(), Variant::Int(strength)));
    }
    props
}

#[cfg(test)]
mod tests;
