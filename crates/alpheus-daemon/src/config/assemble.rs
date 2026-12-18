//! What `bar.toml` holds, section by section (`Raw`), and the checks that turn it into a
//! `BarConfig`. Moved out of `config.rs` for room.

use super::*;

/// One value read as `T`, the error reduced to its message.
#[inline(never)]
pub(super) fn read<'de, T: Deserialize<'de>>(value: impl IntoDeserializer<'de, toml::de::Error>) -> Result<T, String> {
    T::deserialize(value.into_deserializer()).map_err(|e| e.message().to_string())
}

/// What `bar.toml` holds, read one section at a time (`Raw::from_table`): each section is its own
/// `Deserialize` call (`read`), so the compiler keeps one visitor per section instead of folding them
/// into a single one for the whole file. The words of an error are the derive's: same messages, and the
/// first in the keys' alphabetical order (the table is a sorted map).
macro_rules! raw {
    ($($key:ident: $ty:ty = $default:expr,)*) => {
        pub(super) struct Raw { $(pub(super) $key: $ty,)* }

        impl Raw {
            pub(super) fn from_table(text: &str) -> Result<Raw, String> {
                let table = DeTable::parse(text).map_err(|e| e.message().to_string())?.into_inner();
                let mut raw = Raw { $($key: $default,)* };
                for (key, value) in table {
                    match &**key.get_ref() {
                        $(stringify!($key) => raw.$key = read(value)?,)*
                        _ => {
                            const KEYS: &[&str] = &[$(stringify!($key)),*];
                            return Err(<toml::de::Error as serde::de::Error>::unknown_field(key.get_ref(), KEYS).message().to_string());
                        }
                    }
                }
                Ok(raw)
            }
        }
    };
}

raw! {
    modules: Option<Vec<ModuleId>> = None,
    height: u32 = DEFAULT_HEIGHT,
    font: FontConfig = Default::default(),
    clock: ClockConfig = Default::default(),
    workspaces: WorkspacesConfig = Default::default(),
    actions: ActionsConfig = Default::default(),
    resources: ResourcesConfig = Default::default(),
    battery: BatteryConfig = Default::default(),
    tray: TrayConfig = Default::default(),
    media: MediaConfig = Default::default(),
    privacy: PrivacyConfig = Default::default(),
    failed: FailedConfig = Default::default(),
    notifications: NotificationsConfig = Default::default(),
    osd: OsdConfig = Default::default(),
    quick: QuickConfig = Default::default(),
    power: PowerConfig = Default::default(),
    timer: TimerConfig = Default::default(),
    keyboard: KeyboardConfig = Default::default(),
    clipboard: ClipboardConfig = Default::default(),
    displays: DisplaysConfig = Default::default(),
    hooks: HooksConfig = Default::default(),
    shield: ShieldConfig = Default::default(),
    captures: CapturesConfig = Default::default(),
    auto: AutoConfig = Default::default(),
    voice: VoiceConfig = Default::default(),
    network: NetworkConfig = Default::default(),
    bindings: BTreeMap<ModuleId, ButtonBindings> = Default::default(),
    tooltips: bool = true,
}

/// `n` with the app name of each rule trimmed.
pub(super) fn with_trimmed_apps(n: &NotificationsConfig) -> NotificationsConfig {
    let mut n = n.clone();
    for r in &mut n.rules {
        r.app = r.app.trim().to_string();
    }
    n
}
