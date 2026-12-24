//! The program around the driver: the arguments, the network read, the card's turn asked, the close timer.

use std::ffi::OsString;
use std::time::Duration;

use alpheus_card::log::log;
use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::shell::{self, EXIT_FAILED, Shell};
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_common::backends::network::valid_uuid;
use alpheus_common::exec::executor::Executor;
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::calloop::channel;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};

use super::Qr;
use crate::network::nm::{self, Read};

/// How long the card stays up when nobody closes it.
pub const CLOSE_AFTER: Duration = Duration::from_secs(120);
/// The layer namespace of the card and its scrims.
pub const NAMESPACE: &str = "alpheus-wifi-qr";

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
            let inserted = handle.insert_source(waiter, |event, (), shell: &mut Shell<Qr>| match event {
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
    let armed = handle.insert_source(timer, |_, (), shell: &mut Shell<Qr>| {
        let next = shell.driver.expired();
        shell.apply(next);
        TimeoutAction::Drop
    });
    if armed.is_err() {
        log("no timer");
    }
}
