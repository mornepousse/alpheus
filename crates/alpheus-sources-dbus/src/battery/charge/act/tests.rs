use super::*;
use crate::session::taps::wake::Wake;

const OWNER: &str = ":1.42";
const BAT0: &str = "/org/freedesktop/UPower/devices/battery_BAT0";

#[test]
fn message_shape() {
    for enable in [true, false] {
        let m = message(OWNER, BAT0, enable).expect("a valid call");
        assert_eq!(&*m.destination().unwrap(), OWNER);
        assert_eq!(&*m.path().unwrap(), BAT0);
        assert_eq!(&*m.interface().unwrap(), "org.freedesktop.UPower.Device");
        assert_eq!(&*m.member().unwrap(), "EnableChargeThreshold");
        assert_eq!(m.iter_init().signature().to_string(), "b");
        assert_eq!(m.read1::<bool>().unwrap(), enable);
        assert!(!m.get_auto_start(), "no call starts UPower");
    }
}

#[test]
fn an_invalid_path_or_destination_builds_nothing() {
    assert!(message(OWNER, "not a path", true).is_none());
    assert!(message(OWNER, "", true).is_none());
    assert!(message("", BAT0, true).is_none());
    assert!(message("no-dot", BAT0, true).is_none());
}

#[test]
fn a_new_connection_is_closed_and_wakes_nothing() {
    let act = DbusChargeAct::new();
    assert_eq!(act.wake_fd(), None);
    let mut act = Arc::new(act);
    assert!(act.answer().is_none());
    act.close();
    assert_eq!(act.wake_fd(), None);
}

#[test]
fn an_invalid_path_is_an_error_and_leaves_the_connection_closed() {
    let mut act = Arc::new(DbusChargeAct::new());
    // No bus is reachable from a test: the message is refused before any connection is made.
    assert!(act.send(OWNER, &["bad path".to_string()], true).is_err());
    assert_eq!(act.wake_fd(), None);
    assert!(act.answer().is_none());
}
