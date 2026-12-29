//! The controller's actions run: configurations sent, lines logged, the try's answer and the accepted profiles.

use alpheus_base::log::write as log;
use alpheus_displays::control::action::DisplayAction;
use alpheus_displays::control::controller::Controller;
use alpheus_displays::control::event::Event;
use alpheus_displays::control::reply_to::ReplyTo;
use alpheus_displays::model::target::Target;
use std::collections::VecDeque;
use std::time::Instant;

/// Characters of a profile name in its log line.
const MAX_LOGGED_NAME: usize = 64;

/// Runs the controller's actions; `send` builds and sends one configuration (false: it could
/// not be built, answered as invalid at once). Returns the try's answer when one came; the
/// profiles the compositor accepted are pushed on `applied`.
pub(crate) fn execute(
    controller: &mut Controller,
    actions: Vec<DisplayAction>,
    now: Instant,
    send: &mut dyn FnMut(u64, &[Target]) -> bool,
    applied: &mut Vec<String>,
) -> Option<Result<(), &'static str>> {
    let mut answer = None;
    let mut queue: VecDeque<DisplayAction> = actions.into();
    while let Some(action) = queue.pop_front() {
        match action {
            DisplayAction::Send(generation, targets) => {
                if !send(generation, &targets) {
                    queue.extend(controller.on_event(Event::Invalid(generation), now));
                }
            }
            DisplayAction::Log(line) => log(line),
            DisplayAction::LogProfile(name) => log(&profile_line(&name)),
            DisplayAction::Reply(ReplyTo::Try, a) => answer = Some(a),
            DisplayAction::ProfileApplied(name) => applied.push(name),
        }
    }
    answer
}

/// `displays: profile "<name>" does not resolve`, the name (the user's own words) on one line.
fn profile_line(name: &str) -> String {
    let name: String = name.chars().take(MAX_LOGGED_NAME).map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("displays: profile \"{name}\" does not resolve")
}
