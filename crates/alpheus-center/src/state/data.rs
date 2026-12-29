//! `Data`, what the worker has read.

use crate::backends::energy::profiles::Profiles;
use crate::backends::notifications::dnd_state::DndState;
use crate::displays::output::Output;
use crate::run::worker::update::Update;
use crate::state::loadable::Loadable;
use alpheus_common::backends::bluetooth::device::BtDevice;
use alpheus_common::backends::bluetooth::status::BtStatus;
use alpheus_common::backends::network::status::NetStatus;
use alpheus_common::backends::network::vpn_profile::VpnProfile;
use alpheus_common::backends::network::wifi::WifiNetwork;
use alpheus_common::backends::sound::status::AudioStatus;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::radios::rfkill::airplane::Airplane;
use alpheus_common::wire::battery::BatteryBody;
use alpheus_common::wire::night::NightBody;
use alpheus_common::wire::shield::ShieldBody;

/// What the worker has read, one field per domain that the Home, Sound, Network, Bluetooth and
/// Displays tabs show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Data {
    pub volume: Loadable<Volume>,
    pub brightness: Loadable<u8>,
    pub network: Loadable<NetStatus>,
    pub bluetooth: Loadable<BtStatus>,
    pub dnd: Loadable<DndState>,
    /// `Ready(None)`: the state cannot be told (the tile shows `·`, never off).
    pub keep_awake: Loadable<Option<bool>>,
    /// `Ready(None)`: no keyboard backlight (the slider is not listed).
    pub kbd: Loadable<Option<Kbd>>,
    /// `[quick] night_light`, as `keep_awake`: `Ready(None)` shows `·`.
    pub night_quick: Loadable<Option<bool>>,
    pub profiles: Loadable<Profiles>,
    pub audio: Loadable<AudioStatus>,
    pub displays: Loadable<Vec<Output>>,
    /// The daemon's last battery reading (the Power tab's section).
    pub battery: Loadable<BatteryBody>,
    /// The daemon's Shield state and blocked devices (the Network tab's Shield section).
    pub shield: Loadable<ShieldBody>,
    /// The Displays tab's night light row, as the daemon says it.
    pub night_auto: Loadable<NightBody>,
    /// The Bluetooth tab's paired devices, by name.
    pub paired: Loadable<Vec<BtDevice>>,
    /// The device a connect or disconnect is running on, and which: its row says so.
    pub bt_busy: Option<(String, bool)>,
    /// `Ready(None)`: no switch to show (`[quick] airplane = false`, or no radio): the row is hidden.
    pub airplane: Loadable<Option<Airplane>>,
    /// The saved VPN and WireGuard profiles (Network); none: the section is hidden.
    pub vpn: Loadable<Vec<VpnProfile>>,
    /// The Wi-Fi networks in range (Network), read when the tab is shown and after an action only.
    pub wifi: Loadable<Vec<WifiNetwork>>,
    /// Whether the connection is behind a captive portal (read with the Wi-Fi list).
    pub portal: Loadable<bool>,
}

impl Data {
    /// Keeps a read that is only data for a field; any other update comes back to the app.
    pub(crate) fn store(&mut self, u: Update) -> Option<Update> {
        match u {
            Update::Volume(r) => self.volume = r.into(),
            Update::Brightness(r) => self.brightness = r.into(),
            Update::Network(r) => self.network = r.into(),
            Update::Bluetooth(r) => self.bluetooth = r.into(),
            Update::Paired(r) => self.paired = r.into(),
            Update::Dnd(r) => self.dnd = r.into(),
            Update::Kbd(r) => self.kbd = r.into(),
            Update::NightQuick(r) => self.night_quick = r.into(),
            Update::KeepAwake(r) => self.keep_awake = r.into(),
            Update::Profiles(r) => self.profiles = r.into(),
            Update::Audio(r) => self.audio = r.into(),
            Update::Battery(r) => self.battery = r.into(),
            Update::Shield(r) => self.shield = r.into(),
            Update::NightAuto(r) => self.night_auto = r.into(),
            Update::Airplane(r) => self.airplane = r.into(),
            Update::Vpn(r) => self.vpn = r.into(),
            Update::Wifi(r) => self.wifi = r.into(),
            Update::Portal(r) => self.portal = r.into(),
            other => return Some(other),
        }
        None
    }
}
