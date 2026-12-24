//! The program's card: the connected network's QR code, its name and its password in clear, over a
//! dimmed screen. The card on screen is `alpheus_card::screen::shell`; this is its driver, and `run` is the
//! whole program: read through `nm`, encode, wait for the card's turn, show.
//!
//! The card closes on Esc, Enter, `q`, a click, and by itself after `CLOSE_AFTER`: a password left
//! on a screen is not left for long, nor in memory: the timer starts with the program, before the
//! card's turn is asked, so a card waiting behind another one goes after the same two minutes. One
//! calloop loop; the close timer is the only timer, armed once.
//!
//! Never:
//! - log or `Debug` the network's name, the password or the payload (`log` takes fixed words);
//! - keep the password in a `String` the driver does not wipe (`Qr::wipe`, on drop);
//! - start a thread.
//!
//! See: docs/features/network.md.

use alpheus_card::card::body::Body;
use alpheus_card::card::picture::Picture;
use alpheus_card::card::picture::picture_view::PictureView;
use alpheus_card::card::view::View;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::turn::Turn;
use alpheus_card::secret::wipe_bytes;

use super::code;
use crate::network::nm::Read;
use crate::network::refusal::Refusal;

pub mod app;

pub const KEYS: &str = "Esc close";
const TITLE: &str = "Wi-Fi QR code";
const OPEN: &str = "Open network, no password";

/// The card's driver: what to draw, nothing to answer.
pub struct Qr {
    /// Held while the card is up: no other alpheus card shows meanwhile.
    turn: Option<Turn>,
    picture: Option<Picture>,
    pairs: Vec<(&'static str, String)>,
    message: &'static str,
}

impl Qr {
    /// The card of what `nm::read` came to.
    pub fn new(read: Read) -> Qr {
        let mut qr = Qr { turn: None, picture: None, pairs: Vec::new(), message: "" };
        match read {
            Read::Code { profile, payload, secret } => match code::encode(&payload) {
                Some(picture) => {
                    qr.picture = Some(picture);
                    qr.pairs.push(("Network", profile.ssid.clone()));
                    match secret.as_ref().and_then(|s| std::str::from_utf8(s.bytes()).ok()) {
                        Some(password) => qr.pairs.push(("Password", password.to_string())),
                        None => qr.message = OPEN,
                    }
                }
                None => qr.message = Refusal::BadName.message(),
            },
            Read::Refused(r) => qr.message = r.message(),
        }
        qr
    }

    /// The close timer fired (the card may be up or still waiting its turn).
    pub fn expired(&mut self) -> Next {
        Next::Exit(0)
    }

    /// Zeroes what the driver holds of the network, the password above all.
    fn wipe(&mut self) {
        for (_, value) in &mut self.pairs {
            // SAFETY: zero bytes are valid UTF-8, so the String stays well formed.
            wipe_bytes(unsafe { value.as_bytes_mut() });
        }
    }
}

impl Drop for Qr {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl Driver for Qr {
    fn view<'a>(&'a self, _field: &'a Field) -> View<'a> {
        View {
            title: TITLE,
            message: self.message,
            users: &[],
            chosen: 0,
            notice: None,
            body: Body::Picture(PictureView { picture: self.picture.as_ref(), pairs: &self.pairs }),
            keys: KEYS,
        }
    }

    fn action(&mut self, action: Action, _field: &mut Field) -> Next {
        match action {
            Action::Submit | Action::Cancel => Next::Exit(0),
            _ => Next::Stay,
        }
    }

    fn clicks(&self) -> bool {
        true
    }

    fn click(&mut self) -> Next {
        Next::Exit(0)
    }
}

#[cfg(test)]
mod tests;
