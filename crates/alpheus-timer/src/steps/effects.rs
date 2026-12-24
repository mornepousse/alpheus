//! `Effects`, what an end does besides its log line, and the sound it starts.

use alpheus_common::exec::executor::Executor;

/// What an end does besides writing the log line: whether to notify and whether to play the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    pub notify: bool,
    pub sound: bool,
}

/// What an end does, given whether the notification server is `serving` (it owns its D-Bus name),
/// whether do-not-disturb is on, and the `sound` command from `[timer]`.
///
/// The notice goes to the server whenever it is serving, even under do-not-disturb: the server
/// applies do-not-disturb itself, with no bubble but the history and the bell still keep the
/// notice. The sound plays only if a command is set and do-not-disturb is off. See
/// docs/decisions.md, "Under do-not-disturb the end goes to the history only".
pub fn effects(serving: bool, dnd: bool, sound: &[String]) -> Effects {
    Effects { notify: serving, sound: !dnd && !sound.is_empty() }
}

/// Starts the end's sound as given: the program and its arguments, never through a shell, and
/// never waited for. Returns the log line of a failure, or None when it started (or no command is
/// set). The line never holds the command itself, which may name the user.
pub fn spawn_sound(exec: &dyn Executor, argv: &[String]) -> Option<String> {
    // The first word is the program, the rest its arguments; an empty list means no sound is set.
    let (program, args) = argv.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn(program, &args) {
        Ok(()) => None,
        Err(e) => Some(format!("timer: sound could not start ({})", alpheus_base::log::exec_word(&e))),
    }
}
