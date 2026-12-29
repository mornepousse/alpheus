//! Tests of the Power tab's items: the charge limit button follows the daemon's reading, and the
//! session buttons never depend on it.

use crate::app::center::tabs::power::items;
use crate::app::center::testing::ready_app;
use crate::backends::battery::testing::FakeBattery;
use crate::run::worker::domain::Domain;
use crate::run::worker::fetch::fetch;
use crate::run::worker::op::Op;
use crate::run::worker::perform::perform;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::command::Command;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::state::overlay::asked::Asked;
use alpheus_common::backends::error::BackendError;
use alpheus_common::wire::battery::BatteryBody;
use alpheus_common::wire::battery::info::BatteryInfo;
use std::sync::Arc;
use std::time::Instant;

fn info(can_one_shot: bool, one_shot: bool) -> BatteryBody {
    BatteryBody::On(BatteryInfo {
        limit: Some((75, 80)),
        one_shot,
        can_one_shot,
        health: Some(87),
        cycles: Some(277),
        on_mains: Some(true),
    })
}

fn session_buttons(a: &crate::app::center::App) -> Vec<Item> {
    items(&a.session, &Loadable::Ready(BatteryBody::Off))
}

#[test]
fn the_battery_section_follows_the_daemon() {
    let a = ready_app();
    let sessions = session_buttons(&a);
    assert!(sessions.len() >= 4, "the session's own buttons: {sessions:?}");
    let with = |reading: Loadable<BatteryBody>| items(&a.session, &reading);
    let first = |v: &[Item]| v.first().cloned();

    assert_eq!(with(Loadable::Ready(BatteryBody::Off)), sessions, "off: nothing added");
    assert_eq!(with(Loadable::Loading), sessions, "not read yet");
    assert_eq!(with(Loadable::Failed("the alpheus daemon is not running".into())), sessions, "no daemon: the error is drawn, no button");
    assert_eq!(with(Loadable::Ready(info(false, false))), sessions, "cannot be pressed now (off mains, no key)");

    let can = with(Loadable::Ready(info(true, false)));
    assert_eq!(first(&can), Some(Item::Button(Command::BatteryAsk(true))));
    assert_eq!(&can[1..], &sessions[..], "the session buttons follow, in order");
    let one_shot = with(Loadable::Ready(info(true, true)));
    assert_eq!(first(&one_shot), Some(Item::Button(Command::BatteryAsk(false))), "Keep the limit during the one-shot");
    assert_eq!(&one_shot[1..], &sessions[..]);
    assert_eq!(Command::BatteryAsk(true).label(), "Charge to 100 % until unplugged");
    assert_eq!(Command::BatteryAsk(false).label(), "Keep the limit");
}

#[test]
fn the_power_tab_reads_the_battery_when_shown_and_never_on_a_period() {
    use crate::state::tab::Tab;
    assert_eq!(Tab::Power.domains(), &[Domain::Battery]);
    assert_eq!(Tab::Power.refresh(), None);
    let mut a = ready_app();
    a.go_tab(Tab::Power, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Battery])]);
}

#[test]
fn an_update_fills_the_section_and_a_press_asks_the_daemon() {
    let mut a = ready_app();
    a.go_tab(crate::state::tab::Tab::Power, Instant::now());
    a.take_requests();
    a.on_update(Update::Battery(Ok(info(true, false))), Instant::now());
    assert_eq!(a.focused(), Some(Item::Button(Command::BatteryAsk(true))));
    a.run_command(Command::BatteryAsk(true), Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::BatteryAsk(true))]);
}

#[test]
fn a_refused_press_shows_the_daemons_words_and_reads_again() {
    let mut a = ready_app();
    let now = Instant::now();
    a.go_tab(crate::state::tab::Tab::Power, now);
    a.take_requests();
    a.on_update(Update::Battery(Ok(info(true, false))), now);
    a.run_command(Command::BatteryAsk(true), now);
    a.take_requests();
    // The laptop was unplugged after the tab drew the button (Review Focus 5): the daemon refused.
    a.on_update(Update::Done(Op::BatteryAsk(true), Err(BackendError::Daemon("not on mains".into()))), now);
    assert_eq!(a.status.error.as_deref(), Some("Battery: not on mains"));
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Battery])], "the tab reads again");
}

#[test]
fn the_worker_reads_and_asks_through_the_daemon_client() {
    let f = Arc::new(crate::exec::fake::FakeExecutor::new());
    let mut b = crate::backends::set::Backends::system_isolated(f, std::env::temp_dir().join("alpheus-power-no-flag"));
    let fake = Arc::new(FakeBattery::new(Ok(info(true, false))));
    b.battery = fake.clone();
    assert_eq!(fetch(&b, Domain::Battery), Update::Battery(Ok(info(true, false))));
    assert_eq!(perform(&b, &Op::BatteryAsk(true)), Ok(()));
    assert_eq!(perform(&b, &Op::BatteryAsk(false)), Ok(()));
    assert_eq!(*fake.asked.lock().unwrap(), vec![true, false]);
    *fake.body.lock().unwrap() = Err("the alpheus daemon is not running".into());
    assert_eq!(fetch(&b, Domain::Battery), Update::Battery(Err(BackendError::Daemon("the alpheus daemon is not running".into()))));
}

mod rows {
    use super::*;
    use crate::state::overlay::Overlay;
    use crate::state::overlay::confirm::Confirm;
    use alpheus_common::backends::power::action::PowerAction;
    use alpheus_common::backends::power::session_commands::SessionCommands;
    use alpheus_common::config::power_menu::PowerConfig;
    use alpheus_common::config::power_menu::entry::PowerEntryConfig;

    fn entry(name: &str, run: &[&str], confirm: bool) -> PowerEntryConfig {
        PowerEntryConfig {
            name: name.into(),
            icon: None,
            run: alpheus_common::exec::argv::Argv::new(run.iter().map(|s| s.to_string()).collect()).unwrap(),
            confirm,
            countdown: None,
        }
    }

    fn with_entries(builtins: bool) -> SessionCommands {
        let power = PowerConfig {
            builtins,
            entry: vec![entry("Example Backup", &["example-backup", "--now"], false), entry("Example Wipe", &["example-wipe"], true)],
            ..PowerConfig::default()
        };
        SessionCommands { power, ..crate::app::center::testing::full_session() }
    }

    fn row(i: usize, name: &str) -> Item {
        Item::Button(Command::PowerEntry(i, name.into()))
    }

    #[test]
    fn own_rows_follow_the_menu() {
        let none = Loadable::Ready(BatteryBody::Off);
        let all = items(&with_entries(true), &none);
        let fixed: Vec<Item> = PowerAction::ALL.iter().map(|p| Item::Button(Command::Power(*p))).collect();
        let tail = [row(0, "Example Backup"), row(1, "Example Wipe")];
        assert_eq!(all, [fixed, tail.to_vec()].concat(), "file order, after the fixed buttons");
        // `builtins = false` hides the menu's four rows.
        let own = items(&with_entries(false), &none);
        assert_eq!(own, tail.to_vec());
        assert_eq!(Command::PowerEntry(0, "Example Backup".into()).label(), "Example Backup");
    }

    #[test]
    fn a_confirming_row_asks_first() {
        let f = Arc::new(crate::exec::fake::FakeExecutor::new());
        f.ok("example-wipe", "");
        f.ok("example-backup --now", "");
        let mut b = crate::backends::set::Backends::system_isolated(f.clone(), std::env::temp_dir().join("alpheus-power-no-flag"));
        // The row's program is looked up before it starts: an executable of that name on a $PATH.
        let bin = alpheus_common::temp_path::TempPath::dir("center-power-bin");
        for program in ["example-wipe", "example-backup"] {
            std::fs::write(bin.join(program), "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(bin.join(program), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        }
        b.power = Arc::new(crate::backends::power::SessionPower::new(
            f.clone(),
            with_entries(true),
            std::env::temp_dir().join("alpheus-power-no-systemd"),
            vec![bin.to_path_buf()],
        ));
        let mut a = ready_app();
        a.session = with_entries(true);
        let now = Instant::now();
        a.run_command(Command::PowerEntry(1, "Example Wipe".into()), now);
        assert_eq!(a.overlay, Overlay::Confirm(Confirm { action: Asked::Row(1), yes_focused: false }));
        assert!(a.take_requests().is_empty(), "nothing is asked of the worker before Confirm");
        assert!(f.calls().is_empty());
        a.close_confirm(false);
        assert!(a.take_requests().is_empty() && f.calls().is_empty(), "Cancel sends nothing");
        a.run_command(Command::PowerEntry(1, "Example Wipe".into()), now);
        a.close_confirm(true);
        let reqs = a.take_requests();
        assert_eq!(reqs, vec![Request::Do(Op::PowerEntry(1))]);
        assert_eq!(perform(&b, &Op::PowerEntry(1)), Ok(()));
        assert_eq!(f.calls(), vec!["example-wipe"], "the exact argv, once");
        // A row that does not confirm runs at once.
        a.run_command(Command::PowerEntry(0, "Example Backup".into()), now);
        assert_eq!(a.overlay, Overlay::None);
        assert_eq!(a.take_requests(), vec![Request::Do(Op::PowerEntry(0))]);
        assert_eq!(perform(&b, &Op::PowerEntry(0)), Ok(()));
        assert_eq!(f.calls(), vec!["example-wipe", "example-backup --now"]);
        assert!(perform(&b, &Op::PowerEntry(7)).is_err(), "a row that is not there runs nothing");
    }
}
