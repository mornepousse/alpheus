//! The effects carried out on the loop: the card shown or hidden, its turn, its deadline, the idle exit.

use std::time::Instant;

use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::shell::Shell;
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::channel;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};

use super::{App, Token};
use crate::card::before::IDLE;
use crate::card::effect::Effect;
use crate::card::keyring::Keyring;
use crate::card::wire::Wire;
use crate::log::log;
use crate::prompt::answer::Answer;
use crate::prompt::input::In;

/// Applies the effects the steps left, in order, with the whole shell at hand.
pub(super) fn settle<W: Wire + 'static>(shell: &mut Shell<App<W>>) {
    while !shell.driver.effects.is_empty() {
        let effects = std::mem::take(&mut shell.driver.effects);
        for effect in effects {
            match effect {
                Effect::Show | Effect::Update => card(shell),
                Effect::Hide => {
                    shell.field.reset();
                    shell.field.clear_notice();
                    shell.driver.unmap();
                    shell.hide();
                }
                Effect::Arm(at) => arm_deadline(shell, at),
                Effect::Disarm => shell.driver.remove(Token::Deadline),
                Effect::Idle => arm_idle(shell, Instant::now() + IDLE),
                Effect::Busy => shell.driver.remove(Token::Idle),
            }
        }
    }
}

/// A prompt asks: the card shows it (or the card on screen is updated) once the turn is ours.
pub(super) fn card<W: Wire + 'static>(shell: &mut Shell<App<W>>) {
    let Shell { driver, field, .. } = shell;
    if driver.asking().is_none() {
        return;
    }
    driver.remove(Token::Grace);
    driver.prepare(field);
    driver.wanted = true;
    if driver.may_show {
        if shell.shown() {
            shell.rearm();
            shell.redraw();
        } else {
            shell.show();
        }
    } else if driver.waiting.is_none() {
        ask_for_turn(shell);
    }
}

fn arm_deadline<W: Wire + 'static>(shell: &mut Shell<App<W>>, at: Instant) {
    let driver = &mut shell.driver;
    driver.remove(Token::Deadline);
    let inserted = driver.handle.as_ref().map(|h| {
        h.insert_source(Timer::from_deadline(at), |_, _, shell: &mut Shell<App<W>>| {
            shell.driver.deadline = None;
            if shell.driver.asking().is_some() {
                give_up(shell, In::TimedOut);
            }
            TimeoutAction::Drop
        })
    });
    match inserted {
        Some(Ok(token)) => driver.deadline = Some(token),
        // Without its deadline a card could wait forever: it is answered "no" and hidden at once.
        _ => {
            log("no deadline");
            give_up(shell, In::Answered(Answer::Cancelled));
        }
    }
}

/// The asked card ends without an answer (`input`: the deadline or a cancel): "no" goes to the
/// caller, the field is wiped, and the card hides and lets go of its turn.
fn give_up<W: Wire + 'static>(shell: &mut Shell<App<W>>, input: In) {
    shell.driver.answer(input, None);
    shell.field.reset();
    shell.field.clear_notice();
    shell.driver.unmap();
    shell.hide();
}

pub(super) fn arm_idle<W: Wire + 'static>(shell: &mut Shell<App<W>>, at: Instant) {
    let driver = &mut shell.driver;
    driver.remove(Token::Idle);
    let inserted = driver.handle.as_ref().map(|h| {
        h.insert_source(Timer::from_deadline(at), |_, _, shell: &mut Shell<App<W>>| {
            shell.driver.idle = None;
            // A call that came with the timer is served first: it cancels the exit.
            if let Some(keyring) = shell.driver.keyring.as_mut() {
                keyring.drain(&mut shell.driver.effects);
            }
            settle(shell);
            if shell.driver.idle.is_none() && shell.driver.keyring.as_ref().is_some_and(Keyring::idle) {
                shell.exit(0);
            }
            TimeoutAction::Drop
        })
    });
    match inserted {
        Some(Ok(token)) => driver.idle = Some(token),
        _ => {
            log("no idle timer");
            shell.exit(0);
        }
    }
}

/// Asks for the card's turn; a turn that cannot be asked for does not keep the card from showing.
fn ask_for_turn<W: Wire + 'static>(shell: &mut Shell<App<W>>) {
    let Some(handle) = shell.driver.handle.clone() else { return };
    let ask = shell.driver.turn_asks;
    match runtime_from(|k| std::env::var_os(k)).map(|dir| ask_turn(&dir)) {
        Some(Ok(Ask::Now(turn))) => turn_came(shell, ask, Some(turn)),
        Some(Ok(Ask::Later(channel))) => {
            let inserted = handle.insert_source(channel, move |event, _, shell: &mut Shell<App<W>>| match event {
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

/// The turn of waiter number `ask` came (None: it could not be had, the card shows anyway). With
/// no card wanted any more, the turn goes at once.
fn turn_came<W: Wire + 'static>(shell: &mut Shell<App<W>>, ask: u64, turn: Option<Turn>) {
    let driver = &mut shell.driver;
    if driver.turn_asks != ask {
        return;
    }
    driver.turn_asks += 1;
    // The waiter has answered: its channel leaves the loop once this dispatch is over (not from
    // inside its own callback).
    if let (Some(token), Some(handle)) = (driver.waiting.take(), &driver.handle) {
        let remover = handle.clone();
        handle.insert_idle(move |_| remover.remove(token));
    }
    if !driver.wanted {
        return;
    }
    driver.turn = turn;
    driver.may_show = true;
    if !shell.shown() {
        shell.show();
    }
}
