use super::*;
use alpheus_center::app::action::Tab;
use alpheus_center::app::keymap::Keymap;
use alpheus_center::app::{Overlay, Search};
use alpheus_center::config::Config;
use alpheus_center::theme::Theme;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn app(tab: Tab) -> App {
    App::with_tab(Config::default(), Theme::default(), Keymap::default(), tab, Instant::now())
}

fn esc() -> KeyEvent {
    KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
}

/// The terminal has no root to close (Esc goes back, `q` quits); the box has one: Esc with nothing
/// left to go back from closes it. Anything Esc would undo still gets it.
#[test]
fn escape_closes_the_box_only_at_the_root() {
    assert!(esc_closes(&app(Tab::Home), &esc(), false));
    assert!(!esc_closes(&app(Tab::Sound), &esc(), false), "Esc goes back to Home first");
    assert!(!esc_closes(&app(Tab::Home), &KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE), false), "q is the App's own");
    let mut a = app(Tab::Home);
    a.overlay = Overlay::Help;
    assert!(!esc_closes(&a, &esc(), false), "an open overlay takes the Esc");
    let mut a = app(Tab::Home);
    a.search = Search { text: "wifi".into(), editing: false };
    assert!(!esc_closes(&a, &esc(), false), "a search is cleared first");
    let mut a = app(Tab::Home);
    a.search = Search { text: String::new(), editing: true };
    assert!(!esc_closes(&a, &esc(), false), "a search being typed takes the Esc");
}

/// A held Esc: the press goes back to Home, its repeats must not then close the box.
#[test]
fn a_repeat_of_escape_never_closes_the_box() {
    let mut a = app(Tab::Sound);
    assert!(!esc_closes(&a, &esc(), false), "the press goes back first");
    a.on_key(esc(), Instant::now());
    assert_eq!(a.tab, Tab::Home);
    assert!(!esc_closes(&a, &esc(), true), "a repeat on Home leaves the box open");
    assert!(esc_closes(&a, &esc(), false), "a fresh press on Home closes it");
}

/// Hidden, the loop sleeps until something wakes it; it keeps its 100 ms turn when the box is
/// shown, and while a display trial counts down.
#[test]
fn a_hidden_loop_has_no_timer_unless_a_trial_counts_down() {
    assert_eq!(wait_for(false, false), Some(TURN));
    assert_eq!(wait_for(true, false), None);
    assert_eq!(wait_for(true, true), Some(TURN));
    assert_eq!(wait_for(false, true), Some(TURN));
}
