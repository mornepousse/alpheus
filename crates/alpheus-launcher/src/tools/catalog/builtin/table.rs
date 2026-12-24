//! `BUILTINS`, the built-in tools, in the menu's order.

use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::{Builtin, b};
use alpheus_common::diagnostics::query::preset::Preset;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_common::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_config::panels::toggle::Toggle;

// `BUILTIN_CATEGORIES`' names, spelled out (a const cannot be indexed here without a panicking
// path the guardrail refuses); `the_table_is_the_specs` pins them to it.
const QUICK: &str = "Quick settings";
const CONTROL: &str = "Control center";
const UTILITIES: &str = "Utilities";
const CAPTURES: &str = "Captures";
const SYSTEM: &str = "System";
const SESSION: &str = "Session";
pub(in crate::tools::catalog) const DIAGNOSTICS: &str = "Diagnostics";
/// The built-in table, in its order: one row per line, read as a table.
#[rustfmt::skip]
pub const BUILTINS: [Builtin; 48] = [
    b("quick", "Quick settings", QUICK, "Open the quick settings panel", '\u{F062E}', BuiltinAction::Quick(QuickVerb::Top)),
    b("quick.sound", "Sound", QUICK, "Set the volume in quick settings", '\u{F057E}', BuiltinAction::Quick(QuickVerb::Sound)),
    b("quick.wifi", "Wi-Fi", QUICK, "Pick a Wi-Fi network in quick settings", '\u{F05A9}', BuiltinAction::Quick(QuickVerb::Wifi)).with_key('w'),
    b("quick.bluetooth", "Bluetooth", QUICK, "Connect a device in quick settings", '\u{F00AF}', BuiltinAction::Quick(QuickVerb::Bluetooth)).with_key('b').with_words("bt"),
    b("quick.vpn", "VPN", QUICK, "Connect a VPN in quick settings", '\u{F0582}', BuiltinAction::Quick(QuickVerb::Vpn)).with_key('v'),
    b("quick.shield", "Shield", QUICK, "Open Shield in quick settings", '\u{F0498}', BuiltinAction::Quick(QuickVerb::Shield)).with_key('h'),
    b("dnd", "Do not disturb", QUICK, "Turn do not disturb on or off", '\u{F009B}', BuiltinAction::Dnd).with_key('d'),
    b("keep_awake", "Keep awake", QUICK, "Keep the screen on, or let it sleep", '\u{F0176}', BuiltinAction::Toggle(Toggle::KeepAwake)).with_key('z'),
    b("night_light", "Night light", QUICK, "Turn warmer screen colours on or off", '\u{F0594}', BuiltinAction::Toggle(Toggle::NightLight)).with_key('i'),
    b("wifi.qr", "Wi-Fi QR code", QUICK, "Show a code that joins this Wi-Fi", '\u{F0432}', BuiltinAction::WifiQr),
    b("tab.home", "Home", CONTROL, "Open the control center's Home tab", '\u{F02DC}', BuiltinAction::Tab),
    b("tab.power", "Power", CONTROL, "Open the control center's Power tab", '\u{F0079}', BuiltinAction::Tab),
    b("tab.displays", "Displays", CONTROL, "Open the control center's Displays tab", '\u{F0379}', BuiltinAction::Tab),
    b("tab.appearance", "Appearance", CONTROL, "Open the control center's Appearance tab", '\u{F03D8}', BuiltinAction::Tab).with_words("theme"),
    b("tab.diagnostics", "Diagnostics", CONTROL, "Open Diagnostics in the control center", '\u{F04D9}', BuiltinAction::Tab).with_words("diag"),
    b("tab.settings", "Settings", CONTROL, "Open the control center's Settings tab", '\u{F0493}', BuiltinAction::Tab).with_words("prefs preferences"),
    b("notes", "Notes", UTILITIES, "Jot down a note", '\u{F039E}', BuiltinAction::Notes).with_key('n'),
    b("timer", "Timer", UTILITIES, "Set a focus timer", '\u{F051B}', BuiltinAction::Timer).with_key('t'),
    b("clipboard", "Clipboard", UTILITIES, "Pick from the clipboard history", '\u{F014C}', BuiltinAction::Clipboard).with_key('c'),
    b("emoji", "Emoji", UTILITIES, "Find an emoji and copy it", '\u{F0C68}', BuiltinAction::Emoji).with_key('m'),
    b("notifications", "Notifications", UTILITIES, "Open the notification history", '\u{F009A}', BuiltinAction::Popup(PopupVerb::Notifications)),
    b("wallpaper.pick", "Wallpaper", UTILITIES, "Pick a wallpaper from your folder", '\u{F0E09}', BuiltinAction::Wallpaper),
    b("capture.full", "Screenshot", CAPTURES, "Copy a screenshot of this screen", '\u{F0E51}', BuiltinAction::Capture(CaptureVerb::Full)).with_key('f'),
    b("capture.area", "Area", CAPTURES, "Select an area, copy it", '\u{F0489}', BuiltinAction::Capture(CaptureVerb::Area)).with_key('a'),
    b("capture.area_save", "Area (save)", CAPTURES, "Select an area, save it to Pictures", '\u{F0193}', BuiltinAction::Capture(CaptureVerb::AreaSave)),
    b("capture.annotate", "Annotate", CAPTURES, "Select an area, draw on it", '\u{F03EB}', BuiltinAction::Capture(CaptureVerb::Annotate)).with_key('e'),
    b("capture.record", "Record screen", CAPTURES, "Record this screen to Videos", '\u{F044A}', BuiltinAction::Capture(CaptureVerb::Record)).with_key('r'),
    b("capture.record_area", "Record area", CAPTURES, "Select an area, record it", '\u{F0567}', BuiltinAction::Capture(CaptureVerb::RecordArea)),
    b("capture.stop", "Stop recording", CAPTURES, "End the recording and save it", '\u{F04DB}', BuiltinAction::Capture(CaptureVerb::Stop)).with_key('r'),
    b("capture.pick", "Colour picker", CAPTURES, "Copy the colour of a pixel", '\u{F020A}', BuiltinAction::Capture(CaptureVerb::Pick)).with_key('p'),
    b("capture.ocr", "Text from area (OCR)", CAPTURES, "Select an area, copy its text", '\u{F113D}', BuiltinAction::Capture(CaptureVerb::Ocr)).with_key('o'),
    b("shutdown", "Schedule power off", SYSTEM, "Power off after a delay", '\u{F0902}', BuiltinAction::Shutdown).with_key('s').with_words("shutdown"),
    b("process.kill", "Kill a process", SYSTEM, "Pick a process to end", '\u{F068C}', BuiltinAction::Kill).with_key('k'),
    b("tools.binds", "Keybindings", SYSTEM, "Show the compositor's key bindings", '\u{F030C}', BuiltinAction::Binds),
    b("lock", "Lock", SESSION, "Lock the screen", '\u{F033E}', BuiltinAction::Lock).with_key('l'),
    b("power", "Power menu", SESSION, "Lock, log out, reboot or power off", '\u{F0425}', BuiltinAction::Power).with_key('q'),
    b("reload", "Reload the bar", SESSION, "Restart the bar, reading bar.toml again", '\u{F0450}', BuiltinAction::Reload),
    b("diag.scan", "Network scan", DIAGNOSTICS, "Scan hosts and ports with nmap", '\u{F0437}', BuiltinAction::Scan),
    b("diag.usb_events", "USB events", DIAGNOSTICS, "Watch USB devices come and go", '\u{F0553}', BuiltinAction::UsbEvents).with_key('u'),
    b("diag.usb_reset", "Reset USB (xHCI)", DIAGNOSTICS, "Restart the USB controller", '\u{F0709}', BuiltinAction::UsbReset).with_key('x'),
    b("diag.preset.errors", "Errors this boot", DIAGNOSTICS, "Read journal errors since this boot", '\u{F0219}', BuiltinAction::Preset(Preset::ErrorsThisBoot)).with_key('j'),
    b("diag.preset.usb", "USB", DIAGNOSTICS, "Read journal lines about USB", '\u{F0219}', BuiltinAction::Preset(Preset::Usb)),
    b("diag.preset.suspend", "Suspend and resume", DIAGNOSTICS, "Read journal lines on suspend and resume", '\u{F0219}', BuiltinAction::Preset(Preset::SuspendResume)),
    b("diag.preset.oom", "Out of memory", DIAGNOSTICS, "Read out-of-memory kills in the journal", '\u{F0219}', BuiltinAction::Preset(Preset::OutOfMemory)),
    b("diag.preset.thermal", "Thermal and throttling", DIAGNOSTICS, "Read the journal on heat and throttling", '\u{F0219}', BuiltinAction::Preset(Preset::Thermal)),
    b("diag.preset.network", "NetworkManager", DIAGNOSTICS, "Read NetworkManager's journal", '\u{F0219}', BuiltinAction::Preset(Preset::NetworkManager)),
    b("diag.preset.live", "Live journal", DIAGNOSTICS, "Follow the journal as it is written", '\u{F0219}', BuiltinAction::Preset(Preset::Live)),
    b("diag.preset.service", "Logs of a service…", DIAGNOSTICS, "Read one service's journal", '\u{F0219}', BuiltinAction::Preset(Preset::ServiceLogs)),
];
