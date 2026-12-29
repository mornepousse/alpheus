//! The glyphs of the modules, one constant each. Data only: the builders that draw them are `segments/mod.rs`
//! and its files.

// Material Design glyphs of the Nerd Font, checked by name in the post table
// of JetBrainsMonoNerdFontMono-Regular.ttf (3.4.0).
pub const VOLUME_HIGH: char = '\u{f057e}'; // md-volume_high
pub const VOLUME_MEDIUM: char = '\u{f0580}'; // md-volume_medium
pub const VOLUME_LOW: char = '\u{f057f}'; // md-volume_low
pub const VOLUME_OFF: char = '\u{f0581}'; // md-volume_off (crossed out)
pub const WIFI: char = '\u{f05a9}'; // md-wifi
pub const ETHERNET: char = '\u{f0200}'; // md-ethernet
/// Down: a neutral link icon, never Wi-Fi-specific (a wired machine has no
/// radio to show while the source hasn't said which link it has).
pub const NETWORK_DOWN: char = '\u{f0317}'; // md-lan
pub const VPN: char = '\u{f0582}'; // md-vpn
pub const NETWORK_OTHER: char = '\u{f059f}'; // md-web
pub const OFFLINE: char = '\u{f0c9b}'; // md-network_off
pub const BLUETOOTH: char = '\u{f00af}'; // md-bluetooth
pub const BLUETOOTH_CONNECTED: char = '\u{f00b1}'; // md-bluetooth_connect
/// The launcher's button, left of the workspaces.
pub const LAUNCHER: char = '\u{f0349}'; // md-magnify
/// The media module: the bar's mark, the popup's buttons.
pub const PLAY: char = '\u{f040a}'; // md-play
pub const PAUSE: char = '\u{f03e4}'; // md-pause
pub const SKIP_PREVIOUS: char = '\u{f04ae}'; // md-skip_previous
pub const SKIP_NEXT: char = '\u{f04ad}'; // md-skip_next
/// The Shield module's glyph: on while the mode is on, nothing drawn off.
pub const SHIELD: char = '\u{f0498}'; // md-shield
/// The notifications bell, checked in the 3.4.0 post table.
pub const BELL: char = '\u{f009a}'; // md-bell
pub const BELL_OFF: char = '\u{f009b}'; // md-bell_off (crossed)
/// The keyboard module, and a keyboard among the peripherals.
pub const KEYBOARD: char = '\u{f030c}'; // md-keyboard
/// The failed-units count.
pub const FAILED: char = '\u{f0026}'; // md-alert
pub const MEMORY: char = '\u{f035b}'; // md-memory
pub const CPU: char = '\u{f061a}'; // md-chip
pub const THERMOMETER: char = '\u{f050f}'; // md-thermometer
pub const DOWNLOAD: char = '\u{f01da}'; // md-download
pub const UPLOAD: char = '\u{f0552}'; // md-upload
pub const HARDDISK: char = '\u{f02ca}'; // md-harddisk
pub const GPU: char = '\u{f08ae}'; // md-expansion-card
