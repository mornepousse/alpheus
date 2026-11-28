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
    assert!(esc_closes(&app(Tab::Home), &esc()));
    assert!(!esc_closes(&app(Tab::Sound), &esc()), "Esc goes back to Home first");
    assert!(!esc_closes(&app(Tab::Home), &KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)), "q is the App's own");
    let mut a = app(Tab::Home);
    a.overlay = Overlay::Help;
    assert!(!esc_closes(&a, &esc()), "an open overlay takes the Esc");
    let mut a = app(Tab::Home);
    a.search = Search { text: "wifi".into(), editing: false };
    assert!(!esc_closes(&a, &esc()), "a search is cleared first");
    let mut a = app(Tab::Home);
    a.search = Search { text: String::new(), editing: true };
    assert!(!esc_closes(&a, &esc()), "a search being typed takes the Esc");
}

fn now() -> Instant {
    Instant::now()
}

#[test]
fn a_switch_request_goes_to_the_tab_and_keeps_the_box() {
    use alpheus_center::diagnostics::query::Preset;
    let mut a = app(Tab::Home);
    assert!(apply(&mut a, Answer::Switch(Tab::Sound, None), now()));
    assert_eq!(a.tab, Tab::Sound);
    assert!(!a.should_quit);
    // With a preset: the Diag tab opens it, as the start does.
    let mut b = app(Tab::Home);
    assert!(apply(&mut b, Answer::Switch(Tab::Diagnostics, Some(Preset::Usb)), now()));
    assert_eq!(b.tab, Tab::Diagnostics);
    let mut c = app(Tab::Diagnostics);
    open_preset(&mut c, Preset::Usb);
    assert_eq!(b.diag.view, c.diag.view, "the same view the start opens");
}

#[test]
fn a_close_request_quits() {
    let mut a = app(Tab::Sound);
    assert!(!apply(&mut a, Answer::Close, now()));
    assert!(a.should_quit);
}
