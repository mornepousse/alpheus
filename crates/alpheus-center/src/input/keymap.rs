//! The key table: which key press is which `Action`.
//!
//! `Chord` is one key with its modifiers, written and read as text ("ctrl+p", "shift+tab", "f1").
//! `Keymap` holds, for each `Action`, the chords bound to it: the standard conventions (Ctrl+P,
//! F1, Esc, the arrows) plus `d`, `h`, `t`, `n` for left, down, up and right (Dvorak navigation,
//! off by default; `[keys] dvorak_nav = true` turns it on). `[keys]` in config.toml overrides any
//! of them by action name. `app/center/input/keys.rs` asks `lookup` what a key press means; the help box and the shortcut
//! hints (the classic bar and the rail's keycaps, both through `shortcut_pairs`) ask for the labels.
//!
//! Never:
//! - read a file or a config itself: it is handed a `KeysConfig`;
//! - leave one chord on two actions: an override takes its keys from every other action.
//!
//! See: docs/features/control-center.md ("The default keymap").

use crate::config::center::keys::KeysConfig;
use crate::input::chord::Chord;
use crate::state::intent::action::Action;
use ratatui::crossterm::event::KeyEvent;

/// The chords bound to each action.
#[derive(Debug, Clone, PartialEq)]
pub struct Keymap {
    /// In Action::ALL order (used by the help screen).
    bindings: Vec<(Action, Vec<Chord>)>,
}

/// The keys an action has when config.toml says nothing, as text `Chord::parse` reads. The
/// Dvorak keys are added only when `dvorak` is set. A tab key is its digit (`tab::digit`), none
/// for a tab past the tenth.
fn default_keys(a: Action, dvorak: bool) -> Vec<&'static str> {
    let mut v = match a {
        Action::Quit => vec!["q"],
        Action::Back => vec!["esc"],
        Action::Help => vec!["f1", "?"],
        Action::Palette => vec!["ctrl+p"],
        Action::Search => vec!["/", "ctrl+f"],
        Action::NextTab => vec!["tab"],
        Action::PrevTab => vec!["shift+tab"],
        Action::GoTab(t) => crate::state::tab_spec::digit(t.index()).into_iter().collect(),
        Action::Left => vec!["left"],
        Action::Right => vec!["right"],
        Action::Up => vec!["up"],
        Action::Down => vec!["down"],
        Action::PageUp => vec!["pageup"],
        Action::PageDown => vec!["pagedown"],
        Action::Home => vec!["home"],
        Action::End => vec!["end"],
        Action::Toggle => vec!["space"],
        Action::Activate => vec!["enter"],
        Action::Decrease => vec!["-"],
        Action::Increase => vec!["+"],
        Action::UnitRestart => vec!["r"],
        Action::UnitReset => vec!["c"],
        Action::Refresh => vec!["f5"],
        Action::Mute => vec!["m"],
        Action::MoveUp => vec!["shift+up"],
        Action::MoveDown => vec!["shift+down"],
    };
    if dvorak {
        match a {
            Action::Left => v.push("d"),
            Action::Down => v.push("h"),
            Action::Up => v.push("t"),
            Action::Right => v.push("n"),
            _ => {}
        }
    }
    v
}

impl Default for Keymap {
    fn default() -> Self {
        Keymap::defaults(KeysConfig::default().dvorak_nav)
    }
}

impl Keymap {
    /// The default table. The keys are written in this file, so `expect` cannot fail while the
    /// tests that build `Keymap::default()` pass.
    pub fn defaults(dvorak_nav: bool) -> Keymap {
        let bindings = Action::ALL
            .into_iter()
            .map(|a| {
                let chords = default_keys(a, dvorak_nav).into_iter().map(|k| Chord::parse(k).expect("valid default key")).collect();
                (a, chords)
            })
            .collect();
        Keymap { bindings }
    }

    /// Defaults + overrides; an overridden key is removed from other actions.
    pub fn from_config(cfg: &KeysConfig) -> Result<Keymap, String> {
        let mut km = Keymap::defaults(cfg.dvorak_nav);
        for (name, keys) in &cfg.bindings {
            let action = Action::from_name(name).ok_or_else(|| format!("unknown action: {name}"))?;
            let chords = keys.iter().map(|k| Chord::parse(k)).collect::<Result<Vec<_>, _>>()?;
            km.set(action, chords);
        }
        Ok(km)
    }

    /// Binds `action` to exactly `chords` and takes those chords away from every other action.
    fn set(&mut self, action: Action, chords: Vec<Chord>) {
        for (a, cs) in &mut self.bindings {
            if *a == action {
                *cs = chords.clone();
            } else {
                cs.retain(|c| !chords.contains(c));
            }
        }
    }

    /// The action a key press is bound to, if any.
    pub fn lookup(&self, e: &KeyEvent) -> Option<Action> {
        let c = Chord::from_event(e);
        for (action, chords) in &self.bindings {
            if chords.contains(&c) {
                return Some(*action);
            }
        }
        None
    }

    /// The chords bound to `a` (none when the user unbound it).
    pub fn keys(&self, a: Action) -> &[Chord] {
        for (action, chords) in &self.bindings {
            if *action == a {
                return chords.as_slice();
            }
        }
        &[]
    }

    /// First key of the action (shortcut bar), empty if none.
    pub fn label(&self, a: Action) -> String {
        match self.keys(a).first() {
            Some(chord) => chord.label(),
            None => String::new(),
        }
    }

    /// Every action with its chords, in `Action::ALL` order.
    pub fn all(&self) -> &[(Action, Vec<Chord>)] {
        &self.bindings
    }
}
