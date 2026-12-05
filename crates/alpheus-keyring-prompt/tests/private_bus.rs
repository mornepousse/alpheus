//! gcr's prompter on a PRIVATE dbus-daemon started by the test and killed by its PID, against a fake
//! gcr client written with the `dbus` crate: never the session bus, never a real gcr, keyring or
//! password. The card is the test: it answers with `In::Answered` through the service thread.
//! `nix develop -c cargo test -p alpheus-keyring-prompt --test private_bus -- --ignored`

use alpheus_card::secret::Secret;
use alpheus_keyring_prompt::bus::{Bus, CALLBACK_IFACE, ConnectError, PRIVATE_PROMPTER, PROMPTER_IFACE, PROMPTER_PATH, SYSTEM_PROMPTER};
use alpheus_keyring_prompt::exchange::Exchange;
use alpheus_keyring_prompt::prompter::{Answer, In, Out, Prompter};
use dbus::Message;
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::channel::Channel;
use dbus::message::MessageType;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{env, fs};

const WITHIN: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(300);
const FAILED: &str = "org.freedesktop.DBus.Error.Failed";
const INVALID_ARGS: &str = "org.freedesktop.DBus.Error.InvalidArgs";

/// A dbus-daemon of our own: a minimal configuration (no service directory but an empty one of
/// its own, so nothing is activatable), its own process group, killed with the test even on a
/// SIGKILL (PDEATHSIG), and by its PID on drop.
struct PrivateBus {
    child: Child,
    address: String,
    directory: PathBuf,
}

impl PrivateBus {
    fn start(name: &str) -> PrivateBus {
        let directory = env::temp_dir().join(format!("alpheus-keyring-bus-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(directory.join("services")).unwrap();
        let address = format!("unix:path={}", directory.join("bus").display());
        let config = directory.join("bus.conf");
        fs::write(
            &config,
            format!(
                "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\"\n \
                 \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
                 <busconfig><type>session</type><listen>{address}</listen>\
                 <servicedir>{services}</servicedir>\
                 <policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/>\
                 <allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>\n",
                services = directory.join("services").display()
            ),
        )
        .unwrap();
        let mut command = Command::new("dbus-daemon");
        command
            .args(["--nofork", "--nopidfile", "--print-address=1"])
            .arg(format!("--config-file={}", config.display()))
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        // SAFETY: a single prctl(2) between fork and exec, so the bus dies with the test.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let mut child = command.spawn().expect("dbus-daemon not found: run these tests inside `nix develop`");
        let mut line = String::new();
        let _ = BufReader::new(child.stdout.take().unwrap()).read_line(&mut line);
        let bus = PrivateBus { child, address, directory };
        assert!(line.starts_with(&bus.address), "the bus listens");
        bus
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            // SAFETY: kill(2) towards the group this dbus-daemon received at launch, not reaped
            // yet: still ours.
            unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
        }
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.directory);
    }
}

enum Cmd {
    Answer(Answer, Vec<u8>),
    /// Stops reading the bus until `Resume`, so what arrives meanwhile comes in one `read`.
    Hold(Sender<()>),
    Resume,
    Quit,
}

/// The prompter on the bus in a thread of the test, as the program will run it; the card is the
/// test: what the card would do comes out as words (`show <title>`, `update <warning>`, `hide`,
/// `idle`), and the card's answer goes in with `answer`.
struct Service {
    commands: Sender<Cmd>,
    card: Receiver<String>,
    thread: Option<JoinHandle<()>>,
}

fn text(t: Option<&String>) -> &str {
    t.map_or("-", |s| s.as_str())
}

fn report(prompter: &Prompter, outs: &[Out], card: &Sender<String>) {
    for out in outs {
        let word = match out {
            Out::ShowCard => format!("show {}", text(prompter.props().and_then(|p| p.title.as_ref()))),
            Out::UpdateCard => format!("update {}", text(prompter.props().and_then(|p| p.warning.as_ref()))),
            Out::HideCard => "hide".to_owned(),
            Out::Idle => "idle".to_owned(),
            _ => continue,
        };
        let _ = card.send(word);
    }
}

impl Service {
    fn start(address: &str) -> Service {
        let (commands, rx) = channel();
        let (card_tx, card) = channel();
        let (up_tx, up) = channel();
        let address = address.to_owned();
        let thread = std::thread::spawn(move || {
            let mut bus = Bus::connect(Some(&address)).expect("the prompter takes its names");
            let _ = up_tx.send(());
            let mut prompter = Prompter::new();
            let mut held = false;
            loop {
                match rx.try_recv() {
                    Ok(Cmd::Hold(ack)) => {
                        held = true;
                        let _ = ack.send(());
                    }
                    Ok(Cmd::Resume) => held = false,
                    Ok(Cmd::Answer(answer, secret)) => {
                        let outs = prompter.step(In::Answered(answer), Some(&secret));
                        bus.write(&outs);
                        report(&prompter, &outs, &card_tx);
                    }
                    Ok(Cmd::Quit) => return,
                    Err(_) => {}
                }
                let mut fd = libc::pollfd { fd: bus.fd(), events: libc::POLLIN, revents: 0 };
                // SAFETY: one valid pollfd, and the count says so.
                unsafe { libc::poll(&mut fd, 1, 20) };
                if held {
                    continue;
                }
                for input in bus.read() {
                    let outs = prompter.step(input, None);
                    bus.write(&outs);
                    report(&prompter, &outs, &card_tx);
                }
            }
        });
        up.recv_timeout(WITHIN).expect("the prompter is up");
        Service { commands, card, thread: Some(thread) }
    }

    fn answer(&self, answer: Answer, secret: &str) {
        self.commands.send(Cmd::Answer(answer, secret.as_bytes().to_vec())).unwrap();
    }

    fn hold(&self) {
        let (ack, held) = channel();
        self.commands.send(Cmd::Hold(ack)).unwrap();
        held.recv_timeout(WITHIN).expect("the service holds");
    }

    fn resume(&self) {
        self.commands.send(Cmd::Resume).unwrap();
    }

    fn card(&self) -> String {
        self.card.recv_timeout(WITHIN).expect("the card moves")
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

enum Callback {
    Ready { reply: String, props: PropMap, exchange: String, auto_start: bool },
    Done { auto_start: bool },
}

/// A fake gcr client (`GcrSystemPrompt`): its own connection, a callback object it serves, and the
/// client side of the secret exchange.
struct Client {
    channel: Channel,
    name: String,
    path: String,
    exchange: Exchange,
}

fn connect(bus: &PrivateBus) -> Channel {
    let mut channel = Channel::open_private(&bus.address).unwrap();
    channel.register().unwrap();
    channel
}

fn bus_call(member: &str) -> Message {
    Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", member).unwrap()
}

impl Client {
    fn new(bus: &PrivateBus, n: u32) -> Client {
        let channel = connect(bus);
        let name = channel.unique_name().unwrap().to_owned();
        Client { channel, name, path: format!("/org/gnome/keyring/Prompt/p{n}"), exchange: Exchange::new() }
    }

    fn prompter(&self, member: &str) -> Message {
        Message::new_method_call(SYSTEM_PROMPTER, PROMPTER_PATH, PROMPTER_IFACE, member).unwrap()
    }

    fn call(&self, m: Message) -> Result<Message, String> {
        self.channel.send_with_reply_and_block(m, WITHIN).map_err(|e| e.name().unwrap_or("none").to_owned())
    }

    fn callback_path(&self) -> dbus::Path<'static> {
        dbus::Path::new(self.path.clone()).unwrap()
    }

    fn begin(&self) -> Result<(), String> {
        self.call(self.prompter("BeginPrompting").append1(self.callback_path())).map(drop)
    }

    fn stop(&self) -> Result<(), String> {
        self.call(self.prompter("StopPrompting").append1(self.callback_path())).map(drop)
    }

    fn perform_with(&self, kind: &str, props: PropMap, exchange: String) -> Result<(), String> {
        self.call(self.prompter("PerformPrompt").append3(self.callback_path(), kind, props).append1(exchange)).map(drop)
    }

    /// The reply to the call sent with `serial`: `Ok` or the error's name.
    fn reply_to(&self, serial: u32) -> Result<(), String> {
        let end = Instant::now() + WITHIN;
        loop {
            while let Some(mut m) = self.channel.pop_message() {
                if m.get_reply_serial() == Some(serial) {
                    return m.as_result().map(drop).map_err(|e| e.name().unwrap_or("none").to_owned());
                }
            }
            assert!(Instant::now() < end, "a reply within {WITHIN:?}");
            self.channel.read_write(Some(Duration::from_millis(20))).unwrap();
        }
    }

    fn perform(&self, kind: &str, props: PropMap) -> Result<(), String> {
        self.perform_with(kind, props, self.exchange.begin())
    }

    /// The next call on its callback, answered as gcr's client does; `None` within `within`.
    fn callback_within(&self, within: Duration) -> Option<Callback> {
        let end = Instant::now() + within;
        loop {
            while let Some(m) = self.channel.pop_message() {
                let ours = m.msg_type() == MessageType::MethodCall
                    && m.path().is_some_and(|p| *p == *self.path)
                    && m.interface().is_some_and(|i| &*i == CALLBACK_IFACE);
                if !ours {
                    continue;
                }
                self.channel.send(m.method_return()).unwrap();
                self.channel.flush();
                let auto_start = m.get_auto_start();
                return Some(match m.member().as_deref() {
                    Some("PromptReady") => {
                        let (reply, props, exchange): (String, PropMap, String) = m.read3().unwrap();
                        Callback::Ready { reply, props, exchange, auto_start }
                    }
                    Some("PromptDone") => Callback::Done { auto_start },
                    other => panic!("an unknown callback {other:?}"),
                });
            }
            let now = Instant::now();
            if now >= end {
                return None;
            }
            self.channel.read_write(Some((end - now).min(Duration::from_millis(20)))).unwrap();
        }
    }

    fn callback(&self) -> Callback {
        self.callback_within(WITHIN).expect("a callback call")
    }

    /// The next `PromptReady`: its reply and properties; the prompter's key goes to the exchange.
    fn ready(&mut self) -> (String, PropMap, String) {
        match self.callback() {
            Callback::Ready { reply, props, exchange, auto_start } => {
                assert!(!auto_start, "PromptReady is sent with NO_AUTO_START");
                assert!(self.exchange.receive(&exchange), "a readable exchange");
                (reply, props, exchange)
            }
            Callback::Done { .. } => panic!("PromptDone instead of PromptReady"),
        }
    }

    fn done(&self) {
        match self.callback() {
            Callback::Done { auto_start } => assert!(!auto_start, "PromptDone is sent with NO_AUTO_START"),
            Callback::Ready { .. } => panic!("PromptReady instead of PromptDone"),
        }
    }

    /// The password the prompter's reply carries.
    fn open(&self, exchange: &str) -> String {
        let mut secret = Secret::new();
        assert!(self.exchange.open(exchange, &mut secret), "the exchange opens");
        String::from_utf8(secret.bytes().to_vec()).unwrap()
    }
}

fn props(pairs: &[(&str, &str)]) -> PropMap {
    pairs.iter().map(|(k, v)| (k.to_string(), Variant(Box::new(v.to_string()) as Box<dyn RefArg>))).collect()
}

fn owner(channel: &Channel, name: &str) -> Option<String> {
    channel.send_with_reply_and_block(bus_call("GetNameOwner").append1(name), WITHIN).ok()?.read1().ok()
}

fn field<'a>(exchange: &'a str, key: &str) -> Option<&'a str> {
    exchange.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
}

fn bool_prop(props: &PropMap, key: &str) -> Option<bool> {
    props.get(key)?.0.as_any().downcast_ref::<bool>().copied()
}

fn int_prop(props: &PropMap, key: &str) -> Option<i32> {
    props.get(key)?.0.as_any().downcast_ref::<i32>().copied()
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn owns_both_names() {
    let bus = PrivateBus::start("names");
    let _service = Service::start(&bus.address);
    let peer = connect(&bus);
    let system = owner(&peer, SYSTEM_PROMPTER).expect("SystemPrompter has an owner");
    assert_eq!(owner(&peer, PRIVATE_PROMPTER), Some(system), "one prompter behind both names");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_name_held_elsewhere_fails_connect() {
    let bus = PrivateBus::start("held");
    let holder = connect(&bus);
    // Flags 0: the holder does not allow replacement.
    let taken: u32 =
        holder.send_with_reply_and_block(bus_call("RequestName").append2(SYSTEM_PROMPTER, 0u32), WITHIN).unwrap().read1().unwrap();
    assert_eq!(taken, 1);
    assert_eq!(Bus::connect(Some(&bus.address)).err(), Some(ConnectError::NameTaken), "never queued behind another prompter");
    assert_eq!(owner(&holder, PRIVATE_PROMPTER), None, "and holds nothing once refused");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn begin_gets_prompt_ready_with_a_public_key() {
    let bus = PrivateBus::start("begin");
    let _service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    assert_eq!(a.begin(), Ok(()));
    let (reply, props, exchange) = a.ready();
    assert_eq!(reply, "");
    assert!(props.is_empty());
    assert!(exchange.starts_with("[sx-aes-1]\npublic="), "the prompter's public key");
    assert_eq!(field(&exchange, "secret"), None);
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn unlock_with_password_reaches_the_client() {
    let bus = PrivateBus::start("unlock");
    let service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    a.begin().unwrap();
    a.ready();
    assert_eq!(a.perform("password", props(&[("title", "Unlock Login"), ("description", "The login keyring")])), Ok(()));
    assert_eq!(service.card(), "show Unlock Login");
    service.answer(Answer::Password, "pässwd");
    let (reply, props, exchange) = a.ready();
    assert_eq!(reply, "yes");
    assert_eq!(bool_prop(&props, "choice-chosen"), Some(false));
    assert_eq!(int_prop(&props, "password-strength"), Some(1));
    assert_eq!(a.open(&exchange), "pässwd");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn wrong_then_right() {
    let bus = PrivateBus::start("retry");
    let service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    a.begin().unwrap();
    a.ready();
    a.perform("password", props(&[("title", "Unlock Login")])).unwrap();
    assert_eq!(service.card(), "show Unlock Login");
    service.answer(Answer::Password, "wrong");
    let (_, _, exchange) = a.ready();
    assert_eq!(a.open(&exchange), "wrong");
    a.perform("password", props(&[("warning", "The password was wrong")])).unwrap();
    assert_eq!(service.card(), "update The password was wrong", "the same card, never a second one");
    service.answer(Answer::Password, "pässwd");
    let (reply, _, exchange) = a.ready();
    assert_eq!(reply, "yes");
    assert_eq!(a.open(&exchange), "pässwd");
    assert_eq!(a.stop(), Ok(()));
    a.done();
    assert_eq!(service.card(), "hide");
    assert_eq!(service.card(), "idle");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn cancel_gives_no() {
    let bus = PrivateBus::start("cancel");
    let service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    a.begin().unwrap();
    a.ready();
    a.perform("password", props(&[])).unwrap();
    assert_eq!(service.card(), "show -");
    service.answer(Answer::Cancelled, "");
    let (reply, props, exchange) = a.ready();
    assert_eq!(reply, "no");
    assert_eq!(bool_prop(&props, "choice-chosen"), Some(false));
    assert_eq!(int_prop(&props, "password-strength"), None);
    assert_eq!(field(&exchange, "secret"), None, "a no carries no secret");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn stop_gives_prompt_done() {
    let bus = PrivateBus::start("stop");
    let service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    a.begin().unwrap();
    a.ready();
    a.perform("confirm", props(&[("title", "Confirm")])).unwrap();
    assert_eq!(service.card(), "show Confirm");
    assert_eq!(a.stop(), Ok(()));
    a.done();
    assert_eq!(service.card(), "hide");
    assert_eq!(service.card(), "idle");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn second_client_waits() {
    let bus = PrivateBus::start("waits");
    let _service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    let mut b = Client::new(&bus, 2);
    a.begin().unwrap();
    a.ready();
    assert_eq!(b.begin(), Ok(()), "queued, and told so at once");
    assert!(b.callback_within(QUIET).is_none(), "nothing for the second client while the first prompts");
    a.stop().unwrap();
    a.done();
    let (reply, _, _) = b.ready();
    assert_eq!(reply, "");
}

/// A monitor of the bus (BecomeMonitor): the callback calls and the owner changes, in the order
/// the bus routed them.
fn monitor(bus: &PrivateBus) -> Channel {
    let channel = connect(bus);
    let rules = vec![
        format!("type='method_call',interface='{CALLBACK_IFACE}'"),
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged'".to_owned(),
    ];
    let m = Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.Monitoring", "BecomeMonitor")
        .unwrap()
        .append2(rules, 0u32);
    channel.send_with_reply_and_block(m, WITHIN).expect("a monitor");
    channel
}

/// What the monitor saw: `call <destination> <member>` or `gone <name>`.
fn seen(monitor: &Channel) -> Vec<String> {
    let _ = monitor.read_write(Some(Duration::from_millis(100)));
    let mut out = Vec::new();
    while let Some(m) = monitor.pop_message() {
        match m.msg_type() {
            MessageType::MethodCall => {
                out.push(format!("call {} {}", m.destination().as_deref().unwrap_or("-"), m.member().as_deref().unwrap_or("-")));
            }
            MessageType::Signal => {
                if let Ok((name, _, new)) = m.read3::<&str, &str, &str>()
                    && new.is_empty()
                {
                    out.push(format!("gone {name}"));
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn caller_vanishing_drops_its_prompt() {
    let bus = PrivateBus::start("vanish");
    let service = Service::start(&bus.address);
    let watch = monitor(&bus);
    let mut a = Client::new(&bus, 1);
    let mut b = Client::new(&bus, 2);
    a.begin().unwrap();
    a.ready();
    a.perform("password", props(&[("title", "Unlock Login")])).unwrap();
    assert_eq!(service.card(), "show Unlock Login");
    b.begin().unwrap();
    let a_name = a.name.clone();
    drop(a);
    assert_eq!(service.card(), "hide", "the card of a caller that left closes");
    let (reply, _, _) = b.ready();
    assert_eq!(reply, "");
    let seen = seen(&watch);
    let gone = seen.iter().position(|s| *s == format!("gone {a_name}")).expect("the monitor saw the caller leave");
    assert!(seen[..gone].contains(&format!("call {a_name} PromptReady")), "the monitor sees the callbacks: {seen:?}");
    assert!(seen[gone..].iter().all(|s| !s.starts_with(&format!("call {a_name} "))), "nothing sent to the caller after it left: {seen:?}");
    assert!(seen[gone..].contains(&format!("call {} PromptReady", b.name)));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_vanished_caller_and_a_call_in_one_read_keep_their_answers() {
    // The departure and another caller's refused call reach the prompter in one `read`: the
    // departure answers nothing, and the refusal still goes to its own call.
    let bus = PrivateBus::start("one-read");
    let service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    let b = Client::new(&bus, 2);
    a.begin().unwrap();
    a.ready();
    service.hold();
    drop(a);
    let serial =
        b.channel.send(b.prompter("PerformPrompt").append3(b.callback_path(), "password", props(&[])).append1(b.exchange.begin())).unwrap();
    b.channel.flush();
    std::thread::sleep(QUIET);
    service.resume();
    assert_eq!(b.reply_to(serial), Err(FAILED.to_owned()), "not begun: refused, whatever came before it");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn a_caller_gone_before_its_watch_is_dropped() {
    // The caller leaves right after BeginPrompting, before the prompter's owner watch can see it:
    // the owner check that follows the watch catches it, as g_bus_watch_name does.
    let bus = PrivateBus::start("early");
    let _service = Service::start(&bus.address);
    let a = Client::new(&bus, 1);
    let mut b = Client::new(&bus, 2);
    a.channel.send(a.prompter("BeginPrompting").append1(a.callback_path())).unwrap();
    a.channel.flush();
    drop(a);
    b.begin().unwrap();
    // B is either queued behind A until A is found gone, or active at once: either way, it prompts.
    let (reply, _, _) = b.ready();
    assert_eq!(reply, "");
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn errors_are_the_ones_gcr_sends() {
    let bus = PrivateBus::start("errors");
    let _service = Service::start(&bus.address);
    let mut a = Client::new(&bus, 1);
    let b = Client::new(&bus, 2);
    // gcr-system-prompter.c l. 772-778: a second BeginPrompting of a callback.
    a.begin().unwrap();
    assert_eq!(a.begin(), Err(FAILED.to_owned()));
    a.ready();
    // l. 889-893: PerformPrompt from a callback that is not active.
    assert_eq!(b.perform("password", props(&[])), Err(FAILED.to_owned()));
    // l. 936-942: a type that is neither password nor confirm.
    assert_eq!(a.perform("secret", props(&[])), Err(INVALID_ARGS.to_owned()));
    // l. 913-919: an exchange that cannot be read.
    assert_eq!(a.perform_with("password", props(&[]), "[sx-aes-1]\npublic=AQ==\n".to_owned()), Err(INVALID_ARGS.to_owned()));
    // l. 895-899: PerformPrompt while the card already asks.
    a.perform("password", props(&[])).unwrap();
    assert_eq!(a.perform("password", props(&[])), Err(FAILED.to_owned()));
    // StopPrompting of a callback the prompter does not know answers nothing but success (`prompter_method_stop_prompting`).
    assert_eq!(b.stop(), Ok(()));
}

#[test]
#[ignore = "private dbus-daemon (nix develop)"]
fn introspection_and_ping_are_answered() {
    let bus = PrivateBus::start("introspect");
    let _service = Service::start(&bus.address);
    let a = Client::new(&bus, 1);
    let m = Message::new_method_call(SYSTEM_PROMPTER, PROMPTER_PATH, "org.freedesktop.DBus.Introspectable", "Introspect").unwrap();
    let xml: String = a.call(m).unwrap().read1().unwrap();
    assert!(xml.contains(PROMPTER_IFACE));
    let ping = Message::new_method_call(SYSTEM_PROMPTER, PROMPTER_PATH, "org.freedesktop.DBus.Peer", "Ping").unwrap();
    assert!(a.call(ping).is_ok());
}
