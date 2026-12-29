//! Vpn's detail: the picks, the lines, the keys, the presses and the drawing of the profile list.

use super::listed::Listed;
use super::pick::Pick;
use super::{ACTIVATED, ACTIVATING, DEACTIVATING, Vpn, WIREGUARD};
use crate::layout::draw::text_row;
use crate::layout::line::Line;
use crate::panel::quick::{FAILED_TAG, RUNNING_TAG, moved, nav};
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_sources::network::vpn::vpn_kind::VpnKind;
use alpheus_surface::keys::key::Key;
use std::time::Instant;

/// `More…`: `vpn_more` as given, else the managed window on the connection editor; then the panel
/// closes. Nothing when it is empty.
fn run_more(config: &QuickConfig) -> QuickAction {
    crate::panel::more::vpn(config).action("vpn more")
}

impl Vpn {
    /// The picks in order: the profiles listed, then `More…` when shown.
    fn picks(&self, config: &QuickConfig) -> Vec<Pick> {
        let mut v: Vec<Pick> = self.listed().into_iter().map(|p| Pick::Profile(p.uuid)).collect();
        if crate::panel::more::vpn(config).shown() {
            v.push(Pick::More);
        }
        v
    }

    /// Before each use: no profile left (or NetworkManager gone), the detail closes; the selection
    /// back on a pick that exists, the first one when it has no neighbour to move to.
    pub fn fit(&mut self, config: &QuickConfig) {
        if !self.shows() {
            if !self.awaiting {
                self.close_detail();
            }
            return;
        }
        if !self.open {
            return;
        }
        let picks = self.picks(config);
        if !picks.contains(&self.pick) {
            self.pick = picks.into_iter().next().unwrap_or_default();
        }
    }

    /// The detail's lines: its header, a separator, the profiles, and `More…` after a separator when
    /// configured.
    pub fn lines(&self, config: &QuickConfig) -> Vec<Line> {
        let mut v = vec![Line::VpnHeader, Line::Separator];
        v.extend((0..self.listed().len()).map(Line::VpnProfile));
        if crate::panel::more::vpn(config).shown() {
            v.push(Line::Separator);
            v.push(Line::VpnMore);
        }
        v
    }

    /// Whether `line` is the selected one (`listed` is `listed()`, which the caller already has).
    pub fn is_selected(&self, line: Line, listed: &[Listed]) -> bool {
        match (line, &self.pick) {
            (Line::VpnProfile(i), Pick::Profile(u)) => listed.get(i).is_some_and(|p| p.uuid == *u),
            (Line::VpnMore, Pick::More) => true,
            _ => false,
        }
    }

    /// Keys in the detail: ↑ ↓ Home End over the profiles and `More…` (never wrapping), Enter acts,
    /// Escape or ← go back to the rows.
    pub fn key(&mut self, config: &QuickConfig, k: Key, now: Instant) -> QuickAction {
        let picks = self.picks(config);
        let at = picks.iter().position(|p| *p == self.pick);
        match k {
            Key::Escape | Key::Left => {
                self.close_detail();
                return QuickAction::Redraw;
            }
            Key::Enter => {
                return match self.pick.clone() {
                    Pick::More => run_more(config),
                    Pick::Profile(uuid) => self.enter(&uuid, now),
                    Pick::None => QuickAction::Nothing,
                };
            }
            _ => {}
        }
        let Some(to) = nav(k, at, picks.len()) else { return QuickAction::Nothing };
        match picks.into_iter().nth(to) {
            Some(pick) => moved(&mut self.pick, pick),
            None => QuickAction::Nothing,
        }
    }

    /// A press on a detail line (the left button only): a profile is chosen and entered; `More…`
    /// runs; the header goes back.
    pub fn press(&mut self, config: &QuickConfig, line: Line, b: Button, now: Instant) -> QuickAction {
        if b != Button::Left {
            return QuickAction::Nothing;
        }
        match line {
            Line::VpnHeader => {
                self.close_detail();
                QuickAction::Redraw
            }
            Line::VpnProfile(i) => {
                let Some(p) = self.listed().into_iter().nth(i) else { return QuickAction::Nothing };
                let before = self.pick.clone();
                self.pick = Pick::Profile(p.uuid.clone());
                let a = self.enter(&p.uuid, now);
                if a == QuickAction::Nothing && self.pick != before { QuickAction::Redraw } else { a }
            }
            Line::VpnMore => {
                self.pick = Pick::More;
                run_more(config)
            }
            _ => QuickAction::Nothing,
        }
    }

    /// The tag after a profile's name: `…` (muted) during its attempt or while NetworkManager
    /// activates or deactivates it, `failed` (warn) for `FAILED_SHOWN` after, else nothing.
    fn tag(&self, p: &Listed) -> (&'static str, Style) {
        if self.attempt.as_ref().is_some_and(|a| a.uuid == p.uuid) || matches!(p.state, Some(ACTIVATING | DEACTIVATING)) {
            (RUNNING_TAG, Style::MUTED)
        } else if self.failed.as_ref().is_some_and(|(u, _)| *u == p.uuid) {
            (FAILED_TAG, Style::WARN)
        } else {
            ("", Style::NORMAL)
        }
    }

    /// One detail line into `g` (`WIDTH + 2` wide, a pad cell each side).
    pub fn draw(&self, g: &mut Grid, line: Line, listed: &[Listed], selected: bool) {
        match line {
            Line::VpnHeader => text_row(g, None, "‹ VPN", if self.awaiting { "…" } else { "" }, Style::NORMAL, false),
            Line::VpnMore => text_row(g, Some(' '), "More…", "", Style::NORMAL, selected),
            Line::VpnProfile(i) => {
                if let Some(p) = listed.get(i) {
                    let (tag, style) = self.tag(p);
                    profile_row(g, p, tag, style, selected);
                }
            }
            _ => {}
        }
    }
}

/// "● ⛨ VPN-Test-1  …": ● on an activated profile in the accent, the glyph of its
/// kind and its name cut to fit, then the tag. The tag column is the widest tag's, `failed`, ending
/// one cell before the row's end whatever the name; the name keeps one blank cell before it.
fn profile_row(g: &mut Grid, p: &Listed, tag: &str, tag_style: Style, selected: bool) {
    let end = g.width();
    let room = [RUNNING_TAG, FAILED_TAG].into_iter().map(text_width).max().unwrap_or(0);
    let glyph = if p.kind == VpnKind::WireGuard { WIREGUARD } else { alpheus_bar::layout::segments::glyphs::VPN };
    // The mark and its space (3 cells with the pad), the gap, the tag column, the last cell.
    let cells = end.saturating_sub(3 + 1 + room + 1);
    let text = truncate(&format!("{glyph} {}", p.label), cells);
    let mark = if p.state == Some(ACTIVATED) { '●' } else { ' ' };
    text_row(g, Some(mark), &text, "", Style::NORMAL, selected);
    if !tag.is_empty() {
        g.write(end.saturating_sub(room + 1), end, tag, if selected { Style::SELECTED } else { tag_style });
    }
}
