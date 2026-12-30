//! `Update`, what the worker answers.

use crate::app::center::tabs::diagnostics::health_read::HealthRead;
use crate::app::center::tabs::settings::settings_answer::SettingsAnswer;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::backends::energy::profiles::Profiles;
use crate::backends::notifications::dnd_state::DndState;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::units::FailedUnit;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::diag_result::DiagResult;
use crate::run::worker::op::Op;
use alpheus_common::backends::result::BResult;
use alpheus_ipc::backends::bluetooth::device::BtDevice;
use alpheus_ipc::backends::bluetooth::status::BtStatus;
use alpheus_ipc::backends::network::status::NetStatus;
use alpheus_ipc::backends::network::vpn_profile::VpnProfile;
use alpheus_ipc::backends::network::wifi::WifiNetwork;
use alpheus_ipc::backends::sound::status::AudioStatus;
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_ipc::displays::wire::Snapshot;
use alpheus_ipc::radios::kbd_backlight::Kbd;
use alpheus_ipc::radios::rfkill::airplane::Airplane;
use alpheus_ipc::wire::battery::BatteryBody;
use alpheus_ipc::wire::night::NightBody;
use alpheus_ipc::wire::settings::SettingsBody;
use alpheus_ipc::wire::shield::ShieldBody;

/// What the worker answers: a read, or the end of an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    Volume(BResult<Volume>),
    Brightness(BResult<u8>),
    Network(BResult<NetStatus>),
    Bluetooth(BResult<BtStatus>),
    Paired(BResult<Vec<BtDevice>>),
    Dnd(BResult<DndState>),
    KeepAwake(BResult<Option<bool>>),
    Kbd(BResult<Option<Kbd>>),
    NightQuick(BResult<Option<bool>>),
    Profiles(BResult<Profiles>),
    Audio(BResult<AudioStatus>),
    Displays(BResult<Snapshot>),
    Battery(BResult<BatteryBody>),
    Shield(BResult<ShieldBody>),
    NightAuto(BResult<NightBody>),
    Airplane(BResult<Option<Airplane>>),
    Vpn(BResult<Vec<VpnProfile>>),
    Wifi(BResult<Vec<WifiNetwork>>),
    /// Read with the Wi-Fi list (one update more for `Domain::Wifi`).
    Portal(BResult<bool>),
    Settings(Result<SettingsBody, String>),
    /// The answer of a settings question that has one (`SettingsOp::answers`).
    SettingsAnswer(SettingsOp, Result<SettingsAnswer, String>),
    Failed(Scope, BResult<Vec<FailedUnit>>),
    Health(HealthRead),
    Diag(DiagRead, DiagResult),
    /// The daemon's answer to `Op::FailedRefresh` (which has no `Done`).
    Poke(PokeAnswer),
    Done(Op, BResult<()>),
    /// A setting dropped by coalescing a burst (a more recent change to the
    /// same slider replaced it): each `Request::Do` thus gets exactly one
    /// response, `Done` or `Superseded`.
    Superseded(Op),
    /// Sent after each batch: this many requests of the `App` are now fully answered.
    Answered(usize),
}
