use super::*;
use dbus::arg::ArgType;

const OWNER: &str = ":1.42";
const HCI: &str = "/org/bluez/hci0";
const DEV: &str = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_01";

fn signatures(m: &Message) -> Vec<String> {
    let mut it = m.iter_init();
    let mut out = Vec::new();
    while it.arg_type() != ArgType::Invalid {
        out.push(it.signature().to_string());
        it.next();
    }
    out
}

#[test]
fn message_shapes() {
    let props = "org.freedesktop.DBus.Properties";
    let rows: [(ActCall, &str, &str, &str, &[&str]); 9] = [
        (ActCall::Powered { adapter: HCI.into(), on: true }, HCI, props, "Set", &["s", "s", "v"]),
        (ActCall::Trusted { device: DEV.into() }, DEV, props, "Set", &["s", "s", "v"]),
        (ActCall::StartDiscovery { adapter: HCI.into() }, HCI, "org.bluez.Adapter1", "StartDiscovery", &[]),
        (ActCall::StopDiscovery { adapter: HCI.into() }, HCI, "org.bluez.Adapter1", "StopDiscovery", &[]),
        (ActCall::RemoveDevice { adapter: HCI.into(), device: DEV.into() }, HCI, "org.bluez.Adapter1", "RemoveDevice", &["o"]),
        (ActCall::Connect { device: DEV.into() }, DEV, "org.bluez.Device1", "Connect", &[]),
        (ActCall::Disconnect { device: DEV.into() }, DEV, "org.bluez.Device1", "Disconnect", &[]),
        (ActCall::Pair { device: DEV.into() }, DEV, "org.bluez.Device1", "Pair", &[]),
        (ActCall::CancelPairing { device: DEV.into() }, DEV, "org.bluez.Device1", "CancelPairing", &[]),
    ];
    for (call, path, interface, member, sig) in rows {
        let m = message(&call, OWNER).unwrap();
        assert_eq!(
            (m.destination().as_deref(), m.path().as_deref(), m.interface().as_deref(), m.member().as_deref()),
            (Some(OWNER), Some(path), Some(interface), Some(member)),
            "{call:?}"
        );
        assert_eq!(signatures(&m), sig, "{call:?}");
        assert!(!m.get_auto_start(), "{call:?}: never starts BlueZ");
        assert!(!m.get_no_reply(), "{call:?}: its answer is read");
        assert_eq!(call.method().name(), member);
    }
    let off = message(&ActCall::Powered { adapter: HCI.into(), on: false }, OWNER).unwrap();
    let (i, p, v) = off.read3::<&str, &str, Variant<bool>>().unwrap();
    assert_eq!((i, p, v.0), ("org.bluez.Adapter1", "Powered", false));
    let trusted = message(&ActCall::Trusted { device: DEV.into() }, OWNER).unwrap();
    let (i, p, v) = trusted.read3::<&str, &str, Variant<bool>>().unwrap();
    assert_eq!((i, p, v.0), ("org.bluez.Device1", "Trusted", true));
    let removed = message(&ActCall::RemoveDevice { adapter: HCI.into(), device: DEV.into() }, OWNER).unwrap();
    assert_eq!(&*removed.read1::<Path>().unwrap(), DEV);
    assert!(message(&ActCall::Connect { device: "not a path".into() }, OWNER).is_none(), "refused, no panic");
}

#[test]
fn act_method_names_pinned() {
    let names: Vec<&str> = ActMethod::ALL.iter().map(|m| m.name()).collect();
    assert_eq!(
        names,
        [
            "GetNameOwner",
            "Set",
            "StartDiscovery",
            "StopDiscovery",
            "RemoveDevice",
            "Connect",
            "Disconnect",
            "Pair",
            "CancelPairing",
            "RegisterAgent",
            "UnregisterAgent"
        ]
    );
    let interfaces: Vec<&str> = ActMethod::ALL.iter().map(|m| m.interface()).collect();
    assert_eq!(
        interfaces,
        [
            "org.freedesktop.DBus",
            "org.freedesktop.DBus.Properties",
            "org.bluez.Adapter1",
            "org.bluez.Adapter1",
            "org.bluez.Adapter1",
            "org.bluez.Device1",
            "org.bluez.Device1",
            "org.bluez.Device1",
            "org.bluez.Device1",
            "org.bluez.AgentManager1",
            "org.bluez.AgentManager1"
        ]
    );
    let d = || DEV.to_string();
    let words: Vec<&str> = [
        ActCall::Powered { adapter: HCI.into(), on: true },
        ActCall::Trusted { device: d() },
        ActCall::StartDiscovery { adapter: HCI.into() },
        ActCall::StopDiscovery { adapter: HCI.into() },
        ActCall::RemoveDevice { adapter: HCI.into(), device: d() },
        ActCall::Connect { device: d() },
        ActCall::Disconnect { device: d() },
        ActCall::Pair { device: d() },
        ActCall::CancelPairing { device: d() },
    ]
    .iter()
    .map(ActCall::word)
    .collect();
    assert_eq!(words, ["power", "trust", "discovery", "discovery stop", "forget", "connect", "disconnect", "pair", "cancel pairing"]);
}

#[test]
fn gone_is_told_from_a_remote_error() {
    for gone in ["ServiceUnknown", "NameHasNoOwner", "Disconnected"] {
        assert_eq!(act_error(&format!("org.freedesktop.DBus.Error.{gone}")), ActError::Gone, "{gone}");
    }
    for kept in [
        "org.freedesktop.DBus.Error.NoReply",
        "org.bluez.Error.AlreadyConnected",
        "org.bluez.Error.Failed",
        "org.freedesktop.DBus.Error.AccessDenied",
        "org.freedesktop.DBus.Error.UnknownObject",
    ] {
        assert_eq!(act_error(kept), ActError::Remote(kept.into()));
    }
}

/// A `NoReply` is a remote error only while the same unique name still
/// owns `org.bluez`; gone or replaced, the action ends silently.
#[test]
fn a_no_reply_is_gone_unless_the_same_owner_is_still_there() {
    assert_eq!(rechecked(Some(":1.7"), Some(":1.7")), ActError::Remote(NO_REPLY.into()), "a timeout");
    assert_eq!(rechecked(Some(":1.7"), None), ActError::Gone, "BlueZ left without replying");
    assert_eq!(rechecked(Some(":1.7"), Some(":1.9")), ActError::Gone, "another bluetoothd now");
    assert_eq!(rechecked(None, Some(":1.7")), ActError::Gone, "no owner known: nothing to compare");
}

const BLUEZ: &str = ":1.7";

fn agent_call(member: &str) -> Message {
    let mut m = Message::new_method_call(":1.99", AGENT_PATH, "org.bluez.Agent1", member).unwrap();
    m.set_sender(Some(BLUEZ.into()));
    m.set_serial(41);
    m
}

fn dev() -> Path<'static> {
    Path::from(DEV)
}

#[test]
fn agent_request_decodes_each_member() {
    use AgentRequest::*;
    let d = || DEV.to_string();
    let rows: Vec<(Message, AgentRequest)> = vec![
        (agent_call("DisplayPasskey").append3(dev(), 482_913u32, 0u16), DisplayPasskey { device: d(), passkey: 482_913 }),
        (agent_call("DisplayPinCode").append2(dev(), "0000"), DisplayPinCode { device: d(), pincode: "0000".into() }),
        (agent_call("RequestConfirmation").append2(dev(), 7u32), RequestConfirmation { device: d(), passkey: 7 }),
        (agent_call("RequestAuthorization").append1(dev()), RequestAuthorization { device: d() }),
        (agent_call("RequestPinCode").append1(dev()), RequestPinCode { device: d() }),
        (agent_call("RequestPasskey").append1(dev()), RequestPasskey { device: d() }),
        (agent_call("AuthorizeService").append2(dev(), "0000110b-0000-1000-8000-00805f9b34fb"), AuthorizeService { device: d() }),
        (agent_call("Cancel"), Cancel),
        (agent_call("Release"), Release),
    ];
    for (m, want) in rows {
        assert_eq!(agent_request(&m), Some(want));
    }
    assert_eq!(agent_request(&agent_call("DisplayPasskey").append1(dev())), None, "missing arguments");
    assert_eq!(agent_request(&agent_call("RequestConfirmation").append2("not o", 7u32)), None, "wrong signature");
    assert_eq!(agent_request(&agent_call("Explode")), None);
}

#[test]
fn screen_answers_only_bluez_at_the_agent_path() {
    let owner = Some(BLUEZ);
    let confirm = || agent_call("RequestConfirmation").append2(dev(), 482_913u32);
    assert_eq!(screen(&confirm(), owner), Screen::Deliver(AgentRequest::RequestConfirmation { device: DEV.into(), passkey: 482_913 }));
    assert_eq!(screen(&agent_call("Cancel"), owner), Screen::AckAndDeliver(AgentRequest::Cancel));
    assert_eq!(screen(&agent_call("Release"), owner), Screen::AckAndDeliver(AgentRequest::Release));
    let mut stranger = confirm();
    stranger.set_sender(Some(":1.100".into()));
    assert_eq!(screen(&stranger, owner), Screen::Refuse(ACCESS_DENIED));
    assert_eq!(screen(&confirm(), None), Screen::Refuse(ACCESS_DENIED), "owner unknown: nobody is BlueZ");
    let mut elsewhere = Message::new_method_call(":1.99", "/org/alpheus/other", "org.bluez.Agent1", "Cancel").unwrap();
    elsewhere.set_sender(Some(BLUEZ.into()));
    assert_eq!(screen(&elsewhere, owner), Screen::Refuse(UNKNOWN_METHOD));
    let mut introspect = Message::new_method_call(":1.99", AGENT_PATH, "org.freedesktop.DBus.Introspectable", "Introspect").unwrap();
    introspect.set_sender(Some(BLUEZ.into()));
    assert_eq!(screen(&introspect, owner), Screen::Refuse(UNKNOWN_METHOD));
    assert_eq!(screen(&agent_call("Explode"), owner), Screen::Refuse(UNKNOWN_METHOD));
}

#[test]
fn bad_passkey_rejected() {
    let owner = Some(BLUEZ);
    assert_eq!(screen(&agent_call("DisplayPasskey").append3(dev(), 1_000_000u32, 0u16), owner), Screen::Refuse(REJECTED));
    assert_eq!(screen(&agent_call("RequestConfirmation").append2(dev(), 1_000_000u32), owner), Screen::Refuse(REJECTED));
    assert!(matches!(screen(&agent_call("RequestConfirmation").append2(dev(), 999_999u32), owner), Screen::Deliver(_)));
}

#[test]
fn pin_capped_and_cleaned() {
    let m = agent_call("DisplayPinCode").append2(dev(), "\u{202e}12\u{7}34567890123456789XYZ");
    assert_eq!(agent_request(&m), Some(AgentRequest::DisplayPinCode { device: DEV.into(), pincode: "1234567890123456".into() }));
}

#[test]
fn a_held_call_is_taken_once() {
    let mut held = VecDeque::new();
    hold(&mut held, AgentId(1), agent_call("Cancel"));
    hold(&mut held, AgentId(2), agent_call("Cancel"));
    assert!(take(&mut held, AgentId(1)).is_some());
    assert!(take(&mut held, AgentId(1)).is_none(), "already answered");
    assert!(take(&mut held, AgentId(9)).is_none(), "unknown");
    assert_eq!(held.iter().map(|(id, _)| id.0).collect::<Vec<_>>(), [2]);
}

#[test]
fn at_most_four_agent_calls_are_held() {
    let mut held = VecDeque::new();
    for serial in 1..=4 {
        assert!(hold(&mut held, AgentId(serial), agent_call("Cancel")).is_none());
    }
    let evicted = hold(&mut held, AgentId(5), agent_call("Cancel"));
    assert!(evicted.is_some());
    assert_eq!(held.iter().map(|(id, _)| id.0).collect::<Vec<_>>(), [2, 3, 4, 5]);
}

fn ids(held: &VecDeque<(AgentId, Message)>) -> Vec<u32> {
    held.iter().map(|(id, _)| id.0).collect()
}

/// BlueZ sends `DisplayPasskey` expecting no reply: told to the panel, never held, so it never
/// evicts a held call that needs its answer.
#[test]
fn a_call_expecting_no_reply_is_never_held() {
    let mut held = VecDeque::new();
    for serial in 1..=4 {
        hold(&mut held, AgentId(serial), agent_call("RequestConfirmation"));
    }
    let mut shown = agent_call("DisplayPasskey");
    shown.set_no_reply(true);
    let request = AgentRequest::DisplayPasskey { device: DEV.into(), passkey: 1 };
    let (answers, told) = route(&mut held, AgentId(5), shown, Screen::Deliver(request.clone()));
    assert!(answers.is_empty(), "nothing evicted, nothing answered");
    assert_eq!(told, Some(request));
    assert_eq!(ids(&held), [1, 2, 3, 4]);
    let (answers, _) = route(&mut held, AgentId(6), agent_call("RequestConfirmation"), Screen::Deliver(AgentRequest::Cancel));
    assert_eq!(answers.iter().map(|(_, o)| *o).collect::<Vec<_>>(), [Err(REJECTED)], "a fifth that needs a reply evicts the oldest");
    assert_eq!(ids(&held), [2, 3, 4, 6]);
}

/// BlueZ's `Cancel` ends its pending requests: the held calls are dropped, `Cancel` acknowledged.
#[test]
fn cancel_drops_the_held_calls() {
    let mut held = VecDeque::new();
    hold(&mut held, AgentId(1), agent_call("RequestConfirmation"));
    let (answers, told) = route(&mut held, AgentId(2), agent_call("Cancel"), Screen::AckAndDeliver(AgentRequest::Cancel));
    assert_eq!(answers.iter().map(|(_, o)| *o).collect::<Vec<_>>(), [Ok(())]);
    assert_eq!(told, Some(AgentRequest::Cancel));
    assert!(held.is_empty());
    hold(&mut held, AgentId(3), agent_call("RequestConfirmation"));
    route(&mut held, AgentId(4), agent_call("Release"), Screen::AckAndDeliver(AgentRequest::Release));
    assert_eq!(ids(&held), [3], "only a Cancel drops them");
    let (answers, told) = route(&mut held, AgentId(5), agent_call("Explode"), Screen::Refuse(UNKNOWN_METHOD));
    assert_eq!((answers.iter().map(|(_, o)| *o).collect::<Vec<_>>(), told), (vec![Err(UNKNOWN_METHOD)], None));
}

#[test]
fn answer_names_the_error() {
    let mut call = Message::new_method_call(":1.99", "/x", "org.example", "Do").unwrap();
    call.set_serial(41);
    let mut r = answer(&call, Err("org.freedesktop.DBus.Error.UnknownMethod"));
    assert_eq!((r.msg_type(), r.get_reply_serial()), (MessageType::Error, Some(41)));
    assert_eq!(r.as_result().unwrap_err().name(), Some("org.freedesktop.DBus.Error.UnknownMethod"));
    assert_eq!(answer(&call, Ok(())).msg_type(), MessageType::MethodReturn);
}
