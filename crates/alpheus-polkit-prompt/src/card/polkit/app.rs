//! The program around the driver: the request read from stdin, the card connected, its turn asked.

use std::io::Read;

use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::shell::{self, Shell};
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_common::polkit_request::{self, request::Request};
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::channel;

use super::{EXIT_CANCELLED, EXIT_FAILED, Polkit};
use crate::card::identities;
use crate::card::system::System;
use crate::helper::conversation::Conversation;
use crate::log::log;

/// The most stdin is read for: far above the largest request `encode` writes.
pub const MAX_STDIN: usize = 64 * 1024;
/// The layer namespace of the card and its scrims.
const NAMESPACE: &str = "alpheus-polkit";

/// The request on `r`, at most `MAX_STDIN` bytes read; None when it is longer or does not decode.
pub fn read_request(r: &mut impl Read) -> Option<Request> {
    let mut bytes = Vec::new();
    r.take(MAX_STDIN as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX_STDIN {
        return None;
    }
    polkit_request::decode::decode(&bytes).ok()
}

/// Shows the card for `request` and returns the exit status (`EXIT_*`).
pub fn run(request: Request) -> i32 {
    // SAFETY: plain getuid.
    let me = unsafe { libc::getuid() };
    let Some(users) = identities::users(&request.identities, &System, me) else {
        log("no usable identity");
        return EXIT_CANCELLED;
    };
    let polkit =
        Polkit { handle: None, turn: None, request, users, chosen: 0, conv: Conversation::default(), token: None, pam_error: false };
    let Ok((event_loop, mut shell)) = shell::connect(polkit, NAMESPACE) else {
        return EXIT_FAILED;
    };
    let handle = event_loop.handle();
    shell.driver.handle = Some(handle.clone());
    // Another alpheus card is up: this one waits its turn, unmapped. A turn that cannot be asked
    // for (no runtime directory, no lock file) does not keep the card from showing.
    match runtime_from(|k| std::env::var_os(k)).map(|dir| ask_turn(&dir)) {
        Some(Ok(Ask::Now(turn))) => begin(&mut shell, Some(turn)),
        Some(Ok(Ask::Later(channel))) => {
            let inserted = handle.insert_source(channel, |event, (), shell: &mut Shell<Polkit>| match event {
                channel::Event::Msg(turn) => begin(shell, Some(turn)),
                // The waiter failed without a turn (after a turn, the closing is only its end).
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

/// The card's turn came: show it and start talking to the helper.
fn begin(shell: &mut Shell<Polkit>, turn: Option<Turn>) {
    shell.driver.turn = turn;
    shell.show();
    let Shell { driver, field, .. } = shell;
    driver.start_session(field);
}
