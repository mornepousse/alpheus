//! Which searches the query history keeps: the tabs that keep any, and the rule on one activation.

use super::valid;
use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::state::activation::Activation;
use crate::state::origin::Origin;

/// The five tabs whose searches are kept; the other modes (script, calculator, clipboard, Tools,
/// processes) keep none, so Ctrl+R has nothing to recall there.
pub fn tab_keeps(mode: Mode) -> bool {
    matches!(mode, Mode::All | Mode::Apps | Mode::Windows | Mode::Commands | Mode::Files)
}

/// Whether the search that ended in `activation` is kept: only a plain search of the app launcher
/// (`origin` Apps), in one of the five tabs, not entered through a prefix (`by_prefix`, or `prefixed`:
/// `?`, `:`, `$`, `"`), not empty, not starting with a space, at most `QUERY_MAX` bytes; and not an
/// activation that runs typed text (`Shell`), answers a script (`Choose`), a clipboard row, a Tools
/// row, nor a calculator row (`source`, not the activation: the calculator and a symbol both copy).
pub fn keeps(
    query: &str,
    mode: Mode,
    by_prefix: bool,
    origin: Origin,
    source: Option<Source>,
    activation: &Activation,
    prefixed: bool,
) -> bool {
    origin == Origin::Apps
        && tab_keeps(mode)
        && !by_prefix
        && !prefixed
        && !query.starts_with(' ')
        && valid(query)
        && !matches!(
            activation,
            Activation::Shell { .. }
                | Activation::Choose { .. }
                | Activation::Clip { .. }
                | Activation::ClipToNotes { .. }
                // The label is the user's own words.
                | Activation::Timer { .. }
                | Activation::Tool(_)
        )
        && source != Some(Source::Calc)
}
