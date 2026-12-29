//! Tests of the rows a configuration gives.

use crate::power::{
    menu::Power,
    power_entry::PowerEntry,
    power_row::{USER_GLYPH, rows},
    tests::support::{all_four_commands_set, entries, row_texts, user, with_rows},
};
use alpheus_bar::launch::session;
use alpheus_bar::launch::session::{LOCK, LOGOUT, REBOOT, Session};
use alpheus_bar::layout::icons::POWER;
use alpheus_bar::layout::segments::any_power_rows as any_rows;
use alpheus_config::{bar::bar_config::BarConfig, panels::quick_config::QuickConfig};

/// No `[power]`: the same rows as without the section, built from `session::configured`.
#[test]
fn power_defaults_change_nothing() {
    let c = BarConfig::default();
    let p = Power::new(&c).unwrap();
    let want: Vec<PowerEntry> = session::configured(&c.quick).into_iter().map(PowerEntry::Session).collect();
    assert_eq!(entries(&p), want);
    for (r, s) in p.rows.iter().zip(session::configured(&c.quick)) {
        assert_eq!((r.glyph, r.label.as_str(), r.asks, r.countdown), (s.glyph(), s.prompt(), s.asks(), 0));
    }
    assert_eq!(p.describe(), "lock reboot poweroff");
}

/// `builtins = false` hides the four fixed rows, whatever `[quick]` sets; with no user row
/// there is no menu.
#[test]
fn builtins_false_hides_the_four_rows() {
    let mut c = all_four_commands_set();
    c.power.builtins = false;
    assert_eq!(Power::new(&c), None, "no row: no menu");
    assert!(!any_rows(&c));
    c.power.entry = vec![user("quit", false)];
    let p = Power::new(&c).unwrap();
    assert_eq!(entries(&p), [PowerEntry::User(0)]);
    assert!(any_rows(&c));
    assert_eq!(p.describe(), "entry 1");
}

/// The user rows come after the fixed ones, in file order, with their glyph (`•` without an
/// icon) and label; the question shows on the row that asks.
#[test]
fn user_rows_follow_the_fixed_ones_in_file_order() {
    let mut second = user("Hold", true);
    second.icon = Some("x".into());
    let c = with_rows(vec![user("Quit", false), second]);
    let p = Power::new(&c).unwrap();
    assert_eq!(
        entries(&p),
        [
            PowerEntry::Session(Session::Lock),
            PowerEntry::Session(Session::Reboot),
            PowerEntry::Session(Session::Poweroff),
            PowerEntry::User(0),
            PowerEntry::User(1)
        ]
    );
    assert_eq!(row_texts(&p.render())[3..], [format!(" {USER_GLYPH} Quit"), " x Hold".to_string()]);
    assert_eq!(p.describe(), "lock reboot poweroff entry 1 entry 2", "never a name");
    assert_eq!((p.rows[3].asks, p.rows[4].asks), (false, true));
    assert_eq!(PowerEntry::User(1).command(&c), Some(&alpheus_common::exec::argv::Argv::fixed(&["fake-Hold"])));
    assert_eq!(PowerEntry::User(2).command(&c), None, "past the entries: nothing to run");
    assert_eq!(PowerEntry::Session(Session::Lock).command(&c), c.quick.lock.as_ref());
    assert_eq!((PowerEntry::User(1).word(), PowerEntry::Session(Session::Poweroff).word()), ("entry 2".into(), "power off".into()));
}

/// The global countdown goes to the rows that ask; a row's own overrides it, asking or not.
#[test]
fn countdowns_are_stored_per_row() {
    let mut own = user("Own", false);
    own.countdown = Some(7);
    let mut c = with_rows(vec![user("Plain", false), user("Asks", true), own]);
    c.power.countdown = 5;
    let got: Vec<u8> = rows(&c).iter().map(|r| r.countdown).collect();
    assert_eq!(got, [0, 5, 5, 0, 5, 7], "lock, reboot, power off, plain, asks, own");
}

/// One row per entry whose command is set, for every combination, in the order Lock, Log out,
/// Reboot, Power off; with all four empty there is no menu.
#[test]
fn the_rows_follow_the_commands_in_order_and_none_means_no_menu() {
    let d = Power::new(&BarConfig::default()).expect("lock, reboot, power off by default");
    assert_eq!(entries(&d), [Session::Lock, Session::Reboot, Session::Poweroff].map(PowerEntry::Session), "logout is empty by default");
    assert_eq!(row_texts(&d.render()), [format!(" {LOCK} Lock"), format!(" {REBOOT} Reboot"), format!(" {POWER} Power off")]);
    assert_eq!(d.describe(), "lock reboot poweroff");
    assert_eq!(
        row_texts(&Power::new(&all_four_commands_set()).unwrap().render())[1],
        format!(" {LOGOUT} Log out"),
        "log out once set, second"
    );
    for mask in 0..16u8 {
        let set = |bit: u8| (mask & bit != 0).then(|| alpheus_common::exec::argv::Argv::fixed(&["fake"]));
        let quick = QuickConfig { lock: set(1), logout: set(2), reboot: set(4), poweroff: set(8), ..QuickConfig::default() };
        let c = BarConfig { quick, ..BarConfig::default() };
        let want: Vec<Session> = Session::ALL.into_iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, s)| s).collect();
        let Some(p) = Power::new(&c) else {
            assert_eq!(mask, 0, "only all four empty means no menu");
            continue;
        };
        assert_eq!(entries(&p), want.iter().copied().map(PowerEntry::Session).collect::<Vec<_>>(), "mask {mask:04b}");
        assert_eq!(any_rows(&c), mask != 0, "mask {mask:04b}");
        let b = p.render();
        assert_eq!(b.cells(), (p.width(), want.len() as u16), "mask {mask:04b}");
        for (row, s) in row_texts(&b).iter().zip(&want) {
            assert_eq!(*row, format!(" {} {}", s.glyph(), s.prompt()), "mask {mask:04b}");
        }
    }
}
