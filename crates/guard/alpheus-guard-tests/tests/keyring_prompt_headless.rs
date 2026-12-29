//! `alpheus-keyring-prompt` on the isolated headless sway (`tests/common`) and a private dbus-daemon,
//! driven by the fake gcr client (`common/gcr_client.rs`): the typed password reaches the client
//! through the secret exchange, a new password is asked twice, confirmations, a retry keeps one
//! card, two prompts in one run hide and show the card again, the idle exit, the screen lock, the
//! five-minute limit (shortened by the debug-build override), and one card across alpheus. Never a
//! real gcr, keyring or password; never the user's session or bus.
//! `nice -n 19 nix develop -c cargo test -q -p alpheus-guard-tests --test keyring_prompt_headless -- --include-ignored`

mod common;
#[path = "common/gcr_client.rs"]
mod gcr_client;
#[path = "common/locker.rs"]
mod locker;

use alpheus_card::screen::keys::ARM_DELAY;
use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::resolved::resolve_dir;
use alpheus_keyring_prompt::wire::bus::SYSTEM_PROMPTER;
use alpheus_polkit_request::request::{Request, encode};
use alpheus_polkit_request::{identity::Identity, probe::HelperPaths};
use common::polkit::{build_sibling, coreutils, fake_script};
use common::{GroupChild, Peer, Ppm, PrivateBus, Sway, TempDir, process_alive, wtype};
use dbus::arg::{PropMap, RefArg, Variant};
use gcr_client::{Callback, Client, props};
use locker::{LOCK_RGB, Locker};
use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const OUTPUT: &str = "HEADLESS-1";
const WITHIN: Duration = Duration::from_secs(10);
/// The program's idle delay (`app::IDLE`).
const IDLE: Duration = Duration::from_secs(5);
/// sway's debug line for each layer surface a client creates, the card and its scrim alike.
const NEW_LAYER: &str = "new layer surface: namespace alpheus-keyring-prompt ";

/// The binary under test: `ALPHEUS_KEYRING_PROMPT_UNDER_TEST`, or this tree's, built now.
fn prompt_binary() -> PathBuf {
    match std::env::var_os("ALPHEUS_KEYRING_PROMPT_UNDER_TEST") {
        Some(path) => PathBuf::from(path),
        None => build_sibling("alpheus-keyring-prompt"),
    }
}

/// One output with sway's debug log, a seat keyboard, a private bus, the theme the prompt will
/// resolve (the test's own `XDG_CONFIG_HOME`, no theme.toml), and the prompt on both.
struct Session {
    // Dropped first: the prompt goes before its bus and its compositor.
    prompt: GroupChild,
    _keyboard: common::VirtualKeyboard,
    bus: PrivateBus,
    sway: Sway,
}

impl Session {
    fn start(name: &str) -> Session {
        Session::start_with(name, None)
    }

    /// `start`, the five-minute limit replaced by `limit_ms` (honoured by a debug build only).
    fn start_with(name: &str, limit_ms: Option<u64>) -> Session {
        Session::launch(name, limit_ms, None)
    }

    /// `launch`, the prompt's `WAYLAND_DISPLAY` naming a socket nobody listens on (a stale one).
    fn start_without_compositor(name: &str) -> Session {
        Session::launch(name, None, Some("wayland-nowhere"))
    }

    fn launch(name: &str, limit_ms: Option<u64>, display: Option<&str>) -> Session {
        let sway = Sway::start_logged(&format!("keyring-{name}"), 1);
        fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
        let keyboard = sway.keyboard();
        let bus = PrivateBus::start(&format!("keyring-{name}"));
        let mut command = Command::new(prompt_binary());
        command
            .env_clear()
            .env("PATH", coreutils())
            .env("HOME", &sway.runtime)
            .env("XDG_RUNTIME_DIR", &sway.runtime)
            .env("XDG_CONFIG_HOME", sway.runtime.join("config"))
            .env("WAYLAND_DISPLAY", display.unwrap_or(&sway.wayland))
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        if let Some(ms) = limit_ms {
            command.env("ALPHEUS_TEST_KEYRING_LIMIT_MS", ms.to_string());
        }
        // SAFETY: one prctl(2) between fork and exec: the prompt dies with the test even on a SIGKILL.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let prompt = GroupChild::spawn(&mut command);
        let s = Session { prompt, _keyboard: keyboard, bus, sway };
        s.wait_for_name();
        s
    }

    fn wait_for_name(&self) {
        let peer = Peer::connect(&self.bus);
        let end = Instant::now() + WITHIN;
        loop {
            let m = dbus::Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner")
                .unwrap()
                .append1(SYSTEM_PROMPTER);
            if peer.call(m).ok().and_then(|r| r.read1::<bool>().ok()) == Some(true) {
                return;
            }
            assert!(Instant::now() < end, "the prompter never took its name");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A client that began and got its first `PromptReady`.
    fn client(&self, n: u32) -> Client {
        let mut c = Client::new(&self.bus.address, n);
        c.begin().expect("BeginPrompting");
        let (reply, _, _) = c.ready();
        assert_eq!(reply, "");
        c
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

    /// Layer surfaces the prompt has created so far, by sway's log.
    fn layers(&self) -> usize {
        self.sway.log().matches(NEW_LAYER).count()
    }

    /// The prompt's exit code within `within`; None while it runs.
    fn exit(&mut self, within: Duration) -> Option<i32> {
        let end = Instant::now() + within;
        loop {
            if let Some(status) = self.prompt.try_wait().unwrap() {
                return Some(status.code().unwrap_or(-1));
            }
            if Instant::now() >= end {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn with_bool(mut p: PropMap, key: &str, value: bool) -> PropMap {
    p.insert(key.to_owned(), Variant(Box::new(value) as Box<dyn RefArg>));
    p
}

fn has_colour(shot: &Ppm, Rgb(r, g, b): Rgb) -> bool {
    (0..shot.height).any(|y| (0..shot.width).any(|x| shot.at(x, y) == Some([r, g, b])))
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

/// The password a "yes" carries, or the reply when it is not "yes".
fn answer(c: &mut Client) -> Result<String, String> {
    let (reply, _, exchange) = c.ready();
    if reply == "yes" { Ok(c.open(&exchange)) } else { Err(reply) }
}

/// Stops the prompt: `PromptDone` comes, and the card goes at once, well before an answered
/// card's grace would hide it.
fn stop(s: &Session, c: &Client) {
    c.stop().expect("StopPrompting");
    c.done();
    let end = Instant::now() + Duration::from_millis(1500);
    while s.sway.screenshot(OUTPUT).is_none_or(|shot| s.card_shown(&shot)) {
        assert!(Instant::now() < end, "the card stayed after StopPrompting");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn unlock_card_answers_the_typed_password() {
    let s = Session::start("unlock");
    let mut c = s.client(1);
    c.perform("password", props(&[("message", "Unlock"), ("description", "Keyring Default")])).unwrap();
    s.wait_for_card();
    assert_eq!(s.layers(), 2, "one scrim and one card");
    // By key name: wtype in a cleared environment has no UTF-8 locale to read "ä" from.
    s.keys(&["-s", "200", "p", "-k", "adiaeresis", "sswd", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("pässwd".to_owned()));
    stop(&s, &c);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn new_password_card_asks_twice() {
    let s = Session::start("new");
    let mut c = s.client(1);
    c.perform("password", with_bool(props(&[("message", "New keyring")]), "password-new", true)).unwrap();
    s.wait_for_card();
    let error = s.roles().error;
    assert!(!has_colour(&s.sway.screenshot(OUTPUT).unwrap(), error), "no notice yet");
    s.keys(&["-s", "200", "ab", "-k", "Return", "ac", "-k", "Return"]);
    assert!(s.sway.wait_for_screen(OUTPUT, |shot| has_colour(shot, error)), "the mismatch never showed");
    assert!(c.callback_within(Duration::from_millis(300)).is_none(), "nothing sent on a mismatch");
    s.keys(&["-s", "200", "ab", "-k", "Return", "ab", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("ab".to_owned()));
    stop(&s, &c);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn confirm_card() {
    let s = Session::start("confirm");
    let mut c = s.client(1);
    c.perform("confirm", props(&[("message", "Allow?")])).unwrap();
    s.wait_for_card();
    // An Enter as the card takes the keyboard is held back (ARM_DELAY, docs/decisions.md).
    s.keys(&["-k", "Return"]);
    assert!(c.callback_within(Duration::from_millis(300)).is_none(), "an Enter at once answers nothing");
    std::thread::sleep(ARM_DELAY);
    // Text goes nowhere on a confirmation; a fresh Enter once armed says yes.
    s.keys(&["-s", "200", "confirm", "-k", "Return"]);
    let (reply, _, _) = c.ready();
    assert_eq!(reply, "yes");
    c.perform("confirm", props(&[])).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    s.keys(&["-s", "200", "-k", "Escape"]);
    let (reply, _, _) = c.ready();
    assert_eq!(reply, "no");
    s.wait_for_no_card();
    stop(&s, &c);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn retry_keeps_one_card() {
    let s = Session::start("retry");
    let mut c = s.client(1);
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    s.wait_for_card();
    let layers = s.layers();
    s.keys(&["-s", "200", "wrong", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("wrong".to_owned()));
    // gnome-keyring asks again at once, with a warning: the same card shows it.
    let error = s.roles().error;
    c.perform("password", props(&[("warning", "The password was incorrect")])).unwrap();
    assert!(s.sway.wait_for_screen(OUTPUT, |shot| has_colour(shot, error)), "the warning never showed");
    assert_eq!(s.layers(), layers, "the same card, updated: no new surface");
    s.keys(&["-s", "200", "right", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("right".to_owned()));
    stop(&s, &c);
    assert_eq!(s.layers(), layers);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn two_prompts_in_one_run_hide_and_show_the_card() {
    let s = Session::start("two");
    let mut a = s.client(1);
    a.perform("password", props(&[("message", "First")])).unwrap();
    s.wait_for_card();
    assert!(!turn_free(&s.sway.runtime), "the card holds the turn");
    s.keys(&["-s", "200", "one", "-k", "Return"]);
    assert_eq!(answer(&mut a), Ok("one".to_owned()));
    stop(&s, &a);
    assert!(turn_free(&s.sway.runtime), "the hidden card let go of the turn");
    // Within the idle delay: the same process maps the card again, with the keys.
    let mut b = s.client(2);
    b.perform("password", props(&[("message", "Second")])).unwrap();
    s.wait_for_card();
    s.keys(&["-s", "200", "two", "-k", "Return"]);
    assert_eq!(answer(&mut b), Ok("two".to_owned()));
    stop(&s, &b);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn an_answered_card_hides_after_its_grace_then_shows_for_a_retry() {
    let s = Session::start("grace");
    let mut c = s.client(1);
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    s.wait_for_card();
    s.keys(&["-s", "200", "slow", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("slow".to_owned()));
    let answered = Instant::now();
    // The client stalls: neither a retry nor StopPrompting. The card waits, then gives the keys back.
    std::thread::sleep(Duration::from_millis(1000));
    assert!(s.card_shown(&s.sway.screenshot(OUTPUT).unwrap()), "the card waits for a retry");
    s.wait_for_no_card();
    assert!(answered.elapsed() >= Duration::from_millis(2500), "{:?}", answered.elapsed());
    assert!(turn_free(&s.sway.runtime), "the hidden card let go of the turn");
    // The retry comes late: the card maps again, with the warning and the keys.
    c.perform("password", props(&[("warning", "The password was incorrect")])).unwrap();
    s.wait_for_card();
    s.keys(&["-s", "200", "fast", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("fast".to_owned()));
    stop(&s, &c);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn escape_hides_an_answered_card() {
    let s = Session::start("answered-escape");
    let mut c = s.client(1);
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    s.wait_for_card();
    s.keys(&["-s", "200", "pw", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("pw".to_owned()));
    let answered = Instant::now();
    s.keys(&["-s", "200", "-k", "Escape"]);
    s.wait_for_no_card();
    assert!(answered.elapsed() < Duration::from_millis(2500), "Escape left the answered card up");
    assert!(c.callback_within(Duration::from_millis(200)).is_none(), "Escape after the answer sends nothing");
    stop_hidden(&c);
}

/// Stops a prompt whose card is already hidden.
fn stop_hidden(c: &Client) {
    c.stop().expect("StopPrompting");
    c.done();
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn no_compositor_answers_no_and_serves_on() {
    let s = Session::start_without_compositor("nowhere");
    let mut c = s.client(1);
    for _ in 0..2 {
        let asked = Instant::now();
        c.perform("password", props(&[("message", "Unlock")])).unwrap();
        assert_eq!(answer(&mut c), Err("no".to_owned()));
        assert!(asked.elapsed() < Duration::from_secs(2), "never a hang: {:?}", asked.elapsed());
    }
    stop_hidden(&c);
    assert!(c.begin().is_ok(), "the prompter still serves");
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn idle_exit() {
    let mut s = Session::start("idle");
    let pid = s.prompt.id() as i32;
    let mut c = s.client(1);
    c.perform("confirm", props(&[])).unwrap();
    s.wait_for_card();
    std::thread::sleep(ARM_DELAY);
    s.keys(&["-s", "200", "-k", "Return"]);
    assert_eq!(c.ready().0, "yes");
    c.stop().unwrap();
    let stopped = Instant::now();
    c.done();
    assert_eq!(s.exit(IDLE.checked_sub(Duration::from_secs(2)).unwrap()), None, "the prompter waits for the next caller");
    assert_eq!(s.exit((IDLE + Duration::from_secs(1)).checked_sub(stopped.elapsed()).unwrap()), Some(0), "gone after the idle delay");
    assert!(!process_alive(pid));
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn card_hidden_while_locked() {
    let s = Session::start("locked");
    let locker = Locker::lock(&s.sway.runtime.join(&s.sway.wayland));
    assert!(s.sway.wait_for_screen(OUTPUT, |shot| shot.at(10, 10) == Some(LOCK_RGB)), "the lock never showed");
    let mut c = s.client(1);
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    // The card is mapped, but the compositor shows the lock surface only. sway 1.12 would hand an
    // exclusive card the keyboard focus under the lock: the card asks for the keyboard only once
    // the compositor has presented it, so the lock keeps the keys.
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(s.layers(), 2, "the card and its scrim are mapped under the lock");
    assert!(!s.card_shown(&s.sway.screenshot(OUTPUT).unwrap()), "a card over the lock");
    s.keys(&["-s", "200", "typed", "-k", "Return"]);
    assert!(locker.received("typed"), "the lock never got its keys: {:?}", locker.typed());
    assert!(c.callback_within(Duration::from_millis(500)).is_none(), "the keys reached the card under the lock");
    locker.unlock();
    s.wait_for_card();
    s.keys(&["-s", "200", "after", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("after".to_owned()), "only what was typed after the unlock");
    stop(&s, &c);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn five_minute_limit() {
    // A debug build reads the override; the shipped limit is pinned by the unit tests.
    let s = Session::start_with("limit", Some(1500));
    let c = s.client(1);
    let asked = Instant::now();
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    s.wait_for_card();
    let Some(Callback::Ready { reply, .. }) = c.callback_within(Duration::from_secs(5)) else { panic!("no answer at the limit") };
    assert_eq!(reply, "no");
    assert!(asked.elapsed() >= Duration::from_millis(1500), "{:?}", asked.elapsed());
    s.wait_for_no_card();
    stop(&s, &c);
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn a_wait_cut_by_the_limit_lets_go_of_the_turn() {
    use std::os::fd::AsRawFd;
    let s = Session::start_with("waited", Some(1500));
    // This test stands for another alpheus card: it holds the turn past the prompt's limit.
    let lock =
        fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(s.sway.runtime.join("alpheus-card.lock")).unwrap();
    // SAFETY: flock(2) on a descriptor this test owns; dropping it lets go.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    let c = s.client(1);
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    let Some(Callback::Ready { reply, .. }) = c.callback_within(Duration::from_secs(5)) else { panic!("no answer at the limit") };
    assert_eq!(reply, "no");
    // The other card goes: the waiter gets the turn for a prompt that is over, and lets it go.
    drop(lock);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!s.card_shown(&s.sway.screenshot(OUTPUT).unwrap()), "a card for a prompt that timed out");
    assert!(turn_free(&s.sway.runtime), "the late turn was kept");
    stop_hidden(&c);
}

/// A fake polkit helper that asks for a password and waits.
fn polkit_prompt(s: &Session, dir: &TempDir) -> GroupChild {
    let helper = fake_script(&dir.0, "helper", "read cookie\nprintf '%s\\n' 'PAM_PROMPT_ECHO_OFF Password: '\nread answer\necho FAILURE");
    // SAFETY: getuid has no preconditions and cannot fail.
    let me = unsafe { libc::getuid() };
    let request = Request {
        cookie: "cookie-for-the-tests".into(),
        message: "Run a fictional action".into(),
        identities: vec![Identity::User(me)],
        helper: HelperPaths { socket: None, setuid: Some(helper) },
    };
    let mut command = Command::new(build_sibling("alpheus-polkit-prompt"));
    command
        .env_clear()
        .env("PATH", coreutils())
        .env("HOME", &s.sway.runtime)
        .env("XDG_RUNTIME_DIR", &s.sway.runtime)
        .env("XDG_CONFIG_HOME", s.sway.runtime.join("config"))
        .env("WAYLAND_DISPLAY", &s.sway.wayland)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    // SAFETY: one prctl(2) between fork and exec: the prompt dies with the test even on a SIGKILL.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = GroupChild::spawn(&mut command);
    let _ = child.stdin.take().unwrap().write_all(&encode(&request));
    child
}

#[test]
#[ignore = "headless sway and private dbus-daemon (nix develop)"]
fn polkit_and_keyring_never_together() {
    let s = Session::start("polkit");
    let dir = TempDir::new("alpheus-keyring-polkit");
    let mut polkit = polkit_prompt(&s, &dir);
    s.wait_for_card();
    let polkit_layers = s.layers();
    let mut c = s.client(1);
    c.perform("password", props(&[("message", "Unlock")])).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(s.layers(), polkit_layers, "the keyring card waits for its turn");
    // Escape goes to the polkit card, which ends; the keyring card shows and takes the keys.
    s.keys(&["-s", "200", "-k", "Escape"]);
    let end = Instant::now() + WITHIN;
    while polkit.try_wait().unwrap().is_none() {
        assert!(Instant::now() < end, "the polkit prompt never answered Escape");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(s.sway.wait_for_log(NEW_LAYER, WITHIN));
    s.wait_for_card();
    s.keys(&["-s", "200", "pw", "-k", "Return"]);
    assert_eq!(answer(&mut c), Ok("pw".to_owned()));
    stop(&s, &c);
}
