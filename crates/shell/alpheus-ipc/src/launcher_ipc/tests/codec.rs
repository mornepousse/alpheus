//! The launcher's codec: every request and reply round trips, every cap is checked as it is read.

use crate::displays::wire::MAX_OUTPUTS_BODY;
use crate::launcher_ipc::client::exchange;
use crate::launcher_ipc::decode::{RequestDecoder, decode_reply};
use crate::launcher_ipc::dmenu_flags::DmenuFlags;
use crate::launcher_ipc::encode::{encode_reply, encode_request};
use crate::launcher_ipc::error::IpcError;
use crate::launcher_ipc::limits::{
    MAGIC, MAX_DMENU_BYTES, MAX_ERROR, MAX_FEATURE_BODY, MAX_HEADER, MAX_LINES, MAX_NOTES_APPEND, MAX_PROMPT, MAX_SETTINGS_BODY,
    MAX_SHIELD_BODY, REPLY_TIMEOUT, STATUS_TIMEOUT,
};
use crate::launcher_ipc::lines::{numbered_lines, split_lines};
use crate::launcher_ipc::reply::Reply;
use crate::launcher_ipc::request::Request;
use crate::launcher_ipc::scrub::{wipe, zero};
use crate::launcher_ipc::socket::socket_path;
use crate::launcher_ipc::verbs::bar::BarVerb;
use crate::launcher_ipc::verbs::capture::CaptureVerb;
use crate::launcher_ipc::verbs::center::then::CenterThen;
use crate::launcher_ipc::verbs::center::{CenterAsk, center_tab_ok, center_word_ok};
use crate::launcher_ipc::verbs::dnd::DndVerb;
use crate::launcher_ipc::verbs::dnd_end::{DND_MAX_SECS, DND_MIN_SECS, DndEnd};
use crate::launcher_ipc::verbs::night_set::NightSet;
use crate::launcher_ipc::verbs::osd::OsdVerb;
use crate::launcher_ipc::verbs::osd_show::OsdShow;
use crate::launcher_ipc::verbs::popup::PopupVerb;
use crate::launcher_ipc::verbs::quick::QuickVerb;
use crate::launcher_ipc::verbs::settings::SettingsVerb;
use crate::launcher_ipc::verbs::shield::ShieldVerb;
use crate::launcher_ipc::verbs::timer::{TIMER_MAX_SECS, TIMER_MIN_SECS, TimerVerb};
use crate::launcher_ipc::verbs::wallpaper::WallpaperVerb;
use alpheus_common::settings::keys::page::Page;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

fn requests() -> Vec<Request> {
    vec![
        Request::Toggle,
        Request::Close,
        Request::Dmenu { prompt: None, lines: vec![], flags: DmenuFlags::default() },
        Request::Dmenu { prompt: Some(String::new()), lines: vec!["one".into()], flags: DmenuFlags::default() },
        Request::Dmenu {
            prompt: Some("Target (IP / host): ".into()),
            lines: vec!["a b c".into(), "tab\there".into(), "cr\rinside".into(), "café ☕ 日本".into(), "  padded  ".into()],
            flags: DmenuFlags::default(),
        },
        Request::Dmenu {
            prompt: None,
            lines: vec!["a".into(), "b".into()],
            flags: DmenuFlags { index: true, password: false, visible: None, columns: false },
        },
        Request::Dmenu {
            prompt: Some("Key: ".into()),
            lines: vec![],
            flags: DmenuFlags { index: false, password: true, visible: None, columns: false },
        },
        Request::Dmenu {
            prompt: Some("x".into()),
            lines: vec!["l".into()],
            flags: DmenuFlags { index: true, password: true, visible: None, columns: false },
        },
        Request::Dmenu {
            prompt: None,
            lines: vec!["a".into(), "b".into(), "c".into()],
            flags: DmenuFlags { index: false, password: false, visible: Some(2), columns: false },
        },
        Request::Dmenu {
            prompt: Some("Go".into()),
            lines: vec!["a".into()],
            flags: DmenuFlags { index: true, password: false, visible: Some(0), columns: false },
        },
        Request::Dnd(DndVerb::On),
        Request::Dnd(DndVerb::Off),
        Request::Dnd(DndVerb::Toggle),
        Request::DndOn(DndEnd::For(1800)),
        Request::DndOn(DndEnd::Until(1_763_229_600)),
        Request::ClearNotifications,
        Request::FailedRefresh,
        Request::Osd(OsdVerb::Brightness),
        Request::OsdShow(OsdShow::Level { icon: None, percent: 70 }),
        Request::OsdShow(OsdShow::Level { icon: Some('B'), percent: 100 }),
        Request::OsdShow(OsdShow::Text { icon: Some('W'), label: "WireGuard".into(), word: "on".into() }),
        Request::OsdShow(OsdShow::Text { icon: None, label: "Monitor".into(), word: String::new() }),
        Request::Custom(crate::launcher_ipc::verbs::custom::CustomVerb::Set {
            id: "weather".into(),
            icon: Some('W'),
            text: "18°".into(),
            hue: Some(crate::launcher_ipc::verbs::custom::CustomHue::Cyan),
            tooltip: "Clear, wind 12 km/h".into(),
            ttl: Some(1800),
        }),
        Request::Custom(crate::launcher_ipc::verbs::custom::CustomVerb::Set {
            id: "nix_1-a".into(),
            icon: Some('N'),
            text: String::new(),
            hue: None,
            tooltip: String::new(),
            ttl: None,
        }),
        Request::Custom(crate::launcher_ipc::verbs::custom::CustomVerb::Clear { id: "weather".into() }),
        Request::Quick(QuickVerb::Top),
        Request::Quick(QuickVerb::Sound),
        Request::Quick(QuickVerb::Wifi),
        Request::Quick(QuickVerb::Bluetooth),
        Request::Timer(TimerVerb::Start(1500)),
        Request::Timer(TimerVerb::Popup),
        Request::Quick(QuickVerb::Vpn),
        Request::Quick(QuickVerb::Shield),
        Request::Quick(QuickVerb::Dnd),
        Request::Quick(QuickVerb::Battery),
        Request::Popup(PopupVerb::Media),
        Request::Popup(PopupVerb::Clock),
        Request::Calc,
        Request::Windows,
        Request::Notes,
        Request::NotesAppend("buy milk".into()),
        Request::Clipboard,
        Request::ClipboardClear,
        Request::Tools,
        Request::Kill,
        Request::Power,
        Request::Binds,
        Request::Outputs,
        Request::OutputsTry(String::new()),
        Request::OutputsTry("step\tDP-1\t1920x1080@60 0 0 1000 0\nstep\tHDMI-A-1\toff\n".into()),
        Request::OutputsTry("café ☕ 日本\n".into()),
        Request::OutputsKeep,
        Request::OutputsRevert,
        Request::Shield(ShieldVerb::On),
        Request::Shield(ShieldVerb::Off),
        Request::Shield(ShieldVerb::Toggle),
        Request::Shield(ShieldVerb::Status),
        Request::Shield(ShieldVerb::Allow),
        Request::Capture(CaptureVerb::Select),
        Request::Capture(CaptureVerb::AreaSave),
        Request::Capture(CaptureVerb::RecordArea),
        Request::Wallpaper(WallpaperVerb::Next),
        Request::Bar(BarVerb::Toggle),
        Request::Bar(BarVerb::Show),
        Request::Bar(BarVerb::Hide),
    ]
}

fn decode(bytes: &[u8]) -> Result<Option<Request>, IpcError> {
    RequestDecoder::new().feed(bytes)
}

#[test]
fn every_request_round_trips() {
    for r in requests() {
        assert_eq!(decode(&encode_request(&r)), Ok(Some(r.clone())), "{r:?}");
    }
}

/// `--binds`: one bare header word, decoded back to itself.
#[test]
fn binds_request_round_trips() {
    assert_eq!(encode_request(&Request::Binds), b"alpheus-launcher/1 binds\n");
    assert_eq!(decode(b"alpheus-launcher/1 binds\n"), Ok(Some(Request::Binds)));
}

#[test]
fn byte_by_byte_gives_the_same_request() {
    for r in requests() {
        let bytes = encode_request(&r);
        let mut d = RequestDecoder::new();
        for (i, b) in bytes.iter().enumerate() {
            let got = d.feed(std::slice::from_ref(b)).unwrap();
            if i + 1 < bytes.len() {
                assert_eq!(got, None, "{r:?} complete too early, at byte {i}");
            } else {
                assert_eq!(got, Some(r.clone()));
            }
        }
    }
}

#[test]
fn the_wire_format_is_the_documented_one() {
    assert_eq!(encode_request(&Request::Toggle), b"alpheus-launcher/1 toggle\n");
    assert_eq!(encode_request(&Request::Close), b"alpheus-launcher/1 close\n");
    assert_eq!(encode_request(&Request::Dnd(DndVerb::On)), b"alpheus-launcher/1 dnd on\n");
    assert_eq!(encode_request(&Request::Dnd(DndVerb::Off)), b"alpheus-launcher/1 dnd off\n");
    assert_eq!(encode_request(&Request::Dnd(DndVerb::Toggle)), b"alpheus-launcher/1 dnd toggle\n");
    assert_eq!(encode_request(&Request::ClearNotifications), b"alpheus-launcher/1 clear-notifications\n");
    assert_eq!(encode_request(&Request::FailedRefresh), b"alpheus-launcher/1 failed-refresh\n");
    assert_eq!(encode_request(&Request::Osd(OsdVerb::Brightness)), b"alpheus-launcher/1 osd brightness\n");
    assert_eq!(encode_request(&Request::Quick(QuickVerb::Top)), b"alpheus-launcher/1 quick\n");
    assert_eq!(encode_request(&Request::Quick(QuickVerb::Sound)), b"alpheus-launcher/1 quick sound\n");
    assert_eq!(encode_request(&Request::Quick(QuickVerb::Wifi)), b"alpheus-launcher/1 quick wifi\n");
    assert_eq!(encode_request(&Request::Quick(QuickVerb::Bluetooth)), b"alpheus-launcher/1 quick bluetooth\n");
    assert_eq!(encode_request(&Request::Quick(QuickVerb::Vpn)), b"alpheus-launcher/1 quick vpn\n");
    assert_eq!(encode_request(&Request::Calc), b"alpheus-launcher/1 calc\n");
    assert_eq!(encode_request(&Request::Windows), b"alpheus-launcher/1 windows\n");
    assert_eq!(encode_request(&Request::Notes), b"alpheus-launcher/1 notes\n");
    assert_eq!(encode_request(&Request::Clipboard), b"alpheus-launcher/1 clipboard\n");
    assert_eq!(encode_request(&Request::ClipboardClear), b"alpheus-launcher/1 clipboard-clear\n");
    assert_eq!(encode_request(&Request::Tools), b"alpheus-launcher/1 tools\n");
    assert_eq!(encode_request(&Request::Kill), b"alpheus-launcher/1 kill\n");
    assert_eq!(encode_request(&Request::Power), b"alpheus-launcher/1 power\n");
    assert_eq!(
        encode_request(&Request::Dmenu { prompt: None, lines: vec![], flags: DmenuFlags::default() }),
        b"alpheus-launcher/1 dmenu - 0\n"
    );
    let dmenu = Request::Dmenu { prompt: Some("Go: ".into()), lines: vec!["a".into(), "bé".into()], flags: DmenuFlags::default() };
    assert_eq!(encode_request(&dmenu), "alpheus-launcher/1 dmenu 4 5\nGo: a\nbé".as_bytes());
    let flagged = |index, password| Request::Dmenu {
        prompt: None,
        lines: vec!["a".into()],
        flags: DmenuFlags { index, password, visible: None, columns: false },
    };
    assert_eq!(encode_request(&flagged(true, false)), b"alpheus-launcher/1 dmenu - 1 index\na");
    assert_eq!(encode_request(&flagged(false, true)), b"alpheus-launcher/1 dmenu - 1 password\na");
    assert_eq!(encode_request(&flagged(true, true)), b"alpheus-launcher/1 dmenu - 1 index password\na");
    let visible = |index, visible| Request::Dmenu {
        prompt: None,
        lines: vec!["a".into()],
        flags: DmenuFlags { index, password: false, visible, columns: false },
    };
    assert_eq!(encode_request(&visible(false, Some(3))), b"alpheus-launcher/1 dmenu - 1 visible 3\na");
    assert_eq!(encode_request(&visible(true, Some(0))), b"alpheus-launcher/1 dmenu - 1 index visible 0\na");
    let columns = Request::Dmenu {
        prompt: None,
        lines: vec!["a\tb".into()],
        flags: DmenuFlags { visible: Some(1), columns: true, ..DmenuFlags::default() },
    };
    let bytes = encode_request(&columns);
    assert_eq!(bytes, b"alpheus-launcher/1 dmenu - 3 visible 1 columns\na\tb");
    assert_eq!(decode(&bytes).unwrap(), Some(columns));
    assert_eq!(encode_reply(&Reply::Index(Some(2))), b"index 2\n");
    assert_eq!(encode_reply(&Reply::Index(None)), b"index -\n");
    assert_eq!(encode_reply(&Reply::Done), b"done\n");
    assert_eq!(encode_reply(&Reply::Chosen("bé".into())), "chosen 3\nbé".as_bytes());
    assert_eq!(encode_reply(&Reply::Cancelled), b"cancelled\n");
    assert_eq!(encode_reply(&Reply::Busy), b"busy\n");
    assert_eq!(encode_reply(&Reply::Error("no".into())), b"error no\n");
}

#[test]
fn malformed_headers_are_refused() {
    for h in [
        &b"toggle\n"[..],
        b"alpheus-launcher/2 toggle\n",
        b"alpheus-launcher/1 open\n",
        b"alpheus-launcher/1\n",
        b"alpheus-launcher/1 toggle now\n",
        b"alpheus-launcher/1 calc now\n",
        b"alpheus-launcher/1 windows now\n",
        b"alpheus-launcher/1 notes now\n",
        b"alpheus-launcher/1 tools now\n",
        b"alpheus-launcher/1 kill now\n",
        b"alpheus-launcher/1 power now\n",
        b"alpheus-launcher/1 binds now\n",
        b"alpheus-launcher/1 clipboard now\n",
        b"alpheus-launcher/1 clipboard-clear now\n",
        b"alpheus-launcher/1  toggle\n",
        b"alpheus-launcher/1 dmenu x 3\n",
        b"alpheus-launcher/1 dmenu - -1\n",
        b"alpheus-launcher/1 dmenu - +3\n",
        b"alpheus-launcher/1 dmenu -\n",
        b"alpheus-launcher/1 dmenu - 1 2\n",
        b"\n",
        b"alpheus-launcher/1 \xff\n",
        b"alpheus-launcher/1 dnd\n",
        b"alpheus-launcher/1 dnd maybe\n",
        b"alpheus-launcher/1 dnd on now\n",
        b"alpheus-launcher/1 dnd  on\n",
        b"alpheus-launcher/1 clear-notifications now\n",
        b"alpheus-launcher/1 failed-refresh now\n",
        b"alpheus-launcher/1 osd\n",
        b"alpheus-launcher/1 osd volume\n",
        b"alpheus-launcher/1 osd brightness now\n",
        b"alpheus-launcher/1 osd  brightness\n",
        b"alpheus-launcher/1 quick volume\n",
        b"alpheus-launcher/1 quick sound now\n",
        b"alpheus-launcher/1 quick Sound\n",
        b"alpheus-launcher/1 quick Wifi\n",
        b"alpheus-launcher/1 quick wifi now\n",
        b"alpheus-launcher/1 dmenu - 0 indexes\n",
        b"alpheus-launcher/1 dmenu - 0 index index\n",
        b"alpheus-launcher/1 dmenu - 0 visible\n",
        b"alpheus-launcher/1 dmenu - 0 visible x\n",
        b"alpheus-launcher/1 dmenu - 0 visible -1\n",
        b"alpheus-launcher/1 dmenu - 0 visible 1234567890123\n",
        b"alpheus-launcher/1 dmenu - 0 visible 1 visible 2\n",
        b"alpheus-launcher/1 dmenu - 0 visible 1 index\n",
        b"alpheus-launcher/1 dmenu - 0 password password\n",
        b"alpheus-launcher/1 dmenu - 0 password index\n",
        b"alpheus-launcher/1 dmenu - 0  index\n",
        b"alpheus-launcher/1 dmenu - 0 index \n",
        b"alpheus-launcher/1 dmenu - 0 Index\n",
    ] {
        assert!(matches!(decode(h), Err(IpcError::Malformed(_))), "{:?} → {:?}", String::from_utf8_lossy(h), decode(h));
    }
}

/// A request from a client that knows no flags (the trailing words are optional) still reads,
/// as no flag: the header stays `alpheus-launcher/1`.
#[test]
fn a_dmenu_header_without_flags_still_decodes() {
    assert_eq!(
        decode(b"alpheus-launcher/1 dmenu - 3\na\nb"),
        Ok(Some(Request::Dmenu { prompt: None, lines: vec!["a".into(), "b".into()], flags: DmenuFlags::default() }))
    );
}

#[test]
fn bytes_after_a_whole_request_are_malformed() {
    assert!(matches!(decode(b"alpheus-launcher/1 toggle\nx"), Err(IpcError::Malformed(_))));
    assert!(matches!(decode(b"alpheus-launcher/1 dmenu - 1\nab"), Err(IpcError::Malformed(_))));
    assert!(matches!(decode(b"alpheus-launcher/1 dnd on\nx"), Err(IpcError::Malformed(_))));
    assert!(matches!(decode(b"alpheus-launcher/1 clear-notifications\nx"), Err(IpcError::Malformed(_))));
    assert!(matches!(decode(b"alpheus-launcher/1 osd brightness\nx"), Err(IpcError::Malformed(_))));
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(b"alpheus-launcher/1 close\n"), Ok(Some(Request::Close)));
    assert!(matches!(d.feed(b"x"), Err(IpcError::Malformed(_))), "a second message on the same connection");
}

#[test]
fn every_dnd_word_parses_back() {
    for v in DndVerb::ALL {
        assert_eq!(DndVerb::parse(v.word()), Some(v));
    }
    assert_eq!(DndVerb::parse("On"), None, "the words are exact");
    assert_eq!(DndVerb::parse(""), None);
}

#[test]
fn every_osd_word_parses_back() {
    for v in OsdVerb::ALL {
        assert_eq!(OsdVerb::parse(v.word()), Some(v));
    }
    assert_eq!(OsdVerb::parse("Brightness"), None, "the words are exact");
    assert_eq!(OsdVerb::parse("volume"), None, "volume is passive: no verb");
}

#[test]
fn every_quick_word_parses_back() {
    for v in QuickVerb::ALL {
        if let Some(w) = v.word() {
            assert_eq!(QuickVerb::parse(w), Some(v));
        }
    }
    assert_eq!(QuickVerb::Top.word(), None, "the bare verb");
    assert_eq!(QuickVerb::parse("Sound"), None, "the words are exact");
    assert_eq!(QuickVerb::parse("wifi"), Some(QuickVerb::Wifi), "the wifi word");
    assert_eq!(QuickVerb::parse("bluetooth"), Some(QuickVerb::Bluetooth), "the bluetooth word");
    assert_eq!(QuickVerb::parse("vpn"), Some(QuickVerb::Vpn), "the vpn word");
    assert_eq!(QuickVerb::ALL.len(), 8);
    for (w, v) in [("shield", QuickVerb::Shield), ("dnd", QuickVerb::Dnd), ("battery", QuickVerb::Battery)] {
        assert_eq!(QuickVerb::parse(w), Some(v), "{w}");
        assert_eq!(encode_request(&Request::Quick(v)), format!("alpheus-launcher/1 quick {w}\n").into_bytes());
    }
    assert_eq!(QuickVerb::parse("network"), None, "the Wi-Fi's word is wifi");
}

#[test]
fn a_header_without_end_is_refused_at_max_header() {
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(&[b'a'; MAX_HEADER]), Ok(None), "MAX_HEADER bytes may still be followed by '\\n'");
    assert_eq!(d.feed(b"a"), Err(IpcError::TooLarge("header")));
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(&vec![b'a'; 1 << 20]), Err(IpcError::TooLarge("header")));
    assert!(d.buffered() <= MAX_HEADER + 1, "{} bytes buffered", d.buffered());
}

#[test]
fn prompt_and_body_limits_are_checked_on_the_header() {
    let mut chunk = format!("{MAGIC} dmenu {} 0\n", MAX_PROMPT + 1).into_bytes();
    chunk.extend(vec![b'p'; 4096]);
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(&chunk), Err(IpcError::TooLarge("prompt")));
    assert!(d.buffered() <= MAX_HEADER, "{} bytes buffered", d.buffered());
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(format!("{MAGIC} dmenu - {}\n", MAX_DMENU_BYTES + 1).as_bytes()), Err(IpcError::TooLarge("dmenu input")));
    assert!(d.buffered() <= MAX_HEADER, "{} bytes buffered", d.buffered());
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(format!("{MAGIC} dmenu {MAX_PROMPT} {MAX_DMENU_BYTES}\n").as_bytes()), Ok(None), "the limits themselves pass");
}

#[test]
fn too_many_lines_are_refused_as_they_arrive() {
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(format!("{MAGIC} dmenu - {MAX_DMENU_BYTES}\n").as_bytes()), Ok(None));
    let chunk = b"x\n".repeat(1000);
    let mut result = Ok(None);
    for _ in 0..MAX_LINES / 1000 {
        result = d.feed(&chunk);
        if result.is_err() {
            break;
        }
    }
    assert_eq!(result, Err(IpcError::TooLarge("lines")));
    assert!(d.buffered() < 2 * MAX_LINES, "refused long before the 4 MiB body: {} bytes buffered", d.buffered());
}

#[test]
fn the_body_is_buffered_once_at_its_announced_size() {
    let (prompt, body) = ("Go: ", "x".repeat(1_000_000));
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(format!("{MAGIC} dmenu {} {}\n", prompt.len(), body.len()).as_bytes()), Ok(None));
    let mut rest = format!("{prompt}{body}").into_bytes();
    let last = rest.split_off(rest.len() - 1);
    for chunk in rest.chunks(64 * 1024) {
        assert_eq!(d.feed(chunk), Ok(None));
    }
    assert_eq!(d.buf.capacity(), prompt.len() + body.len(), "reserved once, never doubled");
    assert_eq!(d.feed(&last), Ok(Some(Request::Dmenu { prompt: Some(prompt.into()), lines: vec![body], flags: DmenuFlags::default() })));
}

#[test]
fn exactly_max_lines_is_accepted() {
    let r = Request::Dmenu { prompt: None, lines: (0..MAX_LINES).map(|i| (i % 10).to_string()).collect(), flags: DmenuFlags::default() };
    assert_eq!(decode(&encode_request(&r)), Ok(Some(r)));
}

#[test]
fn non_utf8_prompt_or_body_is_malformed() {
    let mut p = format!("{MAGIC} dmenu 1 1\n").into_bytes();
    p.extend([0xff, b'a']);
    assert!(matches!(decode(&p), Err(IpcError::Malformed(_))));
    let mut b = format!("{MAGIC} dmenu - 1\n").into_bytes();
    b.push(0xff);
    assert!(matches!(decode(&b), Err(IpcError::Malformed(_))));
}

#[test]
fn every_reply_round_trips() {
    for r in [
        Reply::Done,
        Reply::Cancelled,
        Reply::Busy,
        Reply::Chosen(String::new()),
        Reply::Chosen("ssh  host-1 → café".into()),
        Reply::Chosen("two\nlines".into()),
        Reply::Error("launcher closed".into()),
        Reply::Error(String::new()),
        Reply::Index(Some(0)),
        Reply::Index(Some(MAX_LINES - 1)),
        Reply::Index(None),
    ] {
        assert_eq!(decode_reply(&encode_reply(&r)), Ok(r.clone()), "{r:?}");
    }
}

#[test]
fn error_text_is_one_bounded_line() {
    assert_eq!(encode_reply(&Reply::Error("bad\nthing\r".into())), b"error bad thing \n");
    let Ok(Reply::Error(t)) = decode_reply(&encode_reply(&Reply::Error("é".repeat(MAX_ERROR)))) else { panic!("not an error reply") };
    assert!(t.len() <= MAX_ERROR && t.len() >= MAX_ERROR - 1 && t.chars().all(|c| c == 'é'), "{} bytes", t.len());
}

#[test]
fn cut_or_odd_replies_are_refused() {
    assert_eq!(decode_reply(b""), Err(IpcError::Truncated));
    assert_eq!(decode_reply(b"done"), Err(IpcError::Truncated));
    assert_eq!(decode_reply(b"chosen 5\nab"), Err(IpcError::Truncated));
    for bad in [
        &b"chosen 1\nab"[..],
        b"done\nx",
        b"chosen x\n",
        b"hello\n",
        b"chosen\n",
        b"\xff\n",
        b"index\n",
        b"index x\n",
        b"index -1\n",
        b"index 1\nx",
        b"index  1\n",
    ] {
        assert!(matches!(decode_reply(bad), Err(IpcError::Malformed(_))), "{:?}", String::from_utf8_lossy(bad));
    }
    assert_eq!(decode_reply(format!("chosen {}\n", MAX_DMENU_BYTES + 1).as_bytes()), Err(IpcError::TooLarge("chosen line")));
    assert_eq!(decode_reply(format!("index {MAX_LINES}\n").as_bytes()), Err(IpcError::TooLarge("index")), "past the last line");
}

#[test]
fn split_lines_follows_fuzzel() {
    assert_eq!(split_lines("a\nb\n"), ["a", "b"]);
    assert_eq!(split_lines("a\r\nb\r\n"), ["a", "b"]);
    assert_eq!(split_lines("\n\n a \n\r\n"), [" a "]);
    assert_eq!(split_lines("x\r\r\n"), ["x\r"], "one '\\r' stripped, not all");
    assert!(split_lines("").is_empty());
    assert_eq!(numbered_lines("a\n\nb").collect::<Vec<_>>(), [(0, "a"), (2, "b")]);
    assert_eq!(numbered_lines("\r\n\nx\r\n").collect::<Vec<_>>(), [(2, "x")], "\"\\r\" alone is an empty line too");
}

/// A password's bytes are overwritten before they are freed, spare capacity included (what a
/// Backspace popped, what a push left behind).
#[test]
fn zeroed_overwrites_the_whole_allocation() {
    let mut v = b"hunter2".to_vec();
    v.reserve(9);
    v.truncate(3);
    let capacity = v.capacity();
    zero(&mut v);
    assert_eq!(v.len(), capacity, "the spare capacity is written too");
    assert!(v.iter().all(|&b| b == 0), "{v:?}");
    let mut s = String::from("hunter2");
    s.pop();
    wipe(&mut s);
    assert!(s.is_empty());
}

#[test]
fn socket_path_joins_the_name() {
    assert_eq!(socket_path(Path::new("/run/user/1000")), Path::new("/run/user/1000/alpheus-launcher.sock"));
}

#[test]
fn the_decoder_is_poisoned_after_a_malformed_header() {
    let mut d = RequestDecoder::new();
    assert!(matches!(d.feed(b"alpheus-launcher/1\n"), Err(IpcError::Malformed(_))));
    // The second call completes what would otherwise be a valid "toggle" request
    // if the decoder kept going; it must not, because the connection already
    // sent something malformed.
    assert!(!matches!(d.feed(b" toggle\n"), Ok(Some(Request::Toggle))), "poisoned decoder must not yield a request");
    assert!(d.feed(b" toggle\n").is_err(), "poisoned decoder keeps refusing");
}

#[test]
fn the_decoder_is_poisoned_after_a_dmenu_overflow() {
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(format!("{MAGIC} dmenu - 1\n").as_bytes()), Ok(None));
    assert!(matches!(d.feed(b"ab"), Err(IpcError::Malformed(_))), "bytes after the request");
    assert!(d.feed(b"c").is_err(), "poisoned decoder keeps refusing");
    assert!(d.feed(&[]).is_err(), "poisoned decoder refuses even an empty feed");
}

#[test]
fn empty_dmenu_lines_are_dropped() {
    // The dmenu rule: a line holding nothing is not a line.
    let r = Request::Dmenu { prompt: None, lines: vec![String::new()], flags: DmenuFlags::default() };
    assert_eq!(
        decode(&encode_request(&r)),
        Ok(Some(Request::Dmenu { prompt: None, lines: vec![], flags: DmenuFlags::default() })),
        "vec![\"\"] round-trips to vec![]"
    );

    // A hostile body with blank lines in the middle: fed directly, bypassing encode_request.
    let body = "a\n\nb\n";
    let mut d = RequestDecoder::new();
    assert_eq!(d.feed(format!("{MAGIC} dmenu - {}\n", body.len()).as_bytes()), Ok(None));
    assert_eq!(
        d.feed(body.as_bytes()),
        Ok(Some(Request::Dmenu { prompt: None, lines: vec!["a".into(), "b".into()], flags: DmenuFlags::default() }))
    );
}

#[test]
fn outputs_verbs_round_trip() {
    assert_eq!(encode_request(&Request::Outputs), b"alpheus-launcher/1 outputs\n");
    assert_eq!(encode_request(&Request::OutputsKeep), b"alpheus-launcher/1 outputs-keep\n");
    assert_eq!(encode_request(&Request::OutputsRevert), b"alpheus-launcher/1 outputs-revert\n");
    assert_eq!(encode_request(&Request::OutputsTry("ab\n".into())), b"alpheus-launcher/1 outputs-try 3\nab\n");
    // The body travels in pieces as well, and its length is checked at once.
    let wire = encode_request(&Request::OutputsTry("step\tA\toff\n".into()));
    let mut d = RequestDecoder::new();
    for b in &wire[..wire.len() - 1] {
        assert_eq!(d.feed(&[*b]), Ok(None));
    }
    assert_eq!(d.feed(&wire[wire.len() - 1..]), Ok(Some(Request::OutputsTry("step\tA\toff\n".into()))));
    let too_big = format!("{MAGIC} outputs-try {}\n", MAX_OUTPUTS_BODY + 1);
    assert_eq!(decode(too_big.as_bytes()), Err(IpcError::TooLarge("outputs body")));
    assert!(decode(format!("{MAGIC} outputs-try\n").as_bytes()).is_err());
    assert!(decode(format!("{MAGIC} outputs-try x\n").as_bytes()).is_err());
    assert!(decode(format!("{MAGIC} outputs-try 2\nabc").as_bytes()).is_err(), "bytes after the body");
    let mut not_utf8 = format!("{MAGIC} outputs-try 2\n").into_bytes();
    not_utf8.extend_from_slice(&[0xff, 0xfe]);
    assert!(decode(&not_utf8).is_err(), "not UTF-8");
    for bare in ["outputs", "outputs-keep", "outputs-revert"] {
        assert!(decode(format!("{MAGIC} {bare} x\n").as_bytes()).is_err(), "{bare} takes no word");
    }
    assert!(decode(format!("{MAGIC} outputs-try 0 x\n").as_bytes()).is_err());
}

#[test]
fn outputs_reply_carries_its_body() {
    let r = Reply::Outputs("status ready\ntrial none\n".into());
    assert_eq!(encode_reply(&r), b"outputs 24\nstatus ready\ntrial none\n");
    assert_eq!(decode_reply(&encode_reply(&r)), Ok(r));
    let empty = Reply::Outputs(String::new());
    assert_eq!(decode_reply(&encode_reply(&empty)), Ok(empty));
    assert_eq!(decode_reply(b"outputs 5\nab"), Err(IpcError::Truncated));
    assert!(matches!(decode_reply(b"outputs 1\nab"), Err(IpcError::Malformed(_))));
    assert!(matches!(decode_reply(b"outputs x\n"), Err(IpcError::Malformed(_))));
    assert!(matches!(decode_reply(b"outputs 1\n\xff"), Err(IpcError::Malformed(_))));
    let too_big = format!("outputs {}\n", MAX_OUTPUTS_BODY + 1);
    assert_eq!(decode_reply(too_big.as_bytes()), Err(IpcError::TooLarge("outputs body")));
}

#[test]
fn an_unknown_trial_word_is_refused() {
    use crate::displays::wire::status::Status;
    use crate::displays::wire::trial_end::TrialEnd;
    use crate::displays::wire::trial_state::TrialState;
    use crate::displays::wire::{Snapshot, decode_snapshot, encode_snapshot};
    let snapshot = Snapshot { status: Status::Ready, outputs: vec![], trial: TrialState::Ended(TrialEnd::Kept) };
    let body = encode_snapshot(&snapshot);
    // The reply passes the body whole; the snapshot reads it strictly.
    let Ok(Reply::Outputs(back)) = decode_reply(&encode_reply(&Reply::Outputs(body.clone()))) else { panic!("not an outputs reply") };
    assert_eq!(decode_snapshot(&back), Ok(snapshot));
    let odd = body.replace("kept", "forgotten");
    let Ok(Reply::Outputs(back)) = decode_reply(&encode_reply(&Reply::Outputs(odd))) else { panic!("not an outputs reply") };
    assert!(decode_snapshot(&back).is_err());
}

#[test]
fn a_trial_waits_longer_than_the_other_verbs_and_dmenu_waits_for_the_person() {
    assert_eq!(Request::Dmenu { prompt: None, lines: vec![], flags: DmenuFlags::default() }.reply_timeout(), None);
    assert_eq!(Request::OutputsTry(String::new()).reply_timeout(), Some(Duration::from_secs(7)));
    for r in
        [Request::Toggle, Request::Outputs, Request::OutputsKeep, Request::OutputsRevert, Request::Quick(QuickVerb::Top), Request::Calc]
    {
        assert_eq!(r.reply_timeout(), Some(Duration::from_secs(2)), "{r:?}");
    }
}

#[test]
fn exchange_tells_a_missing_socket_from_other_failures() {
    let path = std::env::temp_dir().join(format!("alpheus-ipc-{}-absent", std::process::id()));
    let e = exchange(&path, &Request::Toggle, REPLY_TIMEOUT).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert!(e.to_string().contains("not running"), "{e}");
}

#[test]
fn timed_dnd_has_its_wire_and_old_words_stay() {
    assert_eq!(encode_request(&Request::DndOn(DndEnd::For(1800))), b"alpheus-launcher/1 dnd on for 1800\n");
    assert_eq!(encode_request(&Request::DndOn(DndEnd::Until(1_763_229_600))), b"alpheus-launcher/1 dnd on until 1763229600\n");
    assert_eq!(decode(b"alpheus-launcher/1 dnd on for 1800\n"), Ok(Some(Request::DndOn(DndEnd::For(1800)))));
    assert_eq!(decode(b"alpheus-launcher/1 dnd on until 1763229600\n"), Ok(Some(Request::DndOn(DndEnd::Until(1_763_229_600)))));
    assert_eq!(decode(b"alpheus-launcher/1 dnd on\n"), Ok(Some(Request::Dnd(DndVerb::On))));
    for h in [
        &b"alpheus-launcher/1 dnd off for 60\n"[..],
        b"alpheus-launcher/1 dnd on for x\n",
        b"alpheus-launcher/1 dnd on later 5\n",
        b"alpheus-launcher/1 dnd on for\n",
        b"alpheus-launcher/1 dnd on for 4294967296\n", // u32::MAX + 1: the conversion refuses, never wraps
    ] {
        assert!(matches!(decode(h), Err(IpcError::Malformed(_))), "{:?} -> {:?}", String::from_utf8_lossy(h), decode(h));
    }
    assert_eq!((DND_MIN_SECS, DND_MAX_SECS), (60, 86_400));
}

/// Each verb round-trips (`Start(1500)` as `timer start 1500`, the others by their
/// word); a start outside 1 s to a day, or not a number, is malformed; an unknown word is refused
/// by name; `timer` alone is malformed.
#[test]
fn timer_words_round_trip_and_bad_ones_are_refused() {
    for (v, wire) in [
        (TimerVerb::Start(1500), "timer start 1500"),
        (TimerVerb::Start(TIMER_MIN_SECS), "timer start 1"),
        (TimerVerb::Start(TIMER_MAX_SECS), "timer start 86400"),
        (TimerVerb::Pomodoro, "timer pomodoro"),
        (TimerVerb::Stopwatch, "timer stopwatch"),
        (TimerVerb::Pause, "timer pause"),
        (TimerVerb::Resume, "timer resume"),
        (TimerVerb::Toggle, "timer toggle"),
        (TimerVerb::Stop, "timer stop"),
        (TimerVerb::Skip, "timer skip"),
        (TimerVerb::Popup, "timer popup"),
        (TimerVerb::Shutdown(5400), "timer shutdown 5400"),
        (TimerVerb::Shutdown(TIMER_MIN_SECS), "timer shutdown 1"),
        (TimerVerb::Shutdown(TIMER_MAX_SECS), "timer shutdown 86400"),
        (TimerVerb::ShutdownCancel, "timer shutdown-cancel"),
    ] {
        let bytes = encode_request(&Request::Timer(v));
        assert_eq!(bytes, format!("{MAGIC} {wire}\n").into_bytes(), "{v:?}");
        assert_eq!(decode(&bytes), Ok(Some(Request::Timer(v))), "{v:?}");
        if !matches!(v, TimerVerb::Start(_) | TimerVerb::Shutdown(_)) {
            assert_eq!(TimerVerb::parse_word(v.word()), Some(v), "{v:?}");
        }
    }
    assert_eq!(TimerVerb::parse_word("start"), None, "start carries a duration");
    assert_eq!(TimerVerb::parse_word("shutdown"), None, "shutdown carries a duration");
    for h in [
        "timer start 0",
        "timer shutdown 0",
        "timer shutdown 86401",
        "timer shutdown x",
        "timer shutdown",
        "timer shutdown 60 now",
        "timer shutdown-cancel now",
        "timer start 86401",
        "timer start x",
        "timer start -5",
        "timer start 1500 now",
        "timer start",
        "timer start 99999999999999999999",
        "timer",
        "timer pause now",
        "timer Pause",
    ] {
        let bytes = format!("{MAGIC} {h}\n").into_bytes();
        assert!(matches!(decode(&bytes), Err(IpcError::Malformed(_))), "{h:?} → {:?}", decode(&bytes));
    }
    assert_eq!(
        decode(format!("{MAGIC} timer nap\n").as_bytes()),
        Err(IpcError::Malformed("unknown timer word \"nap\"".into())),
        "an unknown word is named"
    );
    assert_eq!(Request::Timer(TimerVerb::Stop).reply_timeout(), Some(Duration::from_secs(2)));
}

#[test]
fn the_capture_words_round_trip_and_nothing_else_parses() {
    let words: Vec<&str> = CaptureVerb::ALL.iter().map(|v| v.word()).collect();
    assert_eq!(words, ["full", "area", "area-save", "pick", "annotate", "ocr", "record", "record-area", "stop", "select"]);
    for v in CaptureVerb::ALL {
        assert_eq!(encode_request(&Request::Capture(v)), format!("alpheus-launcher/1 capture {}\n", v.word()).into_bytes());
        assert_eq!(CaptureVerb::parse(v.word()), Some(v));
        assert_eq!(decode(&encode_request(&Request::Capture(v))), Ok(Some(Request::Capture(v))));
    }
    assert_eq!(CaptureVerb::parse("Select"), None, "the words are exact");
    assert_eq!(CaptureVerb::parse("area_save"), None);
    assert!(matches!(decode(b"alpheus-launcher/1 capture\n"), Err(IpcError::Malformed(_))), "a bare capture is not a request");
    assert!(matches!(decode(b"alpheus-launcher/1 capture sideways\n"), Err(IpcError::Malformed(_))));
}

#[test]
fn the_wallpaper_verb_round_trips() {
    let r = Request::Wallpaper(WallpaperVerb::Next);
    assert_eq!(encode_request(&r), b"alpheus-launcher/1 wallpaper next\n");
    assert_eq!(decode(&encode_request(&r)), Ok(Some(r.clone())));
    assert_eq!(WallpaperVerb::parse("next"), Some(WallpaperVerb::Next));
    assert_eq!(WallpaperVerb::parse("Next"), None, "the words are exact");
    assert!(matches!(decode(b"alpheus-launcher/1 wallpaper\n"), Err(IpcError::Malformed(_))), "a bare wallpaper is not a request");
    assert_eq!(
        decode(b"alpheus-launcher/1 wallpaper previous\n"),
        Err(IpcError::Malformed("unknown wallpaper word \"previous\"".into())),
        "an unknown word is named"
    );
    assert!(matches!(decode(b"alpheus-launcher/1 wallpaper next now\n"), Err(IpcError::Malformed(_))));
    assert_eq!(r.reply_timeout(), Some(REPLY_TIMEOUT));
}

#[test]
fn the_bar_verb_round_trips() {
    for v in BarVerb::ALL {
        let r = Request::Bar(v);
        assert_eq!(encode_request(&r), format!("alpheus-launcher/1 bar {}\n", v.word()).into_bytes());
        assert_eq!(BarVerb::parse(v.word()), Some(v));
        assert_eq!(decode(&encode_request(&r)), Ok(Some(r.clone())));
        assert_eq!(r.reply_timeout(), Some(REPLY_TIMEOUT));
    }
    assert_eq!(BarVerb::parse("Toggle"), None, "the words are exact");
    assert!(matches!(decode(b"alpheus-launcher/1 bar\n"), Err(IpcError::Malformed(_))), "a bare bar is not a request");
    assert_eq!(
        decode(b"alpheus-launcher/1 bar sideways\n"),
        Err(IpcError::Malformed("unknown bar word \"sideways\"".into())),
        "an unknown word is named"
    );
    assert!(matches!(decode(b"alpheus-launcher/1 bar hide now\n"), Err(IpcError::Malformed(_))));
}

#[test]
fn notes_append_round_trips_and_enforces_bounds() {
    let r = Request::NotesAppend("buy milk\nnext".into());
    let wire = encode_request(&r);
    assert_eq!(wire, b"alpheus-launcher/1 notes-append 13\nbuy milk\nnext");
    assert_eq!(decode(&wire), Ok(Some(r.clone())));
    assert_eq!(r.reply_timeout(), Some(REPLY_TIMEOUT));

    assert!(matches!(decode(b"alpheus-launcher/1 notes-append 0\n"), Err(IpcError::Malformed(_))));
    assert!(matches!(
        decode(format!("alpheus-launcher/1 notes-append {}\n", MAX_NOTES_APPEND + 1).as_bytes()),
        Err(IpcError::TooLarge("notes append"))
    ));
    assert!(matches!(decode(b"alpheus-launcher/1 notes-append 2\n\xff\xfe"), Err(IpcError::Malformed(_))));
}

#[test]
fn shield_requests_and_replies_round_trip() {
    for v in ShieldVerb::ALL {
        assert_eq!(encode_request(&Request::Shield(v)), format!("alpheus-launcher/1 shield {}\n", v.word()).into_bytes());
        assert_eq!(ShieldVerb::parse(v.word()), Some(v));
    }
    assert_eq!(ShieldVerb::parse("nope"), None);
    assert!(matches!(decode(b"alpheus-launcher/1 shield\n"), Err(IpcError::Malformed(_))), "a bare shield is not a request");
    assert!(matches!(decode(b"alpheus-launcher/1 shield sideways\n"), Err(IpcError::Malformed(_))));
    for text in ["", "Shield: off", "Shield: on\nBlocked USB devices:\n  Test Stick (1234:5678)\n", "café ☕ 日本\n"] {
        let r = Reply::Shield(text.into());
        assert_eq!(decode_reply(&encode_reply(&r)), Ok(r.clone()), "{text:?}");
    }
    // Status waits for the read it asks for, allow for the person, the rest for the usual answer.
    assert_eq!(Request::Shield(ShieldVerb::Status).reply_timeout(), Some(STATUS_TIMEOUT));
    assert_eq!(Request::Shield(ShieldVerb::Allow).reply_timeout(), None);
    for v in [ShieldVerb::On, ShieldVerb::Off, ShieldVerb::Toggle] {
        assert_eq!(Request::Shield(v).reply_timeout(), Some(REPLY_TIMEOUT));
    }
}

#[test]
fn a_shield_body_past_16_kib_is_refused() {
    let big = format!("shield {}\n", MAX_SHIELD_BODY + 1);
    assert_eq!(decode_reply(big.as_bytes()), Err(IpcError::TooLarge("shield body")));
    let exact = "x".repeat(MAX_SHIELD_BODY);
    assert_eq!(decode_reply(&encode_reply(&Reply::Shield(exact.clone()))), Ok(Reply::Shield(exact)));
    // Cut short or followed by more bytes.
    assert_eq!(decode_reply(b"shield 5\nabc"), Err(IpcError::Truncated));
    assert!(matches!(decode_reply(b"shield 2\nabc"), Err(IpcError::Malformed(_))));
}

#[test]
fn center_round_trips() {
    let ask = |tab: Option<&str>, then: Option<CenterThen>| Request::Center(CenterAsk { tab: tab.map(String::from), then });
    for (line, request) in [
        ("center", ask(None, None)),
        ("center sound", ask(Some("sound"), None)),
        ("center diagnostics preset=boot", ask(Some("diagnostics"), Some(CenterThen::Preset("boot".into())))),
        ("center network tool=network", ask(Some("network"), Some(CenterThen::Tool("network".into())))),
    ] {
        let bytes = format!("{MAGIC} {line}\n").into_bytes();
        assert_eq!(encode_request(&request), bytes, "{line}");
        assert_eq!(decode(&bytes), Ok(Some(request)), "{line}");
    }
}

#[test]
fn center_refuses_bad_words() {
    let long = "a".repeat(25);
    for line in [
        "center Sound".to_string(),
        "center a b c".into(),
        "center sound tool=".into(),
        format!("center {long}"),
        format!("center sound tool={long}"),
        "center preset=boot".into(),
        "center sound foo=bar".into(),
        "center diagnostics preset=--tool".into(),
        "center -sound".into(),
    ] {
        let bytes = format!("{MAGIC} {line}\n").into_bytes();
        assert!(matches!(decode(&bytes), Err(IpcError::Malformed(_))), "{line}");
    }
    assert!(center_word_ok(&"a".repeat(24)) && center_word_ok("a-1"));
    assert!(!center_word_ok("") && !center_word_ok("A") && !center_word_ok("a_b"));
}

#[test]
fn a_center_tab_may_carry_a_page() {
    // `alpheus --tab settings --page notifications` travels as one word: no new wire field.
    let ask = Request::Center(CenterAsk { tab: Some("settings/notifications".into()), then: None });
    let bytes = format!("{MAGIC} center settings/notifications\n").into_bytes();
    assert_eq!(encode_request(&ask), bytes);
    assert_eq!(decode(&bytes), Ok(Some(ask)));
    assert!(center_tab_ok("settings") && center_tab_ok("settings/automations"));
    for bad in ["settings/", "/bar", "a/b/c", "settings//bar", "Settings/bar", "settings/Bar", "settings/bar_x", "a/a/"] {
        assert!(!center_tab_ok(bad), "{bad}");
    }
    assert!(!center_tab_ok(&format!("a/{}", "b".repeat(25))), "a page word is a word: at most 24 bytes");
    let line = format!("{MAGIC} center settings/nope/x\n").into_bytes();
    assert!(matches!(decode(&line), Err(IpcError::Malformed(_))));
    let line = format!("{MAGIC} center settings/nope preset=a/b\n").into_bytes();
    assert!(matches!(decode(&line), Err(IpcError::Malformed(_))), "a preset or a tool word stays a plain word");
}

fn new_requests() -> Vec<Request> {
    vec![
        Request::Battery,
        Request::BatteryAsk(true),
        Request::BatteryAsk(false),
        Request::NightLight,
        Request::NightLightSet(NightSet::Auto),
        Request::NightLightSet(NightSet::On),
        Request::NightLightSet(NightSet::Off),
        Request::ShieldDevices,
        Request::ShieldAllowId(0),
        Request::ShieldAllowId(u32::MAX),
        Request::PortalLogin,
    ]
}

#[test]
fn every_new_request_round_trips() {
    for r in new_requests() {
        let bytes = encode_request(&r);
        assert_eq!(decode(&bytes), Ok(Some(r.clone())), "{r:?}");
        // Byte by byte: a request arrives in pieces.
        let mut d = RequestDecoder::new();
        let mut got = None;
        for b in &bytes {
            got = d.feed(std::slice::from_ref(b)).unwrap();
        }
        assert_eq!(got, Some(r));
    }
}

#[test]
fn every_new_reply_round_trips() {
    let max = "x".repeat(MAX_FEATURE_BODY);
    for body in ["", "off\n", "listed 1\n7\t1234:abcd\tExample Mouse\n", "café ☕ 日本\n", max.as_str()] {
        for r in [Reply::Battery(body.into()), Reply::NightLight(body.into()), Reply::ShieldDevices(body.into())] {
            assert_eq!(decode_reply(&encode_reply(&r)), Ok(r.clone()), "{r:?}");
        }
    }
}

#[test]
fn new_verbs_refuse_what_is_out_of_bounds() {
    for line in ["shield allow 12a", "shield allow 99999999999", "shield allow -1", "night-light dim", "battery now", "portal logout"] {
        let bytes = format!("{MAGIC} {line}\n");
        assert!(matches!(decode(bytes.as_bytes()), Err(IpcError::Malformed(_) | IpcError::TooLarge(_))), "{line}");
    }
    let over = format!("battery {}\n{}", MAX_FEATURE_BODY + 1, "x".repeat(MAX_FEATURE_BODY + 1));
    assert_eq!(decode_reply(over.as_bytes()), Err(IpcError::TooLarge("feature body")));
    assert_eq!(decode_reply(b"battery 5\nabc"), Err(IpcError::Truncated));
    assert!(matches!(decode_reply(b"night-light 2\nabc"), Err(IpcError::Malformed(_))));
}

/// The refusals an older daemon answers (`malformed request: <this>`): `backends::daemon`'s
/// `is_older_refusal` recognises exactly these shapes, so they are pinned here as the decoder
/// words them.
#[test]
fn an_older_daemon_refuses_with_an_unknown_word_or_request() {
    for (line, refusal) in [
        ("frobnicate", "unknown request \"frobnicate\""),
        ("shield bogus", "unknown shield word \"bogus\""),
        ("capture bogus", "unknown capture word \"bogus\""),
    ] {
        let err = decode(format!("{MAGIC} {line}\n").as_bytes()).unwrap_err();
        assert_eq!(err, IpcError::Malformed(refusal.into()), "{line}");
    }
}

/// The verbs of the voice feature, removed on 2026-12-23: an older `alpheus-launch` or control
/// center that still sends one is answered as for any request the daemon does not know.
#[test]
fn a_removed_voice_verb_is_an_unknown_request() {
    for (line, verb) in [
        ("read selection", "read"),
        ("read stop", "read"),
        ("dictate toggle", "dictate"),
        ("voice-settings", "voice-settings"),
        ("voice-set reset", "voice-set"),
        ("voice-set speed 150", "voice-set"),
        ("voice-set voice 5", "voice-set"),
    ] {
        let err = decode(format!("{MAGIC} {line}\n").as_bytes()).unwrap_err();
        assert_eq!(err, IpcError::Malformed(format!("unknown request {verb:?}")), "{line}");
    }
    assert_eq!(decode_reply(b"voice 3\nabc"), Err(IpcError::Malformed("unknown reply \"voice\"".into())));
}

#[test]
fn the_new_verbs_wait_as_their_siblings() {
    assert_eq!(Request::ShieldDevices.reply_timeout(), Some(STATUS_TIMEOUT));
    for r in new_requests().into_iter().filter(|r| *r != Request::ShieldDevices) {
        assert_eq!(r.reply_timeout(), Some(REPLY_TIMEOUT), "{r:?}");
    }
    assert_eq!(NightSet::parse("auto"), Some(NightSet::Auto));
    assert_eq!(NightSet::parse("dim"), None);
}

#[test]
fn popup_words_round_trip() {
    assert_eq!(PopupVerb::ALL.len(), 12);
    for v in PopupVerb::ALL {
        assert_eq!(PopupVerb::parse(v.word()), Some(v), "{v:?}");
        let wire = encode_request(&Request::Popup(v));
        assert_eq!(wire, format!("alpheus-launcher/1 popup {}\n", v.word()).into_bytes());
        assert_eq!(decode(&wire), Ok(Some(Request::Popup(v))), "{v:?}");
    }
    assert_eq!(PopupVerb::parse("Media"), None, "the words are exact");
    assert_eq!(PopupVerb::parse("wifi"), None, "the Wi-Fi module is network");
    assert_eq!(PopupVerb::parse("quick"), None);
    let words: Vec<_> = PopupVerb::ALL.map(PopupVerb::word).into();
    assert_eq!(
        words,
        [
            "media",
            "privacy",
            "shield",
            "volume",
            "network",
            "bluetooth",
            "battery",
            "resources",
            "notifications",
            "timer",
            "clock",
            "power"
        ]
    );
}

#[test]
fn an_unknown_popup_word_is_malformed() {
    let err = decode(b"alpheus-launcher/1 popup quick\n").unwrap_err();
    assert!(format!("{err:?}").contains("unknown popup word"), "{err:?}");
}

fn settings_requests() -> Vec<Request> {
    let mut all = vec![
        Request::Settings(SettingsVerb::List),
        Request::Settings(SettingsVerb::Apps),
        Request::Settings(SettingsVerb::Reset("height".into())),
        Request::Settings(SettingsVerb::Reset("launcher.wallpaper.dir".into())),
        Request::Settings(SettingsVerb::Check { key: "height".into(), value: "24".into() }),
        Request::Settings(SettingsVerb::Set { key: "clock.format".into(), value: "\"%H:%M\"".into() }),
        Request::Settings(SettingsVerb::Set { key: "modules".into(), value: "[\"clock\", \"power\"]".into() }),
        Request::Settings(SettingsVerb::Set { key: "notifications.rules".into(), value: "x".repeat(crate::wire::lines::MAX_LINE) }),
        Request::Settings(SettingsVerb::Set { key: "font.family".into(), value: "\"Café ☕ 日本\"".into() }),
    ];
    for page in Page::LISTED.into_iter().chain([Page::Appearance]) {
        all.push(Request::Settings(SettingsVerb::ResetPage(page)));
        all.push(Request::Settings(SettingsVerb::Toml(page)));
    }
    all
}

#[test]
fn settings_verbs_round_trip() {
    for r in settings_requests() {
        let bytes = encode_request(&r);
        assert_eq!(decode(&bytes), Ok(Some(r.clone())), "{r:?}");
        let mut d = RequestDecoder::new();
        let mut got = None;
        for b in &bytes {
            got = d.feed(std::slice::from_ref(b)).unwrap();
        }
        assert_eq!(got, Some(r.clone()), "{r:?} byte by byte");
        assert_eq!(r.reply_timeout(), Some(REPLY_TIMEOUT), "{r:?}");
    }
    assert_eq!(encode_request(&Request::Settings(SettingsVerb::List)), b"alpheus-launcher/1 settings\n");
    assert_eq!(
        encode_request(&Request::Settings(SettingsVerb::Set { key: "height".into(), value: "24".into() })),
        b"alpheus-launcher/1 settings set height 2\n24"
    );
    assert_eq!(encode_request(&Request::Settings(SettingsVerb::ResetPage(Page::Bar))), b"alpheus-launcher/1 settings reset-page bar\n");
}

#[test]
fn the_dry_runs_of_a_reset_round_trip() {
    for v in [SettingsVerb::CheckReset("height".into()), SettingsVerb::CheckResetPage(Page::Bar)] {
        let bytes = encode_request(&Request::Settings(v.clone()));
        assert_eq!(decode(&bytes).unwrap(), Some(Request::Settings(v)));
    }
    assert!(matches!(decode(format!("{MAGIC} settings check-reset nope\n").as_bytes()), Err(IpcError::Malformed(_))));
}

#[test]
fn an_unknown_key_is_refused_at_decode() {
    for line in ["settings reset nope", "settings check nope 2", "settings set bar.height 2", "settings set  2", "settings reset"] {
        let bytes = format!("{MAGIC} {line}\n24");
        assert!(matches!(decode(bytes.as_bytes()), Err(IpcError::Malformed(_))), "{line}");
    }
    let err = decode(format!("{MAGIC} settings set nope 2\n24").as_bytes()).unwrap_err();
    assert!(format!("{err:?}").contains("unknown setting key"), "{err:?}");
    for line in ["settings reset-page nope", "settings toml", "settings frob", "settings apps now", "settings set height x"] {
        let bytes = format!("{MAGIC} {line}\n");
        assert!(matches!(decode(bytes.as_bytes()), Err(IpcError::Malformed(_))), "{line}");
    }
}

#[test]
fn a_value_with_a_newline_or_over_max_line_is_refused() {
    for value in ["2\n4", "a\u{0}b", "a\rb"] {
        let bytes = format!("{MAGIC} settings set height {}\n{value}", value.len());
        assert!(matches!(decode(bytes.as_bytes()), Err(IpcError::Malformed(_))), "{value:?}");
    }
    let over = crate::wire::lines::MAX_LINE + 1;
    let bytes = format!("{MAGIC} settings check height {over}\n{}", "x".repeat(over));
    assert_eq!(decode(bytes.as_bytes()), Err(IpcError::TooLarge("settings value")));
    let bytes = format!("{MAGIC} settings set height 0\n");
    assert!(matches!(decode(bytes.as_bytes()), Err(IpcError::Malformed(_))), "an empty value");
    let bytes = format!("{MAGIC} settings set height 2\n2");
    assert_eq!(decode(bytes.as_bytes()), Ok(None), "short of its body");
    let bytes = format!("{MAGIC} settings set height 2\n245");
    assert!(matches!(decode(bytes.as_bytes()), Err(IpcError::Malformed(_))), "bytes after the body");
}

#[test]
fn a_settings_body_over_its_cap_is_refused() {
    let max = "x".repeat(MAX_SETTINGS_BODY);
    for body in ["", "height\tdefault\t22\n", "café ☕\n", max.as_str()] {
        let r = Reply::Settings(body.into());
        assert_eq!(decode_reply(&encode_reply(&r)), Ok(r.clone()));
    }
    assert_eq!(MAX_SETTINGS_BODY, 32 * 1024);
    let over = format!("settings {}\n{}", MAX_SETTINGS_BODY + 1, "x".repeat(MAX_SETTINGS_BODY + 1));
    assert_eq!(decode_reply(over.as_bytes()), Err(IpcError::TooLarge("settings body")));
    assert_eq!(decode_reply(b"settings 5\nabc"), Err(IpcError::Truncated));
    assert!(matches!(decode_reply(b"settings 2\nabc"), Err(IpcError::Malformed(_))));
}

#[test]
fn restart_reply_round_trips() {
    for reason in ["start the Bluetooth reader", "", "café ☕"] {
        let r = Reply::Restart(reason.into());
        assert_eq!(decode_reply(&encode_reply(&r)), Ok(r.clone()), "{reason:?}");
    }
    assert_eq!(encode_reply(&Reply::Restart("start the Bluetooth reader".into())), b"restart start the Bluetooth reader\n");
    assert_eq!(decode_reply(format!("restart {}\n", "x".repeat(MAX_ERROR + 1)).as_bytes()), Err(IpcError::TooLarge("restart reason")));
}

#[test]
fn an_older_daemon_refusal_reads_as_older() {
    use crate::backends::daemon::is_older_refusal;
    // What a daemon that predates the verb says of the whole line, as the decoder words it.
    let said = format!("malformed request: unknown request \"{}\"", "settings");
    assert!(is_older_refusal(&said));
    // What this decoder says of a bad key or page is the daemon's own refusal, not an old daemon's.
    for line in ["settings set nope 2\n24", "settings reset-page nope\n"] {
        let Err(IpcError::Malformed(m)) = decode(format!("{MAGIC} {line}").as_bytes()) else { panic!("{line}") };
        assert!(!is_older_refusal(&format!("malformed request: {m}")), "{m}");
    }
}
