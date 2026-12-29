//! `HeadsetMode`, a Bluetooth headset's two modes: Hi-Fi or call.

// The headset.

/// A Bluetooth headset's two modes: Hi-Fi playback (A2DP) or call mode with a microphone (HSP/HFP).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadsetMode {
    HiFi,
    Mic,
}
