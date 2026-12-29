//! What the terminal front says of a turn: whether something took the window.

use crate::app::center::run::foreground::Foreground;
use crate::app::center::run::front::Front;
use crate::app::center::run::terminal::TerminalFront;
use crate::app::center::testing::ready_app;
use crate::state::tab::Tab;
use crate::ui;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

/// The command asked for is no command, so the front refuses it and runs nothing.
#[test]
fn a_turn_ends_on_what_took_the_window_and_goes_on_otherwise() {
    let mut app = ready_app();
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let mut front = TerminalFront { terminal: &mut terminal, hits: ui::hit_map::HitMap::default(), control: None };
    assert!(!front.tools(&mut app).unwrap(), "nothing was asked for");

    app.queue_foreground(Foreground { argv: Vec::new(), intro: None, tab: Tab::Network });
    assert!(front.tools(&mut app).unwrap());
    assert!(app.status.error.is_some(), "the refusal is said");
}
