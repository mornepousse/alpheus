//! `Texts`, gpg-agent's texts for the next card.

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
