//! `Order`, what a machine asks the daemon to do.

use alpheus_vocab::media::control::Control;

/// What a machine asks the daemon to do. The machines only order: the glue runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// Spawn `argv` through the executor; `what` is a fixed word, so it can be logged.
    Run { argv: Vec<String>, what: &'static str },
    /// The power-saving bubble at this battery percent, given only while the notification server
    /// holds the name, and telling only what the `Run` orders before it got to start.
    Saving { percent: u8 },
    /// Switch Shield on (`true`) or off through its own command (`shield_switch`); its notice and
    /// its hook are Shield's, there is no bubble of ours.
    Shield(bool),
    /// `Pause` or `Play` to the one player of this unique name (smart audio). The name is never logged.
    Player { unique: String, control: Control },
}
