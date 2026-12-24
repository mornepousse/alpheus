//! `Refusal`, why no code is made, and what the card says of it.

/// Why no code is made; `message` is what the card says, word for word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotConnected,
    Enterprise,
    EnhancedOpen,
    NotStored,
    BadName,
    NoSecret,
    NoNmcli,
    /// The active connection or the profile could not be read (nmcli failed, or answered nonsense).
    NoState,
    /// A WEP passphrase: NetworkManager derives the key from it, the stored text is not the key.
    Unsupported,
}

impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Refusal::NotConnected => "Not connected to a Wi-Fi network",
            Refusal::Enterprise => "Enterprise networks cannot be shared by QR code",
            Refusal::EnhancedOpen => "Enhanced Open networks cannot be shared by QR code",
            Refusal::NotStored => "The password is not stored here: no QR code is possible",
            Refusal::BadName => "This network's name cannot be put in a QR code",
            Refusal::NoSecret => "Could not read the password",
            Refusal::NoNmcli => "Could not run nmcli",
            Refusal::NoState => "Could not read the Wi-Fi state",
            Refusal::Unsupported => "WEP passphrases cannot be shared by QR code",
        }
    }
}
