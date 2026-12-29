//! `alpheus-pinentry` on the isolated headless sway (`tests/common`), driven by a fake gpg-agent on
//! pipes (`common/pinentry.rs`): the PIN typed reaches the agent escaped, a retry keeps one card, a
//! new PIN is asked twice, confirmations, cancel, timeout, and the end of the pipe. Never a real
//! gpg-agent, card or key; never the user's session.
//! `nice -n 19 nix develop -c cargo test -q -p alpheus-guard-tests --test pinentry_headless -- --include-ignored`

mod common;
#[path = "common/locker.rs"]
mod locker;
#[path = "common/pinentry.rs"]
mod pinentry;

use alpheus_card::screen::keys::ARM_DELAY;
use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::resolved::resolve_dir;
use common::{Ppm, Sway, process_alive, wtype};
use locker::{LOCK_RGB, Locker};
use pinentry::FakeAgent;
use std::fmt::Write as _;
use std::fs;
use std::time::{Duration, Instant};

const OUTPUT: &str = "HEADLESS-1";
const WITHIN: Duration = Duration::from_secs(10);
const CANCELLED: &str = "ERR 83886179 Operation cancelled";
/// sway's debug line for each layer surface a client creates, the card and its scrim alike.
const NEW_LAYER: &str = "new layer surface: namespace alpheus-pinentry ";

/// One output, sway's debug log (to count layer surfaces), a seat keyboard, the theme the pinentry
/// will resolve (the test's own `XDG_CONFIG_HOME`, no theme.toml), and the pinentry started on it.
struct Session {
    sway: Sway,
    _keyboard: common::VirtualKeyboard,
    agent: FakeAgent,
}

impl Session {
    fn start(name: &str) -> Session {
        let sway = Sway::start_logged(&format!("pinentry-{name}"), 1);
        fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
        let keyboard = sway.keyboard();
        let agent = FakeAgent::start(&sway.runtime, Some(&sway.wayland));
        Session { sway, _keyboard: keyboard, agent }
    }

    fn roles(&self) -> Roles {
        let config = self.sway.runtime.join("config/alpheus");
        resolve_dir(&config, &alpheus_common::theme::saved::ThemeSaved::default(), || Some(read_mode(Some(&self.sway.runtime)))).1.roles
    }

    fn card_shown(&self, shot: &Ppm) -> bool {
        let Rgb(r, g, b) = self.roles().popup_bg;
        (0..shot.height).any(|y| shot.at(640, y) == Some([r, g, b]))
    }

    fn wait_for_card(&self) {
        assert!(self.sway.wait_for_screen(OUTPUT, |s| self.card_shown(s)), "the card never appeared");
    }

    fn wait_for_no_card(&self) {
        assert!(self.sway.wait_for_screen(OUTPUT, |s| !self.card_shown(s)), "the card stayed");
    }

    fn keys(&self, args: &[&str]) {
        assert!(wtype(&self.sway, args).success());
    }

    /// Layer surfaces the pinentry has created so far, by sway's log.
    fn layers(&self) -> usize {
        self.sway.log().matches(NEW_LAYER).count()
    }

    /// The card's height in px: the rows its background covers in the middle column.
    fn card_height(&self) -> u32 {
        let shot = self.sway.screenshot(OUTPUT).unwrap();
        let Rgb(r, g, b) = self.roles().popup_bg;
        let rows: Vec<u32> = (0..shot.height).filter(|&y| shot.at(640, y) == Some([r, g, b])).collect();
        rows.last().unwrap() - rows.first().unwrap() + 1
    }

    fn bye(mut self) {
        self.agent.ask("BYE", "OK");
        assert_eq!(self.agent.exit(WITHIN), Some(0));
    }
}

/// Whether the card's turn is free: a non-blocking `flock` on the lock file every alpheus card takes.
fn turn_free(runtime: &std::path::Path) -> bool {
    use std::os::fd::AsRawFd;
    let Ok(file) = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(runtime.join("alpheus-card.lock"))
    else {
        return false;
    };
    // SAFETY: flock(2) on a descriptor this function owns; closing it drops the lock again.
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

/// The card is gone within `within`: polled by screenshot.
fn gone_within(s: &Session, within: Duration) -> bool {
    let end = Instant::now() + within;
    while Instant::now() < end {
        if s.sway.screenshot(OUTPUT).is_some_and(|shot| !s.card_shown(&shot)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn has_colour(shot: &Ppm, Rgb(r, g, b): Rgb) -> bool {
    (0..shot.height).any(|y| (0..shot.width).any(|x| shot.at(x, y) == Some([r, g, b])))
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn getpin_answers_what_was_typed() {
    let mut s = Session::start("getpin");
    s.agent.ask("SETDESC Card%0Aserial", "OK");
    s.agent.ask("SETPROMPT PIN:", "OK");
    s.agent.send("GETPIN");
    s.wait_for_card();
    // By key name: wtype in a cleared environment has no UTF-8 locale to read "é" from.
    s.keys(&["-s", "200", "12", "-k", "eacute", "4%", "-k", "Return"]);
    s.agent.expect("D 12é4%25", WITHIN);
    s.agent.expect("OK", WITHIN);
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn retry_keeps_one_card() {
    let mut s = Session::start("retry");
    s.agent.send("GETPIN");
    s.wait_for_card();
    let layers = s.layers();
    assert_eq!(layers, 2, "one scrim and one card");
    s.keys(&["-s", "200", "1111", "-k", "Return"]);
    s.agent.expect("D 1111", WITHIN);
    s.agent.expect("OK", WITHIN);
    let error = s.roles().error;
    assert!(!has_colour(&s.sway.screenshot(OUTPUT).unwrap(), error), "no error shown yet");
    s.agent.ask("SETERROR Bad%20PIN", "OK");
    s.agent.send("GETPIN");
    assert!(s.sway.wait_for_screen(OUTPUT, |shot| has_colour(shot, error)), "the error never showed");
    assert_eq!(s.layers(), layers, "the same card, updated: no new surface");
    s.keys(&["-s", "200", "2222", "-k", "Return"]);
    s.agent.expect("D 2222", WITHIN);
    s.agent.expect("OK", WITHIN);
    assert_eq!(s.layers(), layers);
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn repeat_mismatch_then_match() {
    let mut s = Session::start("repeat");
    s.agent.ask("SETREPEAT Repeat:", "OK");
    s.agent.ask("SETREPEATERROR does%20not%20match", "OK");
    s.agent.send("GETPIN");
    s.wait_for_card();
    let error = s.roles().error;
    s.keys(&["-s", "200", "ab", "-k", "Return", "ac", "-k", "Return"]);
    assert!(s.sway.wait_for_screen(OUTPUT, |shot| has_colour(shot, error)), "the mismatch never showed");
    s.agent.silent(Duration::from_millis(300));
    s.keys(&["-s", "200", "ab", "-k", "Return", "ab", "-k", "Return"]);
    s.agent.expect("S PIN_REPEATED", WITHIN);
    s.agent.expect("D ab", WITHIN);
    s.agent.expect("OK", WITHIN);
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn confirm_and_cancel() {
    let mut s = Session::start("confirm");
    s.agent.ask("SETDESC Allow%20this%20key?", "OK");
    s.agent.send("CONFIRM");
    s.wait_for_card();
    // An Enter as the card takes the keyboard is held back (ARM_DELAY, docs/decisions.md).
    s.keys(&["-k", "Return"]);
    assert_eq!(s.agent.reply(Duration::from_millis(300)), None, "an Enter at once answers nothing");
    std::thread::sleep(ARM_DELAY);
    s.keys(&["-s", "200", "typed", "-k", "Return"]);
    s.agent.expect("OK", WITHIN);
    s.agent.send("CONFIRM");
    std::thread::sleep(Duration::from_millis(200));
    s.keys(&["-s", "200", "-k", "Escape"]);
    s.agent.expect(CANCELLED, WITHIN);
    s.wait_for_no_card();
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn stdin_closed_exits_with_the_card_up() {
    let mut s = Session::start("closed");
    s.agent.send("GETPIN");
    s.wait_for_card();
    let pid = s.agent.pid() as i32;
    let start = Instant::now();
    s.agent.close();
    assert_eq!(s.agent.exit(Duration::from_secs(1)), Some(0), "exits within 1 s");
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(!process_alive(pid));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn timeout_cancels() {
    let mut s = Session::start("timeout");
    s.agent.ask("SETTIMEOUT 2", "OK");
    let start = Instant::now();
    s.agent.send("GETPIN");
    s.wait_for_card();
    s.agent.expect("ERR 83886142 Timeout", Duration::from_secs(4));
    assert!(start.elapsed() >= Duration::from_secs(2), "{:?}", start.elapsed());
    s.wait_for_no_card();
    assert!(turn_free(&s.sway.runtime), "the hidden card let go of the turn");
    // The card comes back for the next GETPIN, keys and all: hidden, then shown again.
    s.agent.ask("SETTIMEOUT 0", "OK");
    s.agent.send("GETPIN");
    s.wait_for_card();
    assert!(!turn_free(&s.sway.runtime), "the new card took the turn again");
    s.keys(&["-s", "200", "9", "-k", "Return"]);
    s.agent.expect("D 9", WITHIN);
    s.agent.expect("OK", WITHIN);
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn long_description_stays_on_the_card() {
    let mut s = Session::start("long");
    // Three rows of description at most: a long one is cut to the card, never grows it.
    let three_rows = "word ".repeat(26);
    s.agent.ask(&format!("SETDESC {}", three_rows.trim_end().replace(' ', "%20")), "OK");
    s.agent.send("GETPIN");
    s.wait_for_card();
    let three = s.card_height();
    s.keys(&["-s", "200", "-k", "Escape"]);
    s.agent.expect(CANCELLED, WITHIN);
    s.wait_for_no_card();
    s.agent.ask("SETDESC short", "OK");
    s.agent.send("GETPIN");
    s.wait_for_card();
    let one = s.card_height();
    assert!(one < three, "the measure sees the rows: {one} vs {three}");
    s.keys(&["-s", "200", "-k", "Escape"]);
    s.agent.expect(CANCELLED, WITHIN);
    s.wait_for_no_card();
    let long: String = (0..60).fold(String::new(), |mut out, i| {
        let _ = write!(out, "line{i:02}%20xx%0A");
        out
    });
    assert!(long.len() >= 600);
    s.agent.ask(&format!("SETDESC {long}"), "OK");
    s.agent.send("GETPIN");
    s.wait_for_card();
    assert_eq!(s.card_height(), three, "a long description is cut to three rows");
    // BYE with the card still asked: the card is cancelled, then the run ends.
    s.agent.send("BYE");
    s.agent.expect(CANCELLED, WITHIN);
    s.agent.expect("OK", WITHIN);
    assert_eq!(s.agent.exit(WITHIN), Some(0));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn escape_hides_an_answered_card() {
    let mut s = Session::start("answered-escape");
    s.agent.send("GETPIN");
    s.wait_for_card();
    assert!(!turn_free(&s.sway.runtime), "the card holds the turn");
    s.keys(&["-s", "200", "1234", "-k", "Return"]);
    s.agent.expect("D 1234", WITHIN);
    s.agent.expect("OK", WITHIN);
    // No further line from gpg-agent (a stalled reader): Escape gives the keyboard back at once,
    // well before the grace ends.
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert!(gone_within(&s, Duration::from_millis(1500)), "Escape left the answered card up");
    s.agent.silent(Duration::from_millis(200));
    assert!(turn_free(&s.sway.runtime), "the hidden card let go of the turn");
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn an_answered_card_hides_after_its_grace() {
    let mut s = Session::start("answered-grace");
    s.agent.send("GETPIN");
    s.wait_for_card();
    s.keys(&["-s", "200", "1234", "-k", "Return"]);
    s.agent.expect("D 1234", WITHIN);
    s.agent.expect("OK", WITHIN);
    let answered = Instant::now();
    std::thread::sleep(Duration::from_millis(1000));
    assert!(s.card_shown(&s.sway.screenshot(OUTPUT).unwrap()), "the card waits for a retry");
    assert!(gone_within(&s, Duration::from_secs(4)), "the answered card stayed past its grace");
    assert!(answered.elapsed() >= Duration::from_millis(2500), "{:?}", answered.elapsed());
    assert!(turn_free(&s.sway.runtime), "the hidden card let go of the turn");
    // The next card maps again, takes the turn and the keys.
    s.agent.send("GETPIN");
    s.wait_for_card();
    assert!(!turn_free(&s.sway.runtime), "the new card holds the turn");
    s.keys(&["-s", "200", "5", "-k", "Return"]);
    s.agent.expect("D 5", WITHIN);
    s.agent.expect("OK", WITHIN);
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn waits_its_turn_behind_another_card() {
    use std::os::fd::AsRawFd;
    let mut s = Session::start("turn");
    // This test stands for another alpheus card: it holds the turn.
    let lock =
        fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(s.sway.runtime.join("alpheus-card.lock")).unwrap();
    // SAFETY: flock(2) on a descriptor this test owns; dropping it lets go.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    s.agent.send("GETPIN");
    std::thread::sleep(Duration::from_secs(1));
    assert!(!s.card_shown(&s.sway.screenshot(OUTPUT).unwrap()), "the card waits for its turn");
    drop(lock);
    s.wait_for_card();
    s.keys(&["-s", "200", "7", "-k", "Return"]);
    s.agent.expect("D 7", WITHIN);
    s.agent.expect("OK", WITHIN);
    s.bye();
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn no_key_reaches_the_card_under_a_lock() {
    let mut s = Session::start("locked");
    let locker = Locker::lock(&s.sway.runtime.join(&s.sway.wayland));
    assert!(s.sway.wait_for_screen(OUTPUT, |shot| shot.at(10, 10) == Some(LOCK_RGB)), "the lock never showed");
    s.agent.send("GETPIN");
    // Mapped under the lock, where sway 1.12 would give an exclusive card the keyboard focus: what
    // is typed for the lock screen goes to the lock, never to the card, which asks for the keyboard
    // once the compositor has presented it.
    assert!(s.sway.wait_for_log(NEW_LAYER, WITHIN));
    std::thread::sleep(Duration::from_millis(500));
    s.keys(&["-s", "200", "typed", "-k", "Return"]);
    assert!(locker.received("typed"), "the lock never got its keys: {:?}", locker.typed());
    s.agent.silent(Duration::from_millis(500));
    locker.unlock();
    s.wait_for_card();
    s.keys(&["-s", "200", "42", "-k", "Return"]);
    s.agent.expect("D 42", WITHIN);
    s.agent.expect("OK", WITHIN);
    s.bye();
}
