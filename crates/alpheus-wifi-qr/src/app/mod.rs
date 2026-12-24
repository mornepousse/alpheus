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

use std::ffi::OsString;
use std::time::Duration;

use alpheus_card::card::body::Body;
use alpheus_card::card::picture::Picture;
use alpheus_card::card::picture::picture_view::PictureView;
use alpheus_card::card::view::View;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::log::log;
use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::shell::{self, EXIT_FAILED, Shell};
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_card::secret::wipe_bytes;
use alpheus_common::backends::network::valid_uuid;
use alpheus_common::exec::executor::Executor;
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::calloop::channel;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::code;
use crate::nm::{self, Read};
use crate::payload::Refusal;

/// How long the card stays up when nobody closes it.
pub const CLOSE_AFTER: Duration = Duration::from_secs(120);
/// The layer namespace of the card and its scrims.
pub const NAMESPACE: &str = "alpheus-wifi-qr";
pub const KEYS: &str = "Esc close";
const TITLE: &str = "Wi-Fi QR code";
const OPEN: &str = "Open network, no password";

/// Nothing (the active Wi-Fi connection), or `--uuid <uuid>` with a uuid nmcli may be given.
// The one failure is "usage": main logs a fixed word and exits 2, there is nothing to carry.
#[allow(clippy::result_unit_err)]
pub fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Option<String>, ()> {
    let Some(flag) = args.next() else { return Ok(None) };
    if flag != "--uuid" {
        return Err(());
    }
    let uuid = args.next().and_then(|u| u.into_string().ok()).filter(|u| valid_uuid(u)).ok_or(())?;
    if args.next().is_some() {
        return Err(());
    }
    Ok(Some(uuid))
}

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

/// Reads the network, shows its code and returns the exit status (0 unless the card cannot show).
pub fn run(exec: &dyn Executor, uuid: Option<String>) -> i32 {
    let read = nm::read(exec, uuid.as_deref());
    if matches!(read, Read::Refused(_)) {
        log("refused");
    }
    let Ok((event_loop, mut shell)) = shell::connect(Qr::new(read), NAMESPACE) else {
        return EXIT_FAILED;
    };
    let handle = event_loop.handle();
    arm_close(&handle);
    // Another alpheus card is up: this one waits its turn, unmapped. A turn that cannot be asked
    // for does not keep the card from showing.
    match runtime_from(|k| std::env::var_os(k)).map(|dir| ask_turn(&dir)) {
        Some(Ok(Ask::Now(turn))) => begin(&mut shell, Some(turn)),
        Some(Ok(Ask::Later(waiter))) => {
            let inserted = handle.insert_source(waiter, |event, _, shell: &mut Shell<Qr>| match event {
                channel::Event::Msg(turn) => begin(shell, Some(turn)),
                channel::Event::Closed if !shell.shown() => {
                    log("no card turn");
                    begin(shell, None);
                }
                channel::Event::Closed => {}
            });
            if inserted.is_err() {
                log("no card turn");
                begin(&mut shell, None);
            }
        }
        _ => {
            log("no card turn");
            begin(&mut shell, None);
        }
    }
    shell::run(event_loop, shell)
}

/// The card's turn came: show it. The close timer is already running.
fn begin(shell: &mut Shell<Qr>, turn: Option<Turn>) {
    shell.driver.turn = turn;
    shell.show();
    log("shown");
}

/// Starts the close timer: `CLOSE_AFTER` from now, whether the card is up or still waiting.
fn arm_close(handle: &LoopHandle<'static, Shell<Qr>>) {
    let timer = Timer::from_duration(CLOSE_AFTER);
    let armed = handle.insert_source(timer, |_, _, shell: &mut Shell<Qr>| {
        let next = shell.driver.expired();
        shell.apply(next);
        TimeoutAction::Drop
    });
    if armed.is_err() {
        log("no timer");
    }
}

#[cfg(test)]
mod tests;
