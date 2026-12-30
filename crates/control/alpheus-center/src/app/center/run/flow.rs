//! `Flow`, whether the loop goes on, and one turn of it.

use crate::app::center::App;
use crate::app::center::run::front::Front;
use crate::app::center::run::terminal::{BufferedTerminal, TerminalFront};
use crate::app::center::run::{CLOSE_WAIT, close, should_exit};
use crate::app::center::run::{control, managed};
use crate::backends::displays::Displays;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::external::External;
use crate::ui;
use alpheus_common::process::shutdown::STOP_REQUESTED;
use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// The time a turn waits for input: the loop's only timer, so nothing wakes the process more often.
pub const TURN: Duration = Duration::from_millis(100);

/// The wait of a turn while the worker owes answers: `SLICES` of them make one `TURN`. Only then,
/// so the window at rest still wakes ten times a second, and the burst lasts as long as a read.
pub const SLICE: Duration = Duration::from_millis(10);
const SLICES: u32 = 10;

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// The app was closed (`close` ran): the loop returns.
    Done,
}

/// One turn of the loop: stop check (then `close`),
/// the app's requests to the worker, the draw, the quit check (then `close`), the external tools,
/// the wait for input, the worker's answers, `App::on_tick`.
pub fn turn(
    front: &mut impl Front,
    app: &mut App,
    stop: &AtomicBool,
    tx: &Sender<Request>,
    rx: &Receiver<Update>,
    displays: &dyn Displays,
) -> io::Result<Flow> {
    if should_exit(app, stop) {
        close(app, tx, rx, displays, CLOSE_WAIT);
        return Ok(Flow::Done);
    }
    for r in app.take_requests() {
        if tx.send(r).is_err() {
            return stopped(app, tx, rx, displays);
        }
    }
    front.draw(app)?;
    if app.should_quit {
        close(app, tx, rx, displays, CLOSE_WAIT);
        return Ok(Flow::Done);
    }
    if front.tools(app)? {
        return Ok(Flow::Continue);
    }
    if !wait_and_read(front, app, rx)? {
        return stopped(app, tx, rx, displays);
    }
    app.on_tick(Instant::now());
    Ok(Flow::Continue)
}

/// The wait of a turn, then the worker's answers. While the worker owes answers the `TURN` is
/// cut into `SLICE`s and ends at the first answer or input, so a read is drawn as it comes
/// rather than up to a `TURN` later; at rest it is one `TURN`. False when the worker
/// is gone.
fn wait_and_read(front: &mut impl Front, app: &mut App, rx: &Receiver<Update>) -> io::Result<bool> {
    for _ in 0..SLICES {
        let quick = app.awaits_answers();
        let input = front.wait(app, if quick { SLICE } else { TURN })?;
        let mut got = false;
        loop {
            match rx.try_recv() {
                Ok(u) => {
                    app.on_update(u, Instant::now());
                    got = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(false),
            }
        }
        if !quick || input || got || app.should_quit {
            break;
        }
    }
    Ok(true)
}

/// The worker is gone (it panicked): nothing asked of it would ever be done, so the app is closed
/// (a display trial is still reverted) and the loop ends on an error.
fn stopped(app: &mut App, tx: &Sender<Request>, rx: &Receiver<Update>, displays: &dyn Displays) -> io::Result<Flow> {
    close(app, tx, rx, displays, CLOSE_WAIT);
    Err(io::Error::other("the worker stopped"))
}

/// The loop: see the header. It returns when `turn` says `Done`; the `Cleanup` guard restores the
/// terminal after it.
pub(super) fn event_loop(
    terminal: &mut BufferedTerminal,
    mut app: App,
    tool: Option<External>,
    control: Option<control::Control>,
    tx: &Sender<Request>,
    rx: &Receiver<Update>,
    displays: &dyn Displays,
) -> io::Result<()> {
    let mut front = TerminalFront { terminal, hits: ui::hit_map::HitMap::default(), control };
    managed::run_loop(&mut front, &mut app, tool, &STOP_REQUESTED, tx, rx, displays)
    // (the Cleanup guard restores the terminal and kills the tools)
}
