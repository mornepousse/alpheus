//! What the daemon's reply means for the person: the output and the exit code.

use super::run::fail;
use super::too_old::too_old_for;
use crate::{EXIT_CANCELLED, EXIT_ERROR, EXIT_OK, EXIT_UNREACHABLE};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::scrub::wipe;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use std::io::Write;

/// The requests a plain `Done` answers (all but `--dmenu`, which waits for a choice, and the
/// displays snapshot, which answers its own reply).
fn answers_done(request: &Request) -> bool {
    matches!(
        request,
        Request::Toggle
            | Request::Close
            | Request::Dnd(_)
            | Request::DndOn(_)
            | Request::ClearNotifications
            | Request::FailedRefresh
            | Request::Osd(_)
            | Request::OsdShow(_)
            | Request::Custom(_)
            | Request::Bar(_)
            | Request::Quick(_)
            | Request::Popup(_)
            | Request::Center(_)
            | Request::Calc
            | Request::Windows
            | Request::Timer(_)
            | Request::Notes
            | Request::NotesAppend(_)
            | Request::Clipboard
            | Request::ClipboardClear
            | Request::Tools
            | Request::Binds
            | Request::Kill
            | Request::Power
            | Request::OutputsTry(_)
            | Request::OutputsKeep
            | Request::OutputsRevert
            | Request::Shield(_)
            | Request::Capture(_)
            | Request::Wallpaper(_)
    )
}

/// What the daemon's `reply` to `request` means for the person: the output and the exit code.
/// `positions` are the stdin positions of the lines sent, for `--index`.
pub(super) fn reply_to_exit(request: &Request, reply: Reply, positions: &[usize], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let mut print = |text: &str| if writeln!(stdout, "{text}").and_then(|()| stdout.flush()).is_ok() { EXIT_OK } else { EXIT_ERROR };
    match (request, reply) {
        (Request::Dmenu { flags, .. }, Reply::Chosen(mut line)) if !flags.index => {
            let code = print(&line);
            if flags.password {
                wipe(&mut line);
            }
            code
        }
        // fuzzel prints -1 for typed text that matched no line, and exits 0.
        (Request::Dmenu { flags, .. }, Reply::Index(None)) if flags.index => print("-1"),
        (Request::Dmenu { flags, .. }, Reply::Index(Some(i))) if flags.index => match positions.get(i) {
            Some(position) => print(&position.to_string()),
            None => fail(stderr, &format!("unexpected answer from alpheus-demon: line {i} of {}", positions.len())),
        },
        // The picker's Escape (Shield's) is dmenu's.
        (Request::Dmenu { .. } | Request::Shield(ShieldVerb::Allow), Reply::Cancelled) => EXIT_CANCELLED,
        (request, Reply::Done) if answers_done(request) => EXIT_OK,
        // `status` prints the daemon's text; an unreadable state is told first-line-first and exits 2.
        (Request::Shield(ShieldVerb::Status), Reply::Shield(text)) => {
            let code = print(&text);
            if code == EXIT_OK && text.lines().next() == Some("Shield: unknown") { EXIT_ERROR } else { code }
        }
        (_, Reply::Busy) => fail(stderr, "another menu is already open"),
        (_, Reply::Error(m)) => match too_old_for(request, &m) {
            Some(message) => {
                fail(stderr, &message);
                EXIT_UNREACHABLE
            }
            None => fail(stderr, &format!("alpheus-demon: {m}")),
        },
        // Never the chosen text itself: with --password, it is the secret.
        (_, Reply::Chosen(mut line)) => {
            wipe(&mut line);
            fail(stderr, "unexpected answer from alpheus-demon: a chosen line")
        }
        (_, other) => fail(stderr, &format!("unexpected answer from alpheus-demon: {other:?}")),
    }
}
