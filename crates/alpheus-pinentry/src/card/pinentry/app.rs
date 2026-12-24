//! The program around the driver: gpg-agent's lines served, the card asked, its turn, its deadline and its grace.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd, OwnedFd};

use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::shell::{self, EXIT_FAILED, Shell};
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_card::screen::unavailable::Unavailable;
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, Mode, PostAction, channel};

use super::{ERR_CANCELLED, Pinentry, send};
use crate::log::log;
use crate::protocol::card_ask::CardAsk;
use crate::protocol::got::Got;
use crate::protocol::lines::Lines;
use crate::protocol::session::{ERR_LINE_TOO_LONG, Session};
use crate::protocol::step::Step;

/// The layer namespace of the card and its scrims.
pub const NAMESPACE: &str = "alpheus-pinentry";
/// pinentry's timeout (`GPG_ERR_TIMEOUT`).
pub const ERR_TIMEOUT: &str = "ERR 83886142 Timeout";

/// What follows a step.
enum Then {
    Serve,
    Card(CardAsk),
    Exit,
}

/// The connection to a compositor, made with the driver it will carry.
pub type Connected = (EventLoop<'static, Shell<Pinentry>>, Shell<Pinentry>);

/// Writes the answer of a step that needs no card.
fn reply(step: Step, out: &mut File) -> Then {
    let sent = match step {
        Step::Reply(line) => send(out, line),
        // flavor, version, pid: nothing to escape.
        Step::Info(info) => send(out, &format!("D {info}")) && send(out, "OK"),
        Step::Quiet => true,
        Step::Bye => {
            let _ = send(out, "OK");
            return Then::Exit;
        }
        Step::Card(ask) => return Then::Card(ask),
    };
    if sent { Then::Serve } else { Then::Exit }
}

fn step_of(session: &mut Session, got: Got) -> Step {
    match got {
        Got::Line(line) => session.line(&line),
        Got::TooLong => Step::Reply(ERR_LINE_TOO_LONG),
    }
}

/// Serves gpg-agent's lines from `input`, answers on `output`, and returns the exit code. `connect`
/// is called at the first card (and again at the next one while it fails).
pub fn serve(input: OwnedFd, output: OwnedFd, mut connect: impl FnMut(Pinentry) -> Result<Connected, Unavailable>) -> i32 {
    let (mut input, mut out) = (File::from(input), File::from(output));
    let mut session = Session::default();
    let mut lines = Lines::default();
    if !send(&mut out, Session::greeting()) {
        return 0;
    }
    loop {
        let Some(got) = lines.next_line() else {
            match lines.fill(&mut input) {
                Ok(0) | Err(_) => return 0,
                Ok(_) => continue,
            }
        };
        let ask = match reply(step_of(&mut session, got), &mut out) {
            Then::Serve => continue,
            Then::Exit => return 0,
            Then::Card(ask) => ask,
        };
        let Ok((event_loop, mut shell)) = connect(Pinentry::new()) else {
            session.answered();
            if !send(&mut out, ERR_CANCELLED) {
                return 0;
            }
            continue;
        };
        let driver = &mut shell.driver;
        driver.session = session;
        driver.lines = lines;
        driver.handle = Some(event_loop.handle());
        let source = input.as_fd().try_clone_to_owned();
        driver.input = Some(input);
        driver.out = Some(out);
        let Ok(source) = source else {
            log("no input source");
            return EXIT_FAILED;
        };
        let inserted = event_loop.handle().insert_source(Generic::new(source, Interest::READ, Mode::Level), |_, _, shell| {
            on_input(shell);
            Ok(if shell.driver.done.is_some() { PostAction::Remove } else { PostAction::Continue })
        });
        if inserted.is_err() {
            log("no input source");
            return EXIT_FAILED;
        }
        begin(&mut shell, ask);
        return shell::run(event_loop, shell);
    }
}

/// The program on its own stdin and stdout.
pub fn run() -> i32 {
    let (Ok(input), Ok(output)) = (io::stdin().as_fd().try_clone_to_owned(), io::stdout().as_fd().try_clone_to_owned()) else {
        log("no standard streams");
        return EXIT_FAILED;
    };
    serve(input, output, |pinentry| shell::connect(pinentry, NAMESPACE))
}

/// Ends the run with `code` once this dispatch returns.
fn finish(shell: &mut Shell<Pinentry>, code: i32) {
    shell.driver.done = Some(code);
    shell.exit(code);
}

/// Stdin is readable: read what came and serve it; its end ends the run.
fn on_input(shell: &mut Shell<Pinentry>) {
    let driver = &mut shell.driver;
    let read = match driver.input.as_mut() {
        Some(input) => driver.lines.fill(input),
        None => Ok(0),
    };
    match read {
        Ok(0) | Err(_) => finish(shell, 0),
        Ok(_) => pump(shell),
    }
}

/// Serves the lines held, up to the next card or the end.
pub(super) fn pump(shell: &mut Shell<Pinentry>) {
    loop {
        if let Some(code) = shell.driver.done {
            return finish(shell, code);
        }
        if shell.driver.asking.is_some() {
            // A command waits for the card's answer, but for BYE: the card is cancelled, then served.
            if !shell.driver.lines.bye_next() {
                return;
            }
            let Shell { driver, field, .. } = shell;
            driver.send(ERR_CANCELLED);
            driver.end_ask(field);
            driver.unmap();
            shell.hide();
            continue;
        }
        let driver = &mut shell.driver;
        let Some(got) = driver.lines.next_line() else { return };
        let step = step_of(&mut driver.session, got);
        let Some(out) = driver.out.as_mut() else { return finish(shell, 0) };
        match reply(step, out) {
            Then::Serve => {}
            Then::Exit => return finish(shell, 0),
            Then::Card(ask) => begin(shell, ask),
        }
    }
}

/// A card is asked: set it up, arm its deadline, and show it (or update the one on screen) once
/// the turn is ours.
fn begin(shell: &mut Shell<Pinentry>, ask: CardAsk) {
    let Shell { driver, field, .. } = shell;
    driver.drop_grace();
    driver.prepare(ask, field);
    let timer = Timer::from_duration(driver.session.deadline());
    let inserted = driver.handle.as_ref().map(|h| {
        h.insert_source(timer, |_, _, shell: &mut Shell<Pinentry>| {
            on_deadline(shell);
            TimeoutAction::Drop
        })
    });
    match inserted {
        Some(Ok(token)) => driver.deadline = Some(token),
        // Without its deadline a card could wait forever: it is not shown.
        _ => {
            log("no deadline");
            driver.send(ERR_CANCELLED);
            let Shell { driver, field, .. } = shell;
            driver.end_ask(field);
            return;
        }
    }
    if shell.driver.may_show {
        if shell.shown() {
            shell.rearm();
            shell.redraw();
        } else {
            shell.show();
        }
    } else if shell.driver.waiting.is_none() {
        ask_for_turn(shell);
    }
}

/// The asked card's time is up.
fn on_deadline(shell: &mut Shell<Pinentry>) {
    let Shell { driver, field, .. } = shell;
    driver.deadline = None;
    if driver.asking.is_none() {
        return;
    }
    driver.send(ERR_TIMEOUT);
    driver.end_ask(field);
    driver.unmap();
    shell.hide();
}

/// An answered card's grace ended with no retry: it hides.
pub(super) fn on_grace(shell: &mut Shell<Pinentry>) {
    shell.driver.grace = None;
    if shell.driver.asking.is_none() {
        shell.driver.unmap();
        shell.hide();
    }
}

/// Asks for the card's turn; a turn that cannot be asked for does not keep the card from showing.
fn ask_for_turn(shell: &mut Shell<Pinentry>) {
    let Some(handle) = shell.driver.handle.clone() else { return };
    let ask = shell.driver.turn_asks;
    match runtime_from(|k| std::env::var_os(k)).map(|dir| ask_turn(&dir)) {
        Some(Ok(Ask::Now(turn))) => turn_came(shell, ask, Some(turn)),
        Some(Ok(Ask::Later(channel))) => {
            let inserted = handle.insert_source(channel, move |event, _, shell: &mut Shell<Pinentry>| match event {
                channel::Event::Msg(turn) => turn_came(shell, ask, Some(turn)),
                // The waiter failed without a turn (after a turn, its closing is stale).
                channel::Event::Closed => {
                    if shell.driver.turn_asks == ask {
                        log("no card turn");
                    }
                    turn_came(shell, ask, None);
                }
            });
            match inserted {
                Ok(token) => shell.driver.waiting = Some(token),
                Err(_) => {
                    log("no card turn");
                    turn_came(shell, ask, None);
                }
            }
        }
        _ => {
            log("no card turn");
            turn_came(shell, ask, None);
        }
    }
}

/// The turn of ask number `ask` came (None: it could not be had, the card shows anyway). A card
/// asked meanwhile shows now; with no card asked any more the turn goes at once.
fn turn_came(shell: &mut Shell<Pinentry>, ask: u64, turn: Option<Turn>) {
    let driver = &mut shell.driver;
    if driver.turn_asks != ask {
        return;
    }
    // This ask is answered: its channel's closing, which follows, is stale, and the channel leaves
    // the loop once this dispatch is over (not from inside its own callback).
    driver.turn_asks += 1;
    if let (Some(token), Some(handle)) = (driver.waiting.take(), &driver.handle) {
        let remover = handle.clone();
        handle.insert_idle(move |_| remover.remove(token));
    }
    if driver.asking.is_none() {
        return;
    }
    driver.turn = turn;
    driver.may_show = true;
    if !shell.shown() {
        shell.show();
    }
}
