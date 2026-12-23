//! The vocabulary the daemon's parts share: data that crosses from one part to another and that
//! neither side defines. The views the bar paints, the asks one feature sends another, and the
//! few types every popup names.
//!
//! Never: hold logic. A type here is a plain struct or enum with constructors and tiny pure
//! accessors; what decides something lives with its caller. It names only std, `alpheus_common`,
//! `alpheus_base` and `alpheus_config`.
//! See: docs/ARCHITECTURE.md

mod battery;
mod capture;
mod indicator;
mod media;
mod notify;
mod popup;
mod quick;
mod shield;
mod timer;

pub use battery::{BATTERY_FULL, Battery, Charge, ChargeLimit, Peripheral, PeripheralKind, PowerState};
pub use capture::{CAMERA, Capture, MIC, SCREEN};
pub use indicator::{Indicator, MAX_NAMES};
pub use media::{Control, MediaView};
pub use notify::{Action, BATTERY_TAG, FAILED_TAG, Incoming, NotifyView, Urgency};
pub use popup::{Anchor, ModulePopup, OverlayKind, Placement, PopupKind};
pub use quick::{FAILED_SHOWN, Focus, NightRow, SOURCE};
pub use shield::{ERR_BUSY, QuickOut, ShieldAsk, ShieldView, UsbDevice};
pub use timer::{ChipLook, DONE, TIMER, TimerChip};
