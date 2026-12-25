//! The Diag tab's overview and the confirmation of a unit action, drawn.
//! The overview shows Session health, failed units,
//! loops, crashes, the boot line, the journal presets and the bug report button.
//!
//! `row::render` calls `render`, which draws the overview itself and hands the other views to
//! `journal.rs` and `report_views.rs`. The overview is a list of lines (`lines`), each with the item
//! it stands for, drawn with a scroll that keeps the focused row in view. `unit_confirm` is the box
//! that `overlays.rs` opens before a restart or a reset, and `hints` gives the keys of the shortcut bar (the keycaps row in the rail).
//!
//! Never:
//! - change the state or run a tool: everything here reads the `App`;
//! - let outside text reach a cell as it is: every string that came from a tool, a unit file or the
//!   user's config passes `cell` (or `cell_mid`) first, whatever the parser already did, so nothing
//!   a unit can name reaches the terminal as an escape sequence.
//!
//! See: docs/features/control-center.md.

mod lines;
mod overview;

use super::home::local_time::LocalTime;
use super::journal;
use super::report_views;
use crate::app::center::App;
use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::diagnostics::view::View;
use crate::app::center::tabs::diagnostics::{middle_cut, unit_question_cut};
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::diagnostics::query::scope::Scope;
use crate::input::keymap::Keymap;
use crate::state::intent::action::Action;
use crate::ui::draw::{centered, put, truncate};
use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use crate::ui::overlays::frame;
use crate::ui::render::Chrome;
use crate::views::diagnostics::overview::overview;
use alpheus_common::text::clean_line;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// The months' short names, for a crash's time.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// The unit column of a row, in cells.
const UNIT_W: usize = 30;

/// How a piece of text is coloured: `tone_color` turns it into the theme's colour.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Fg,
    Muted,
    Ok,
    Err,
    Warn,
}

/// A piece of text in one tone.
struct Seg(String, Tone);

/// What a line of the overview is.
enum Kind {
    Plain,
    /// A section heading, with an optional summary at the right.
    Heading(Option<(String, Tone)>),
    /// Preset chips: the row's item (when it has one) and the label.
    Chips(Vec<(Option<usize>, String)>),
    /// The bug report button.
    Button,
}

/// One line of the overview: what it is, its pieces and the item it stands for (if focusable).
struct Ln {
    kind: Kind,
    segs: Vec<Seg>,
    item: Option<usize>,
}

/// The focusable row of a diagnostics item, if the overview lists it.
type Idx<'a> = &'a dyn Fn(DiagItem) -> Option<usize>;

/// The keys the shortcut bar (the keycaps row in the rail) offers on this tab, by the view that is open.
pub(crate) fn hints(pairs: &mut Vec<(String, &'static str)>, app: &App, km: &Keymap) {
    match &app.diag.view {
        View::Journal(j) => journal::hints(pairs, j),
        View::Report(_) => report_views::report_hints(pairs, app, km),
        View::Boot(_) => report_views::boot_hints(pairs),
        View::Overview => {
            pairs.push((km.label(Action::Activate), "Open"));
            if app.unit_keys_apply() {
                pairs.push((km.label(Action::UnitRestart), "Restart"));
                pairs.push((km.label(Action::UnitReset), "Clear"));
            }
            pairs.push((km.label(Action::Refresh), "Refresh"));
        }
    }
}

/// Outside text, made safe for a cell and cut to `max` characters.
fn cell(s: &str, max: usize) -> String {
    clean_line(s, max)
}

/// Like `cell`, but a name too long is cut in the middle: the end of a unit name tells two apart.
fn cell_mid(s: &str, max: usize) -> String {
    middle_cut(&clean_line(s, 256), max)
}

/// "Nov 20 14:02" for a time in microseconds since the epoch. In the tests the zone is UTC, so a
/// snapshot does not depend on the machine it was taken on.
pub fn crash_time(us: u64) -> String {
    let secs = libc::time_t::try_from(us / 1_000_000).unwrap_or(0);
    // SAFETY: gmtime_r and localtime_r write only into the zeroed `tm` owned here.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let ok = if cfg!(test) { libc::gmtime_r(&secs, &mut tm) } else { libc::localtime_r(&secs, &mut tm) };
        if ok.is_null() {
            return "?".into();
        }
        tm
    };
    let month = MONTHS[usize::try_from(tm.tm_mon).unwrap_or(0) % 12];
    format!("{month} {:>2} {:02}:{:02}", tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// Draws the view that is open: the overview, the journal, or the boot or bug report. `now` is the
/// time the journal compares entries against.
pub fn render(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap, chrome: Chrome, now: Option<LocalTime>) {
    match &app.diag.view {
        View::Overview => overview(buf, body, app, hits, chrome),
        View::Journal(_) => journal::render(buf, body, app, hits, chrome, now),
        View::Boot(_) | View::Report(_) => report_views::render(buf, body, app, hits, chrome),
    }
}

/// Greedy word wrap of `text` in `width` cells (a word longer than a line is cut).
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let word = truncate(word, width);
        match out.last_mut() {
            Some(last) if last.chars().count() + 1 + word.chars().count() <= width => {
                last.push(' ');
                last.push_str(&word);
            }
            _ => out.push(word),
        }
    }
    out
}

/// "Restart mnt-data.mount (system)? …", with Cancel focused first.
#[expect(clippy::too_many_arguments, reason = "a ratatui draw: the buffer, the place, the state and the hit map")]
pub fn unit_confirm(
    buf: &mut Buffer,
    area: Rect,
    app: &App,
    scope: Scope,
    unit: &str,
    action: UnitAction,
    yes_focused: bool,
    hits: &mut HitMap,
) {
    let th = &app.theme;
    let width = 60.min(area.width);
    let room = usize::from(width.saturating_sub(4));
    let text = wrap(&unit_question_cut(scope, unit, action, room.max(8)), room);
    let r = centered(area, width, (text.len() as u16 + 4).min(area.height));
    let inner = frame(buf, r, " Confirmation ", app, hits);
    for (n, line) in text.iter().enumerate() {
        put(buf, inner, inner.x + 1, inner.y + n as u16, line, Style::default().fg(th.fg).bg(th.surface).add_modifier(Modifier::BOLD));
    }
    let y = inner.y + inner.height.saturating_sub(1);
    let on = th.filled();
    let off = Style::default().fg(th.fg).bg(th.surface);
    let mut x = inner.x + 1;
    let w = put(buf, inner, x, y, "[ Cancel ]", if yes_focused { off } else { on });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmNo);
    x = x.saturating_add(w + 2);
    let w = put(buf, inner, x, y, "[ Confirm ]", if yes_focused { on } else { off });
    hits.push(Rect::new(x, y, w, 1), Target::ConfirmYes);
}
