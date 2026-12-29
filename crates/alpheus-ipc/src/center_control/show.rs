//! `Show`, what the daemon asks a managed window, and its one-line wire form.

use crate::launcher_ipc::verbs::center::then::CenterThen;
use crate::launcher_ipc::verbs::center::{center_tab_ok, center_word_ok};

/// A request is a short line: anything longer is refused.
pub(super) const MAX_LINE: usize = 64;

/// What the daemon asks the managed `alpheus`: show this tab, and then a preset or a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub tab: String,
    pub then: Option<CenterThen>,
}

/// The wire form: `show <tab>[ preset=<p>| tool=<t>]\n`.
pub fn encode(s: &Show) -> String {
    match &s.then {
        None => format!("show {}\n", s.tab),
        Some(CenterThen::Preset(p)) => format!("show {} preset={p}\n", s.tab),
        Some(CenterThen::Tool(t)) => format!("show {} tool={t}\n", s.tab),
    }
}

/// The request a line says, or `None` for a long, empty or unknown one. Words are checked for
/// shape only (`center_word_ok`); the meaning is the receiver's.
pub fn decode(line: &str) -> Option<Show> {
    if line.len() > MAX_LINE {
        return None;
    }
    let line = line.strip_suffix('\n').unwrap_or(line);
    let mut words = line.split(' ');
    if words.next()? != "show" {
        return None;
    }
    let tab = words.next().filter(|t| center_tab_ok(t))?;
    let then = match words.next() {
        None => None,
        Some(w) => match (w.strip_prefix("preset="), w.strip_prefix("tool=")) {
            (Some(v), _) if center_word_ok(v) => Some(CenterThen::Preset(v.into())),
            (_, Some(v)) if center_word_ok(v) => Some(CenterThen::Tool(v.into())),
            _ => return None,
        },
    };
    words.next().is_none().then(|| Show { tab: tab.into(), then })
}
