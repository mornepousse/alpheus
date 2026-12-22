//! The vocabulary the daemon's parts share: data that crosses from one part to another and that
//! neither side defines. The views the bar paints, the asks one feature sends another, and the
//! few types every popup names.
//!
//! Never: hold logic. A type here is a plain struct or enum with constructors and tiny pure
//! accessors; what decides something lives with its caller. It names only std, `alpheus_common`,
//! `alpheus_base` and `alpheus_config`, besides the one paint type `PaintCtx` carries.
//! See: docs/ARCHITECTURE.md

mod battery;
mod incoming;
mod indicators;
mod media;
mod notify;
mod popup;
mod quick;
mod shield;
mod timer;

pub use battery::{BATTERY_FULL, Battery, Charge, ChargeLimit, Peripheral, PeripheralKind, PowerState};
pub use incoming::{Action, Incoming, Urgency};
pub use indicators::{CAMERA, Capture, Indicator, MAX_NAMES, MIC, OFF_DELAY, Privacy, RECORDER, SCREEN};
pub use media::{Control, MediaView};
pub use notify::NotifyView;
pub use popup::{Anchor, ModulePopup, OverlayKind, PaintCtx, Placement, PopupKind};
pub use quick::{Focus, SOURCE};
pub use shield::{ShieldAsk, ShieldView};
pub use timer::{ChipLook, DONE, TIMER, TimerChip};
