//! `alpheus-polkit-prompt` on the isolated headless sway (`tests/common`): the card, the dim, the keys
//! and the conversation with a fake helper (a `/bin/sh` script in the test's own directory, given as the
//! request's setuid helper). Never a real polkit helper, PAM or password; never the user's session.
//! `nix develop -c cargo test -p alpheus-guard-tests --test polkit_prompt_headless -- --ignored`

mod common;
#[path = "common/locker.rs"]
mod locker;

use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::settings::resolved::resolve_dir;
use alpheus_polkit_request::request::{Request, encode};
use alpheus_polkit_request::{identity::Identity, probe::HelperPaths};
use common::polkit::{build_sibling, coreutils, fake_script};
use common::{GroupChild, Ppm, Sway, TempDir, wtype};
use locker::{LOCK_RGB, Locker};
use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(10);
const FIRST: &str = "HEADLESS-1";
const SECOND: &str = "HEADLESS-2";
/// A wallpaper that is neither black nor white, so a dim over it shows.
const WALLPAPER: &str = "output * bg #808080 solid_color";
/// Sway's own bar, white, at the top of every output: something above the windows for the dim to
/// cover. Not the alpheus bar: the prompt's tests name nothing of the shell.
const BAR: &str = "bar {\n position top\n mode dock\n tray_output none\n colors {\n  background #ffffff\n }\n}";
const ASK_HIDDEN: &str = "PAM_PROMPT_ECHO_OFF Password: ";
const ASK_VISIBLE: &str = "PAM_PROMPT_ECHO_ON Verification code: ";

/// The binary under test: `ALPHEUS_POLKIT_PROMPT_UNDER_TEST`, or this tree's, built now.
fn prompt_binary() -> PathBuf {
    match std::env::var_os("ALPHEUS_POLKIT_PROMPT_UNDER_TEST") {
        Some(path) => PathBuf::from(path),
        None => build_sibling("alpheus-polkit-prompt"),
    }
}

fn me() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

/// A fake setuid helper: records `$1` (the user) in `users.log`, reads the cookie, then says `ask`
/// (nothing: it fails at once), reads one answer into `answers.log` (as text) and `hex.log` (as bytes),
/// and answers `SUCCESS` to `right`, else `FAILURE`.
fn helper(dir: &Path, ask: &str) -> PathBuf {
    let d = dir.display();
    let body = if ask.is_empty() {
        format!("echo \"$1\" >> '{d}/users.log'\nread cookie\necho FAILURE")
    } else {
        format!(
            "echo \"$1\" >> '{d}/users.log'\nread cookie\nprintf '%s\\n' '{ask}'\nread answer\n\
             printf '%s\\n' \"$answer\" >> '{d}/answers.log'\n\
             printf '%s' \"$answer\" | od -An -tx1 >> '{d}/hex.log'\n\
             if [ \"$answer\" = right ]; then echo SUCCESS; else echo FAILURE; fi"
        )
    };
    fake_script(dir, "helper", &body)
}

fn request(helper: &Path, identities: Vec<Identity>) -> Request {
    Request {
        cookie: "cookie-for-the-tests".into(),
        message: "Run a fictional action".into(),
        identities,
        helper: HelperPaths { socket: None, setuid: Some(helper.to_path_buf()) },
    }
}

/// The prompt started on `sway` (or on no compositor) with `stdin` as its request.
fn spawn_prompt(runtime: &Path, wayland: Option<&str>, stdin: &[u8]) -> GroupChild {
    let mut command = Command::new(prompt_binary());
    command
        .env_clear()
        .env("PATH", coreutils())
        .env("HOME", runtime)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_CONFIG_HOME", runtime.join("config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    if let Some(w) = wayland {
        command.env("WAYLAND_DISPLAY", w);
    }
    // SAFETY: one prctl(2) between fork and exec: the prompt dies with the test even on a SIGKILL.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = GroupChild::spawn(&mut command);
    let mut pipe = child.stdin.take().unwrap();
    let _ = pipe.write_all(stdin);
    child
}

fn exit_of(prompt: &mut GroupChild, within: Duration) -> Option<ExitStatus> {
    let end = Instant::now() + within;
    loop {
        if let Some(status) = prompt.try_wait().unwrap() {
            return Some(status);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path).map(|t| t.lines().map(String::from).collect()).unwrap_or_default()
}

fn wait_lines(path: &Path, n: usize) -> Vec<String> {
    let end = Instant::now() + WITHIN;
    loop {
        let l = lines(path);
        if l.len() >= n || Instant::now() >= end {
            return l;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A two-output sway with a plain wallpaper, a seat with a keyboard, and the theme the prompt will
/// resolve (the test's own `XDG_CONFIG_HOME`, no theme.toml).
struct Session {
    sway: Sway,
    dir: TempDir,
    _keyboard: common::VirtualKeyboard,
}

impl Session {
    fn start(name: &str) -> Session {
        Session::start_with_config(name, WALLPAPER)
    }

    fn start_with_config(name: &str, config: &str) -> Session {
        let sway = Sway::start_with_config(name, 2, config);
        fs::create_dir_all(sway.runtime.join("config/alpheus")).unwrap();
        let dir = TempDir::new(&format!("alpheus-polkit-prompt-{name}"));
        // The card goes to the focused output: the first one, said rather than assumed.
        sway.command(&format!("focus output {FIRST}"));
        let keyboard = sway.keyboard();
        Session { sway, dir, _keyboard: keyboard }
    }

    fn popup_bg(&self) -> Rgb {
        let config = self.sway.runtime.join("config/alpheus");
        resolve_dir(&config, &alpheus_common::theme::saved::ThemeSaved::default(), || Some(read_mode(Some(&self.sway.runtime))))
            .1
            .roles
            .popup_bg
    }

    fn prompt(&self, request: &Request) -> GroupChild {
        spawn_prompt(&self.sway.runtime, Some(&self.sway.wayland), &encode(request))
    }

    /// Waits until the card is on screen: its background in the middle column of the focused output.
    fn wait_for_card(&self) {
        let Rgb(r, g, b) = self.popup_bg();
        let shown = |s: &Ppm| (0..s.height).any(|y| s.at(640, y) == Some([r, g, b]));
        assert!(self.sway.wait_for_screen(FIRST, shown), "the card never appeared");
    }

    fn keys(&self, args: &[&str]) {
        assert!(wtype(&self.sway, args).success());
    }

    fn log(&self, name: &str) -> PathBuf {
        self.dir.0.join(name)
    }
}

/// The first and last column, and the first and last row, of the pixels equal to `bg`.
fn card_box(s: &Ppm, Rgb(r, g, b): Rgb) -> Option<((u32, u32), (u32, u32))> {
    let hits = (0..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y) == Some([r, g, b]));
    hits.fold(None, |acc, (x, y)| match acc {
        None => Some(((x, x), (y, y))),
        Some(((x0, x1), (y0, y1))) => Some(((x0.min(x), x1.max(x)), (y0.min(y), y1.max(y)))),
    })
}

/// The sum of a row's channels: what a dim lowers, whatever the bar draws there.
fn row_sum(s: &Ppm, y: u32) -> u64 {
    (0..s.width).map(|x| s.at(x, y).map_or(0, |p| p.iter().map(|&c| u64::from(c)).sum::<u64>())).sum()
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn the_card_is_centred_and_every_output_dimmed() {
    let s = Session::start_with_config("card", &format!("{WALLPAPER}\n{BAR}"));
    let bar_row = 10;
    assert!(s.sway.wait_for_screen(FIRST, |p| row_sum(p, bar_row) != row_sum(p, 400)), "the bar never drew");
    assert!(s.sway.wait_for_screen(SECOND, |p| row_sum(p, bar_row) != row_sum(p, 400)), "the bar never drew on the second output");
    let before: Vec<Ppm> = [FIRST, SECOND].iter().map(|o| s.sway.screenshot(o).unwrap()).collect();
    let h = helper(&s.dir.0, ASK_HIDDEN);
    let mut prompt = s.prompt(&request(&h, vec![Identity::User(me())]));
    s.wait_for_card();
    let after: Vec<Ppm> = [FIRST, SECOND].iter().map(|o| s.sway.screenshot(o).unwrap()).collect();
    for (i, (b, a)) in before.iter().zip(&after).enumerate() {
        // The bar's row and a row of bare wallpaper both go dark: the dim covers the bar too.
        for y in [bar_row, 400] {
            let (was, is) = (row_sum(b, y), row_sum(a, y));
            assert!(is * 10 < was * 8, "output {i} row {y}: {was} before, {is} after the dim");
        }
        // Black at 40 % over #808080 is #4d4d4d, exactly, on a bare corner.
        assert_eq!(a.at(5, 700), Some([0x4d; 3]), "output {i}");
    }
    let bg = s.popup_bg();
    let (x, y) = card_box(&after[0], bg).expect("the card is on the focused output");
    // 48 columns wide, centred across the output and, below the bar, down it.
    assert!(x.0 + x.1 >= 1275 && x.0 + x.1 <= 1283, "centred across: {x:?}");
    assert!((y.0 + y.1).abs_diff(720) < 80, "centred down, within the bar's share: {y:?}");
    assert_eq!(card_box(&after[1], bg), None, "the card is on one output only");
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert_eq!(exit_of(&mut prompt, WITHIN).expect("the prompt exits").code(), Some(1));
}

/// The session with its card up for one user (this test's own account), the fake helper asking `ask`.
fn with_card(name: &str, ask: &str) -> (Session, GroupChild) {
    let s = Session::start(name);
    let h = helper(&s.dir.0, ask);
    let prompt = s.prompt(&request(&h, vec![Identity::User(me())]));
    s.wait_for_card();
    (s, prompt)
}

fn code(prompt: &mut GroupChild) -> Option<i32> {
    exit_of(prompt, WITHIN).expect("the prompt exits").code()
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn the_right_password_exits_0() {
    let (s, mut prompt) = with_card("right", ASK_HIDDEN);
    s.keys(&["-s", "200", "right", "-k", "Return"]);
    assert_eq!(code(&mut prompt), Some(0));
    assert_eq!(lines(&s.log("answers.log")), ["right"]);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn a_wrong_password_keeps_the_card_and_retries() {
    let (s, mut prompt) = with_card("wrong", ASK_HIDDEN);
    s.keys(&["-s", "200", "wrong", "-k", "Return"]);
    // The helper failed after asking: a new conversation starts at once, for the same user.
    assert_eq!(wait_lines(&s.log("users.log"), 2).len(), 2, "a second helper session");
    assert!(prompt.try_wait().unwrap().is_none(), "the card stays");
    // The new session is ready: the right password and one Enter, no more.
    s.keys(&["-s", "200", "right", "-k", "Return"]);
    assert_eq!(code(&mut prompt), Some(0));
    assert_eq!(lines(&s.log("answers.log")), ["wrong", "right"]);
    assert_eq!(lines(&s.log("users.log")).len(), 2);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn escape_exits_1() {
    let (s, mut prompt) = with_card("escape", ASK_HIDDEN);
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert_eq!(code(&mut prompt), Some(1));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn tab_switches_the_user() {
    assert_ne!(me(), 0, "run as a normal user");
    let s = Session::start("tab");
    let h = helper(&s.dir.0, ASK_HIDDEN);
    let mut prompt = s.prompt(&request(&h, vec![Identity::User(me()), Identity::User(0)]));
    s.wait_for_card();
    assert_eq!(wait_lines(&s.log("users.log"), 1).len(), 1, "the first session is for the current user");
    s.keys(&["-s", "200", "-k", "Tab"]);
    assert_eq!(wait_lines(&s.log("users.log"), 2).len(), 2, "Tab starts a session for the other user");
    s.keys(&["-s", "200", "right", "-k", "Return"]);
    assert_eq!(code(&mut prompt), Some(0));
    assert_eq!(lines(&s.log("users.log")).last().map(String::as_str), Some("root"));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn non_ascii_password_reaches_the_helper() {
    let (s, mut prompt) = with_card("utf8", ASK_HIDDEN);
    // By key name: wtype in a cleared environment has no UTF-8 locale to read "é" from.
    s.keys(&["-s", "200", "-k", "eacute", "-k", "Return"]);
    let hex = wait_lines(&s.log("hex.log"), 1);
    assert_eq!(hex.first().map(|l| l.trim()), Some("c3 a9"), "the exact UTF-8 bytes, nothing else");
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert_eq!(code(&mut prompt), Some(1));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn an_echo_on_answer_reaches_the_helper() {
    let (s, mut prompt) = with_card("echo-on", ASK_VISIBLE);
    s.keys(&["-s", "200", "123456", "-k", "Return"]);
    assert_eq!(wait_lines(&s.log("answers.log"), 1), ["123456"]);
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert_eq!(code(&mut prompt), Some(1));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn instant_failure_does_not_loop() {
    let (s, mut prompt) = with_card("instant", "");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(lines(&s.log("users.log")).len(), 1, "a helper that never asked is not restarted by itself");
    s.keys(&["-s", "200", "-k", "Return"]);
    assert_eq!(wait_lines(&s.log("users.log"), 2).len(), 2, "Enter tries again");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(lines(&s.log("users.log")).len(), 2, "and waits again");
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert_eq!(code(&mut prompt), Some(1));
}

#[test]
#[ignore = "builds alpheus-polkit-prompt (nix develop)"]
fn no_usable_identity_exits_1() {
    // Decided before any Wayland connection: no compositor at all here.
    let dir = TempDir::new("alpheus-polkit-prompt-noidentity");
    let h = helper(&dir.0, ASK_HIDDEN);
    let nobody = vec![Identity::User(4_000_000_000), Identity::Group(4_000_000_000)];
    let mut prompt = spawn_prompt(&dir.0, None, &encode(&request(&h, nobody)));
    assert_eq!(code(&mut prompt), Some(1));
    assert!(!dir.0.join("users.log").exists(), "no helper was started");
}

#[test]
#[ignore = "builds alpheus-polkit-prompt (nix develop)"]
fn garbage_on_stdin_exits_2() {
    let dir = TempDir::new("alpheus-polkit-prompt-garbage");
    let mut prompt = spawn_prompt(&dir.0, None, b"this is not a request");
    assert_eq!(code(&mut prompt), Some(2));
}

/// One dim over the bare wallpaper: black at 40 % over #808080. Two cards up would dim it twice.
fn dimmed_once(s: &Ppm) -> bool {
    s.at(5, 700) == Some([0x4d; 3])
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn two_prompts_never_show_together() {
    let s = Session::start("turn");
    let h = helper(&s.dir.0, ASK_HIDDEN);
    let r = request(&h, vec![Identity::User(me())]);
    let mut prompts = [s.prompt(&r), s.prompt(&r)];
    s.wait_for_card();
    // Time for the second to show too, if it did not wait its turn.
    std::thread::sleep(Duration::from_secs(1));
    let shot = s.sway.screenshot(FIRST).unwrap();
    assert!(dimmed_once(&shot), "one card's dim, not two: {:?}", shot.at(5, 700));
    // Escape goes to the card on screen, which ends; the other is still waiting.
    s.keys(&["-s", "200", "-k", "Escape"]);
    let end = Instant::now() + WITHIN;
    let first = loop {
        if let Some(i) = (0..2).find(|&i| prompts[i].try_wait().unwrap().is_some()) {
            break i;
        }
        assert!(Instant::now() < end, "neither prompt answered Escape");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(code(&mut prompts[first]), Some(1));
    let second = 1 - first;
    assert!(prompts[second].try_wait().unwrap().is_none(), "the waiting prompt stays");
    // Its turn now: its card and its one dim show, and it takes the keys.
    let Rgb(r, g, b) = s.popup_bg();
    let shown = |p: &Ppm| dimmed_once(p) && (0..p.height).any(|y| p.at(640, y) == Some([r, g, b]));
    assert!(s.sway.wait_for_screen(FIRST, shown), "the second card never showed");
    s.keys(&["-s", "200", "-k", "Escape"]);
    assert_eq!(code(&mut prompts[second]), Some(1));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn the_lock_keeps_its_keys_while_a_card_waits() {
    let s = Session::start("locked");
    let locker = Locker::lock(&s.sway.runtime.join(&s.sway.wayland));
    assert!(s.sway.wait_for_screen(FIRST, |shot| shot.at(10, 10) == Some(LOCK_RGB)), "the lock never showed");
    let h = helper(&s.dir.0, ASK_HIDDEN);
    let mut prompt = s.prompt(&request(&h, vec![Identity::User(me())]));
    // The card maps under the lock (one helper asked) but asks for no keyboard until it is drawn.
    assert_eq!(wait_lines(&s.log("users.log"), 1).len(), 1, "the prompt never started its helper");
    std::thread::sleep(Duration::from_millis(500));
    s.keys(&["-s", "200", "typed", "-k", "Return"]);
    assert!(locker.received("typed"), "the lock never got its keys: {:?}", locker.typed());
    assert!(lines(&s.log("answers.log")).is_empty(), "the keys reached the card under the lock");
    locker.unlock();
    s.wait_for_card();
    s.keys(&["-s", "200", "right", "-k", "Return"]);
    assert_eq!(code(&mut prompt), Some(0));
    assert_eq!(lines(&s.log("answers.log")), ["right"]);
}
