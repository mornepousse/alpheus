//! The notification bubbles' layout: each shown notification as a boxed set of rows, where it sits in
//! the stack, and what a click on it does; and how the settings of the control center reach the center
//! (`reconfigure`, `apps`).
//!
//! Never:
//! - talk to Wayland or a bus, start a thread or run a command;
//! - read the clock: the time a bubble shows is passed in (`now`, local minutes since 1970);
//! - panic (a guardrail, `the_notification_server_has_no_panicking_path`, covers this file).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("The bubbles move to the focused output only when the stack changes").

use crate::features::media::truncate_title;
use crate::features::notify::{Center, Entry, Rule, Shown, Timeouts};
use alpheus_bar::actions::{Action, substitute};
use alpheus_bar::grid::{Grid, Style, text_width};
use alpheus_bar::list::{self, Boxed};
use alpheus_base::clock::{DAY_MINUTES, SHORT_MONTHS, civil_from_days};
use alpheus_common::launcher_ipc::CenterAsk;
use alpheus_common::wire::settings::MAX_APPS;
use alpheus_config::config::{NOTIFY_RULE_APP_MAX, NotificationsConfig};
use std::time::Instant;

/// Logical px between two bubbles, and between the bar and the first one.
pub const GAP: u32 = 6;
/// Body lines a bubble shows at most.
pub const BODY_LINES: usize = 3;
/// The action a left click on a bubble (or Enter in the panel) runs.
pub const DEFAULT_ACTION: &str = "default";

/// One bubble: its notification (id and revision: a late click on a replaced one does nothing) and
/// its rows, padded like the popups' (`list::padded`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleBox {
    pub id: u32,
    pub revision: u32,
    pub boxed: Boxed,
    pub critical: bool,
}

/// When a notification came (`at`, local minutes since 1970, `clock::local_minutes`), seen at
/// `now`: "14:02" on the same day, else the short date, "Oct 8".
pub fn clock(at: u32, now: u32) -> String {
    if at / DAY_MINUTES != now / DAY_MINUTES {
        let (_, month, day) = civil_from_days(i64::from(at / DAY_MINUTES));
        // `clamp(1, 12)` keeps the index inside the table of twelve names, whatever the date.
        return format!("{} {day}", SHORT_MONTHS[usize::from(month.clamp(1, 12)) - 1]);
    }
    let minute = at % DAY_MINUTES;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// The body as a bubble shows it: split on `\n`, blank lines dropped, at most `BODY_LINES`, each cut
/// to `width` cells (cluster-aware); the last one shown ends with "…" when lines were left out.
pub fn body_lines(body: &str, width: u16) -> Vec<String> {
    let lines: Vec<&str> = body.split('\n').map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let mut out: Vec<String> = lines.iter().take(BODY_LINES).map(|l| truncate_title(l, width)).collect();
    // More lines than fit: the last one shown ends with "…". The condition is a chain: every line
    // must hold, and `let (Some(last), Some(line))` names the last shown line and its source text.
    if lines.len() > BODY_LINES
        && let (Some(last), Some(line)) = (out.last_mut(), lines.get(BODY_LINES - 1))
        && !last.ends_with('…')
    {
        let cut = truncate_title(line, width.saturating_sub(1));
        *last = if cut.ends_with('…') { cut } else { format!("{cut}…") };
    }
    out
}

/// One bubble's rows, `width` cells of content, its time as seen at `now` (`clock`).
fn bubble(shown: &Shown, width: u16, now: u32) -> BubbleBox {
    let e = shown.entry;
    let mut rows = Vec::with_capacity(2 + BODY_LINES);
    let mut header = Grid::empty(width);
    let glyph = if shown.critical { Style::URGENT } else { Style::ACCENT };
    let x = header.write(0, width, &e.glyph.to_string(), glyph);
    let x = header.write(x, width, " ", Style::NORMAL);
    // The app name stops one cell before the time: a long one is cut, the time always shows.
    let time = clock(e.at, now);
    let time_width = text_width(&time);
    let app_end = width.saturating_sub(time_width + 1);
    header.write(x, app_end, &truncate_title(&e.app, app_end.saturating_sub(x)), Style::NORMAL);
    header.write(width.saturating_sub(time_width), width, &time, Style::MUTED);
    rows.push(header);
    if !e.summary.trim().is_empty() {
        let mut g = Grid::empty(width);
        g.write(0, width, &truncate_title(&e.summary, width), Style::BOLD);
        rows.push(g);
    }
    for line in body_lines(&e.body, width) {
        let mut g = Grid::empty(width);
        g.write(0, width, &line, Style::NORMAL);
        rows.push(g);
    }
    BubbleBox { id: e.id, revision: e.revision, boxed: list::padded(&rows), critical: shown.critical }
}

/// The stack as drawn, top to bottom, in the order given (`Center::bubbles`), the times as seen at
/// `now` (local minutes since 1970).
pub fn stack(shown: &[Shown], width: u16, now: u32) -> Vec<BubbleBox> {
    shown.iter().map(|s| bubble(s, width, now)).collect()
}

/// Each bubble's (top, height) in logical px, top to bottom, `gap` px apart.
pub fn spans(heights: &[u32], gap: u32) -> Vec<(u32, u32)> {
    let mut top = 0u32;
    heights
        .iter()
        .map(|&h| {
            let span = (top, h);
            top = top.saturating_add(h).saturating_add(gap);
            span
        })
        .collect()
}

/// The surface's logical height: the last bubble's bottom.
pub fn total_height(spans: &[(u32, u32)]) -> u32 {
    match spans.last() {
        Some(&(top, h)) => top.saturating_add(h),
        None => 0,
    }
}

/// The bubble under a pointer `y` logical px from the surface's top; None in a gap or past the last.
pub fn hit(spans: &[(u32, u32)], y: f64) -> Option<usize> {
    if !y.is_finite() || y < 0.0 {
        return None;
    }
    spans.iter().position(|&(top, h)| y >= f64::from(top) && y < f64::from(top) + f64::from(h))
}

/// A logical size as the `i32` Wayland takes; one too large for it stops at the largest.
fn px(v: u32) -> i32 {
    i32::try_from(v).unwrap_or(i32::MAX)
}

/// The input region: one rect per bubble, `width` logical px wide, (x, y, w, h); the gaps
/// are left out, so a click between two bubbles reaches the window under them.
pub fn input_rects(spans: &[(u32, u32)], width: u32) -> Vec<(i32, i32, i32, i32)> {
    spans.iter().map(|&(top, h)| (0, px(top), px(width), px(h))).collect()
}

/// What a left click on a bubble does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// `ActionInvoked("default")`, then closed (dismissed) unless the notification is resident.
    Invoke { resident: bool },
    /// No `default` action: the click only dismisses.
    Dismiss,
    /// Replaced, expired or closed since it was drawn: a late click does nothing.
    Stale,
}

/// Notification `id`, live (shown, waiting or hidden by do-not-disturb; transient ones included) or
/// in the history.
pub fn find(center: &Center, id: u32) -> Option<&Entry> {
    center.entry(id)
}

impl Activation {
    /// Whether the click ran the `default` action (what a feature that answers it, as the portal's
    /// bubble does, must wait for: a late or action-less click answers nothing).
    pub fn invokes(self) -> bool {
        matches!(self, Activation::Invoke { .. })
    }
}

/// The left click's rule for the bubble drawn as (`entry`'s id, `revision`).
pub fn activation(entry: Option<&Entry>, revision: u32) -> Activation {
    match entry {
        Some(e) if e.live && e.revision == revision => {
            if e.actions.iter().any(|a| a.key == DEFAULT_ACTION) {
                Activation::Invoke { resident: e.resident }
            } else {
                Activation::Dismiss
            }
        }
        _ => Activation::Stale,
    }
}

/// Whether the stack moves to the focused output: only when what it shows changed (a bubble never
/// jumps under the pointer because the focus followed the mouse), and only to an output known by
/// name that is not the one it is on.
pub fn moves(stack_changed: bool, focused: Option<&str>, on: Option<&str>) -> bool {
    stack_changed && focused.is_some() && focused != on
}

/// The scale a new bubbles surface starts at: its output's (`target`, the focused one) when known;
/// on the compositor's choice of output, 1, never a guess from another output: the compositor's
/// `preferred_buffer_scale` (or the surface entering its output) corrects it before the first frame
/// that matters. Never below 1.
pub fn start_scale(target: Option<i32>) -> i32 {
    target.unwrap_or(1).max(1)
}

/// Whether the output that went (`gone`) holds the bubbles placed on `on`. None (the compositor's
/// choice) is never held here: the compositor's own `closed` takes them down.
pub fn holds<T: PartialEq>(on: Option<&T>, gone: &T) -> bool {
    on == Some(gone)
}

/// The failed units notice's tag.
pub const FAILED_TAG: &str = "failed";
/// The battery alerts' tag: a critical alert replaces the low one.
pub const BATTERY_TAG: &str = "battery";

/// Each tag and the tab its notice opens.
const TAB_OF_TAG: [(&str, &str); 2] = [(FAILED_TAG, "diagnostics"), (BATTERY_TAG, "power")];

/// What a left click on notice (`id`, `revision`) opens: its tab, when the click runs the notice's
/// `default` action and the notice is one of the table's (the failed units' and the battery's). It
/// asks the path a module's left click takes: `open_tab` is `[actions] open_tab` (the command with
/// `{tab}` replaced when set, else the managed window). Read before the click is applied: invoking
/// a notice closes it, and its tag with it.
pub fn click_action(center: &Center, id: u32, revision: u32, open_tab: &[String]) -> Option<Action> {
    if !activation(center.entry(id), revision).invokes() {
        return None;
    }
    let tag = center.tag(id)?;
    let tab = TAB_OF_TAG.iter().find(|(t, _)| *t == tag).map(|(_, tab)| *tab)?;
    Some(if open_tab.is_empty() {
        Action::Center(CenterAsk { tab: Some(tab.to_string()), then: None })
    } else {
        Action::Run(open_tab.iter().map(|a| substitute(a, &[("{tab}", tab)])).collect())
    })
}

/// What the control center's settings do to a running center: a change reaches the next bubble, the
/// stack and the history at once, and what is on screen keeps the time it was given. These log
/// nothing (a rule names an app).
impl Center {
    /// Takes `cfg`'s timeouts, count, history and rules as they stand now. The history is trimmed
    /// at once (the newest stay) and the bubbles pushed out by a smaller count, or let in by a
    /// larger one, are timed again from `now`.
    pub fn reconfigure(&mut self, cfg: &NotificationsConfig, now: Instant) {
        self.timeouts = Timeouts::of(cfg);
        self.max_visible = usize::from(cfg.max_visible);
        self.history = usize::from(cfg.history);
        self.rules = cfg.rules.iter().map(Rule::of).collect();
        self.trim();
        self.arm(now);
    }

    /// The apps of the history, newest first, each once whatever its case, at most `MAX_APPS`: the
    /// names the rules' picker offers, each in the form the rule matcher compares (the app name, or
    /// the desktop entry of a sender that gave none), so a picked name matches the app's next
    /// notification. A name a rule could not hold (too long, empty) is left out.
    pub fn apps(&self) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for s in self.slots.iter().filter(|s| s.kept) {
            let name = if s.named { s.entry.app.trim() } else { s.entry.identity.trim() };
            if name.is_empty() || name.len() > NOTIFY_RULE_APP_MAX {
                continue;
            }
            let lower = name.to_lowercase();
            if seen.contains(&lower) {
                continue;
            }
            seen.push(lower);
            out.push(name.to_string());
            if out.len() == MAX_APPS {
                break;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the bubbles' layout: the rows, the stack, the hit map, the click rule and the
    //! output rules. No Wayland and no bus: each test passes the time it wants.
    use super::*;
    use crate::features::notify::{Action, CloseReason, Effect, Incoming, Urgency};
    use alpheus_bar::grid::text_width;
    use alpheus_config::config::NotificationsConfig;
    use std::time::Instant;

    /// A live notification as `Center` keeps it (fictional apps and texts), at 14:02.
    fn entry(id: u32, app: &str, summary: &str, body: &str) -> Entry {
        Entry {
            id,
            revision: 1,
            identity: app.to_lowercase(),
            app: app.to_string(),
            glyph: 'M',
            summary: summary.to_string(),
            body: body.to_string(),
            actions: Vec::new(),
            urgency: Urgency::Normal,
            at: 14 * 60 + 2,
            live: true,
            read: false,
            resident: false,
        }
    }

    /// 14:30 on day 0 (1970-01-01): the entries' own day.
    const NOW: u32 = 14 * 60 + 30;

    fn shown(e: &Entry) -> Shown<'_> {
        Shown { entry: e, critical: false }
    }

    fn texts(b: &Boxed) -> Vec<String> {
        b.rows.iter().map(|g| g.text().trim_end().to_string()).collect()
    }

    #[test]
    fn a_bubble_shows_the_glyph_the_app_and_the_time_then_the_summary_in_bold() {
        let e = entry(7, "Mailer", "Weekly report ready", "");
        let s = stack(&[shown(&e)], 40, NOW);
        assert_eq!(s.len(), 1);
        let b = &s[0];
        assert_eq!((b.id, b.revision, b.critical), (7, 1, false));
        assert_eq!(b.boxed.cells(), (42, 2), "padded: one blank cell each side; the header and the summary, no body row");
        let t = texts(&b.boxed);
        // Pad, glyph, space, "Mailer" (cells 3 to 8), then blanks up to the time at cells 36 to 40.
        assert_eq!(t[0], format!(" M Mailer{}14:02", " ".repeat(27)));
        assert_eq!(t[1], " Weekly report ready");
        assert_eq!(&b.boxed.rows[0].styles()[1..2], "a", "the glyph in the accent");
        assert_eq!(&b.boxed.rows[0].styles()[3..9], "......", "the app name plain");
        assert_eq!(&b.boxed.rows[0].styles()[36..41], "mmmmm", "the time muted, right-aligned");
        assert_eq!(&b.boxed.rows[1].styles()[1..20], "N".repeat(19), "the summary in bold");
        assert_eq!(b.boxed.rows[0].cells()[41].ch, ' ', "the right pad cell is never written over");
    }

    /// Past midnight, an entry from the day before shows its date: "Oct 8", or "Oct 18" one cell
    /// wider, the app name cut before it; the same day, its time.
    #[test]
    fn an_entry_from_another_day_shows_its_date() {
        use alpheus_base::clock::days_from_civil;
        let day = |y, m, d| u32::try_from(days_from_civil(y, m, d)).unwrap() * DAY_MINUTES;
        let late = day(2026, 10, 8) + 23 * 60 + 59;
        assert_eq!(clock(late, late), "23:59", "the same day");
        assert_eq!(clock(late - 1, late), "23:58");
        assert_eq!(clock(late, day(2026, 10, 9) + 1), "Oct 8", "two minutes later, past midnight");
        assert_eq!(clock(day(2026, 10, 18) + 600, day(2027, 1, 2)), "Oct 18");
        let mut e = entry(1, &"x".repeat(80), "Old", "");
        e.at = day(2026, 10, 18) + 600;
        let t = texts(&stack(&[shown(&e)], 24, day(2026, 10, 19))[0].boxed);
        assert!(t[0].ends_with(" Oct 18"), "right-aligned, a cell before it: {}", t[0]);
        assert!(t[0].contains('…'), "{}", t[0]);
    }

    #[test]
    fn the_body_keeps_its_newlines_up_to_three_lines() {
        let e = entry(1, "Chat", "Lina", "First line\n\nSecond line\r\nThird line\nFourth line");
        let t = texts(&stack(&[shown(&e)], 40, NOW)[0].boxed);
        assert_eq!(&t[1..], [" Lina", " First line", " Second line", " Third line…"], "blank lines dropped; the cut marked");
        assert_eq!(body_lines("one\ntwo\nthree", 40), ["one", "two", "three"], "exactly three: nothing marked");
        assert!(body_lines("", 40).is_empty() && body_lines("\n \n", 40).is_empty(), "no body: no row");
        let e = entry(2, "Chat", "", "Only a body");
        assert_eq!(&texts(&stack(&[shown(&e)], 40, NOW)[0].boxed)[1..], [" Only a body"], "an empty summary takes no row");
    }

    #[test]
    fn long_and_wide_text_is_cut_to_the_bubble_width() {
        let long = "x".repeat(80);
        let wide = "日本語の通知のとても長い件名です日本語の通知のとても長い件名です";
        let e = entry(1, &long, wide, &format!("{long}\n{wide}"));
        let b = &stack(&[shown(&e)], 24, NOW)[0];
        assert_eq!(b.boxed.cells(), (26, 4));
        for g in &b.boxed.rows {
            assert_eq!(g.width(), 26);
            assert_eq!((g.cells()[0].ch, g.cells()[25].ch), (' ', ' '), "the pad cells stay blank");
        }
        let t = texts(&b.boxed);
        assert!(t[0].ends_with("14:02"), "the time survives a long app name: {}", t[0]);
        assert!(t[0].contains('…'), "{}", t[0]);
        for row in &t[1..] {
            assert!(row.ends_with('…'), "cut: {row}");
            assert!(text_width(row.trim()) <= 24, "{row}: {} cells", text_width(row.trim()));
        }
    }

    #[test]
    fn a_critical_bubble_is_flagged_and_its_glyph_urgent() {
        let (a, b) = (entry(1, "Mailer", "One", ""), entry(2, "Monitor", "Disk almost full", ""));
        let s = stack(&[Shown { entry: &b, critical: true }, shown(&a)], 40, NOW);
        assert_eq!(s.iter().map(|x| (x.id, x.critical)).collect::<Vec<_>>(), [(2, true), (1, false)], "the order given: newest first");
        assert_eq!(&s[0].boxed.rows[0].styles()[1..2], "u");
        assert_eq!(&s[1].boxed.rows[0].styles()[1..2], "a");
    }

    #[test]
    fn spans_leave_a_gap_and_hit_skips_it() {
        let s = spans(&[50, 70, 40], GAP);
        assert_eq!(s, [(0, 50), (56, 70), (132, 40)]);
        assert_eq!(total_height(&s), 172);
        assert_eq!(hit(&s, 0.0), Some(0));
        assert_eq!(hit(&s, 49.9), Some(0));
        assert_eq!(hit(&s, 50.0), None, "the gap");
        assert_eq!(hit(&s, 55.9), None);
        assert_eq!(hit(&s, 56.0), Some(1));
        assert_eq!(hit(&s, 171.9), Some(2));
        assert_eq!(hit(&s, 172.0), None, "past the last");
        assert_eq!(hit(&s, -1.0), None);
        assert_eq!(hit(&s, f64::NAN), None);
        assert_eq!(input_rects(&s, 300), [(0, 0, 300, 50), (0, 56, 300, 70), (0, 132, 300, 40)], "one rect per bubble, never the gaps");
        assert!(spans(&[], GAP).is_empty());
        assert_eq!(total_height(&[]), 0);
    }

    #[test]
    fn a_left_click_invokes_the_default_action_dismisses_or_is_stale() {
        let mut e = entry(3, "Mailer", "Report", "");
        assert_eq!(activation(Some(&e), 1), Activation::Dismiss, "no default action: it only dismisses");
        assert!(!activation(Some(&e), 1).invokes() && !activation(Some(&e), 2).invokes(), "only an Invoke answers the application");
        assert!(!activation(None, 1).invokes());
        e.actions =
            vec![Action { key: "later".into(), label: "Later".into() }, Action { key: DEFAULT_ACTION.into(), label: "Open".into() }];
        assert_eq!(activation(Some(&e), 1), Activation::Invoke { resident: false });
        assert!(activation(Some(&e), 1).invokes());
        e.resident = true;
        assert_eq!(activation(Some(&e), 1), Activation::Invoke { resident: true });
        assert_eq!(activation(Some(&e), 2), Activation::Stale, "replaced since it was drawn");
        e.live = false;
        assert_eq!(activation(Some(&e), 1), Activation::Stale, "expired or closed meanwhile");
        assert_eq!(activation(None, 1), Activation::Stale);
    }

    /// The focused output changing while bubbles are shown.
    #[test]
    fn the_stack_moves_to_the_focused_output_only_when_it_changes() {
        assert!(!moves(false, Some("HEADLESS-1"), Some("HEADLESS-2")), "focus alone: they stay put");
        assert!(moves(true, Some("HEADLESS-1"), Some("HEADLESS-2")), "the stack changed: to the focused output");
        assert!(!moves(true, Some("HEADLESS-2"), Some("HEADLESS-2")));
        assert!(!moves(true, None, Some("HEADLESS-2")), "no known focus: where they are");
        assert!(moves(true, Some("HEADLESS-1"), None), "from the compositor's choice to a known focus");
    }

    /// With no known output (the compositor chooses), a new surface starts at scale 1,
    /// whatever the outputs' scales; on a known output, at that output's.
    #[test]
    fn a_surface_on_an_unknown_output_starts_at_scale_1() {
        assert_eq!(start_scale(None), 1);
        assert_eq!(start_scale(Some(2)), 2);
        assert_eq!(start_scale(Some(0)), 1, "never below 1");
    }

    /// An output unplugged. Only the one the bubbles were placed on takes them down;
    /// placed by the compositor (no output asked), they wait for its `closed`.
    #[test]
    fn only_the_output_holding_the_bubbles_takes_them_down() {
        assert!(holds(Some(&"HEADLESS-2"), &"HEADLESS-2"));
        assert!(!holds(Some(&"HEADLESS-2"), &"HEADLESS-1"), "another output going changes nothing");
        assert!(!holds(None, &"HEADLESS-1"), "the compositor's choice: its own closed tells");
    }

    fn incoming(summary: &str, urgency: Urgency) -> Incoming {
        Incoming {
            app_name: "Monitor".into(),
            replaces_id: 0,
            summary: summary.into(),
            body: String::new(),
            actions: Vec::new(),
            urgency,
            expire_ms: -1,
            desktop_entry: None,
            category: None,
            transient: false,
            resident: false,
            tag: None,
        }
    }

    /// 4 visible and 6 waiting; dismissing the top one shows the next waiting one
    /// (`Center::bubbles` is the newest `max_visible` live ones), and `find` reaches both.
    #[test]
    fn four_shown_six_waiting_and_a_dismissal_shows_the_next() {
        let cfg = NotificationsConfig::default();
        let mut c = Center::new(&cfg, false);
        let now = Instant::now();
        let ids: Vec<u32> = (0..10).map(|n| c.notify(incoming(&format!("Alert {n}"), Urgency::Critical), now, 600)).collect();
        let shown = |c: &Center| stack(&c.bubbles(), cfg.width, NOW).iter().map(|b| b.id).collect::<Vec<_>>();
        assert_eq!(shown(&c), [ids[9], ids[8], ids[7], ids[6]], "max_visible, newest on top");
        assert_eq!(find(&c, ids[2]).map(|e| e.id), Some(ids[2]), "a waiting one is found too");
        assert_eq!(c.close(ids[9], CloseReason::Dismissed, now), [Effect::Closed(ids[9], CloseReason::Dismissed)]);
        assert_eq!(shown(&c), [ids[8], ids[7], ids[6], ids[5]], "the next waiting one shows");
        assert_eq!(activation(find(&c, ids[9]), 1), Activation::Stale, "the dismissed one: a late click does nothing");
    }
}
