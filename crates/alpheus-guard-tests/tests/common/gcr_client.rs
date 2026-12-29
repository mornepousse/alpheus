//! A fake gcr client (`GcrSystemPrompt`) for the tests of `alpheus-keyring-prompt`: its own
//! connection to a private bus, a callback object it serves, and the client side of the secret
//! exchange (the crate's own `Exchange`). Never a real gcr, keyring or password. Not a module of
//! `common` (whose `mod.rs` sits at its size ceiling): a test declares it with `#[path]`, as the
//! keyring crate's `private_bus.rs` does from its own crate.

#![allow(dead_code, reason = "a module shared by test binaries: each uses a part of it")]

use alpheus_card::secret::Secret;
use alpheus_keyring_prompt::wire::bus::{CALLBACK_IFACE, PROMPTER_IFACE, PROMPTER_PATH, SYSTEM_PROMPTER};
use alpheus_keyring_prompt::wire::exchange::Exchange;
use dbus::Message;
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::channel::Channel;
use dbus::message::MessageType;
use std::time::{Duration, Instant};

/// How long a call or a callback is waited for.
pub const WITHIN: Duration = Duration::from_secs(5);

pub enum Callback {
    Ready { reply: String, props: PropMap, exchange: String, auto_start: bool },
    Done { auto_start: bool },
}

/// A fake gcr client (`GcrSystemPrompt`): its own connection, a callback object it serves, and the
/// client side of the secret exchange.
pub struct Client {
    pub channel: Channel,
    pub name: String,
    pub path: String,
    pub exchange: Exchange,
}

/// A connection of the test's own to the bus at `address`.
pub fn connect(address: &str) -> Channel {
    let mut channel = Channel::open_private(address).unwrap();
    channel.register().unwrap();
    channel
}

pub fn bus_call(member: &str) -> Message {
    Message::new_method_call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", member).unwrap()
}

impl Client {
    /// A client on the bus at `address`; its callback object is `/org/gnome/keyring/Prompt/p<n>`.
    pub fn new(address: &str, n: u32) -> Client {
        let channel = connect(address);
        let name = channel.unique_name().unwrap().to_owned();
        Client { channel, name, path: format!("/org/gnome/keyring/Prompt/p{n}"), exchange: Exchange::new() }
    }

    pub fn prompter(&self, member: &str) -> Message {
        Message::new_method_call(SYSTEM_PROMPTER, PROMPTER_PATH, PROMPTER_IFACE, member).unwrap()
    }

    pub fn call(&self, m: Message) -> Result<Message, String> {
        self.channel.send_with_reply_and_block(m, WITHIN).map_err(|e| e.name().unwrap_or("none").to_owned())
    }

    pub fn callback_path(&self) -> dbus::Path<'static> {
        dbus::Path::new(self.path.clone()).unwrap()
    }

    pub fn begin(&self) -> Result<(), String> {
        self.call(self.prompter("BeginPrompting").append1(self.callback_path())).map(drop)
    }

    pub fn stop(&self) -> Result<(), String> {
        self.call(self.prompter("StopPrompting").append1(self.callback_path())).map(drop)
    }

    pub fn perform_with(&self, kind: &str, props: PropMap, exchange: String) -> Result<(), String> {
        self.call(self.prompter("PerformPrompt").append3(self.callback_path(), kind, props).append1(exchange)).map(drop)
    }

    /// The reply to the call sent with `serial`: `Ok` or the error's name.
    pub fn reply_to(&self, serial: u32) -> Result<(), String> {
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

    pub fn perform(&self, kind: &str, props: PropMap) -> Result<(), String> {
        self.perform_with(kind, props, self.exchange.begin())
    }

    /// The next call on its callback, answered as gcr's client does; `None` within `within`.
    pub fn callback_within(&self, within: Duration) -> Option<Callback> {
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

    pub fn callback(&self) -> Callback {
        self.callback_within(WITHIN).expect("a callback call")
    }

    /// The next `PromptReady`: its reply and properties; the prompter's key goes to the exchange.
    pub fn ready(&mut self) -> (String, PropMap, String) {
        match self.callback() {
            Callback::Ready { reply, props, exchange, auto_start } => {
                assert!(!auto_start, "PromptReady is sent with NO_AUTO_START");
                assert!(self.exchange.receive(&exchange), "a readable exchange");
                (reply, props, exchange)
            }
            Callback::Done { .. } => panic!("PromptDone instead of PromptReady"),
        }
    }

    pub fn done(&self) {
        match self.callback() {
            Callback::Done { auto_start } => assert!(!auto_start, "PromptDone is sent with NO_AUTO_START"),
            Callback::Ready { .. } => panic!("PromptReady instead of PromptDone"),
        }
    }

    /// The password the prompter's reply carries.
    pub fn open(&self, exchange: &str) -> String {
        let mut secret = Secret::new();
        assert!(self.exchange.open(exchange, &mut secret), "the exchange opens");
        String::from_utf8(secret.bytes().to_vec()).unwrap()
    }
}

pub fn props(pairs: &[(&str, &str)]) -> PropMap {
    pairs.iter().map(|(k, v)| (k.to_string(), Variant(Box::new(v.to_string()) as Box<dyn RefArg>))).collect()
}

pub fn owner(channel: &Channel, name: &str) -> Option<String> {
    channel.send_with_reply_and_block(bus_call("GetNameOwner").append1(name), WITHIN).ok()?.read1().ok()
}

pub fn field<'a>(exchange: &'a str, key: &str) -> Option<&'a str> {
    exchange.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
}

pub fn bool_prop(props: &PropMap, key: &str) -> Option<bool> {
    props.get(key)?.0.as_any().downcast_ref::<bool>().copied()
}

pub fn int_prop(props: &PropMap, key: &str) -> Option<i32> {
    props.get(key)?.0.as_any().downcast_ref::<i32>().copied()
}
