//! The charge limit's acting connection against a PRIVATE dbus-daemon started by the test, its
//! socket in a temporary directory: never the session bus, never the system bus. A peer stands in
//! for UPower and answers `EnableChargeThreshold`.
//! `nix develop -c cargo test -p alpheus-daemon --test charge_private_bus -- --ignored`

mod common;

use alpheus_daemon::sources::dbus::charge_act::{ChargeAct, DbusChargeAct};
use alpheus_daemon::sources::dbus::tap::Wake;
use common::{Peer, PrivateBus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BAT0: &str = "/org/freedesktop/UPower/devices/battery_BAT0";
const BAT1: &str = "/org/freedesktop/UPower/devices/battery_BAT1";

/// (path, argument, auto-start flag) of a call.
type Call = (String, bool, bool);

/// A UPower that records (path, argument, auto-start flag) of each call and answers it, or refuses.
fn serve(peer: Peer, refuse: bool) -> (Arc<Mutex<Vec<Call>>>, Arc<AtomicBool>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let (c, s) = (calls.clone(), stop.clone());
    std::thread::spawn(move || {
        while !s.load(Ordering::SeqCst) {
            let _ = peer.channel.read_write(Some(Duration::from_millis(50)));
            while let Some(m) = peer.channel.pop_message() {
                if m.member().is_some_and(|n| &*n == "EnableChargeThreshold") {
                    c.lock().unwrap().push((m.path().unwrap().to_string(), m.read1::<bool>().unwrap(), m.get_auto_start()));
                    let reply = if refuse {
                        m.error(&dbus::strings::ErrorName::new("org.freedesktop.DBus.Error.AccessDenied").unwrap(), c"no")
                    } else {
                        m.method_return()
                    };
                    let _ = peer.channel.send(reply);
                    peer.channel.flush();
                }
            }
        }
    });
    (calls, stop)
}

fn answered(act: &mut Arc<DbusChargeAct>) -> std::io::Result<()> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(r) = act.answer() {
            return r;
        }
        assert!(Instant::now() < until, "no answer within 5 s");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "dbus-daemon (nix develop)"]
fn every_battery_gets_the_call_and_the_connection_closes_after_the_answers() {
    let b = PrivateBus::start("charge-act");
    let upower = Peer::connect(&b);
    let owner = upower.name.clone();
    let (calls, stop) = serve(upower, false);
    let mut act = Arc::new(DbusChargeAct::at(&b.address));
    assert_eq!(act.wake_fd(), None, "no connection at rest");
    act.send(&owner, &[BAT0.to_string(), BAT1.to_string()], true).unwrap();
    assert!(act.wake_fd().is_some(), "the fd is polled while a call is in flight");
    assert!(answered(&mut act).is_ok());
    assert_eq!(act.wake_fd(), None, "closed after the answers");
    let mut got = calls.lock().unwrap().clone();
    got.sort();
    assert_eq!(got, [(BAT0.to_string(), true, false), (BAT1.to_string(), true, false)], "each battery, the value, auto-start off");
    stop.store(true, Ordering::SeqCst);
}

#[test]
#[ignore = "dbus-daemon (nix develop)"]
fn a_refusal_is_an_error_and_a_call_to_nobody_is_one_too() {
    let b = PrivateBus::start("charge-refused");
    let upower = Peer::connect(&b);
    let owner = upower.name.clone();
    let (_, stop) = serve(upower, true);
    let mut act = Arc::new(DbusChargeAct::at(&b.address));
    act.send(&owner, &[BAT0.to_string()], false).unwrap();
    assert_eq!(answered(&mut act).unwrap_err().to_string(), "refused", "a fixed word, never the bus's text");
    assert_eq!(act.wake_fd(), None);
    // A unique name nobody owns: the bus answers an error, never starting anything.
    act.send(":1.9999", &[BAT0.to_string()], true).unwrap();
    assert!(answered(&mut act).is_err());
    act.send(&owner, &[BAT0.to_string()], false).unwrap();
    act.close();
    assert_eq!(act.wake_fd(), None, "closed on demand, the call in flight dropped");
    stop.store(true, Ordering::SeqCst);
}
