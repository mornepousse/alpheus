//! The QR code of the payload, as a `Picture` the card draws.
//!
//! The payload's bytes, error correction Medium (a phone reads a code off a screen, no
//! damage to survive), no boosting.
//!
//! qrcodegen keeps its own, unwiped copies of the payload while it encodes: the process is undumpable
//! (`harden`) and ends when the card closes.
//!
//! Never:
//! - raise the error correction on its own: a bigger code means smaller modules on the card.
//!
//! See: docs/features/network.md.

use alpheus_card::card::picture::Picture;
use alpheus_card::secret::Secret;
use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};

/// The code of `payload`, `None` when it does not fit the largest version. The mask is qrcodegen's
/// own choice (the standard leaves it to the encoder, every mask reads the same).
pub fn encode(payload: &Secret) -> Option<Picture> {
    encode_with(payload, None)
}

/// `encode` with the mask forced when `mask` is given (the tests pin qrencode's).
pub(super) fn encode_with(payload: &Secret, mask: Option<Mask>) -> Option<Picture> {
    let code = qr_code(payload, mask)?;
    let size = u16::try_from(code.size()).ok()?;
    Picture::new(size, (0..code.size()).flat_map(|y| (0..code.size()).map(move |x| (x, y))).map(|(x, y)| code.get_module(x, y)))
}

/// The code `encode` and `encode_with` draw: the one place the error correction and the versions are set.
pub(super) fn qr_code(payload: &Secret, mask: Option<Mask>) -> Option<QrCode> {
    let segments = [QrSegment::make_bytes(payload.bytes())];
    QrCode::encode_segments_advanced(&segments, QrCodeEcc::Medium, Version::MIN, Version::MAX, mask, false).ok()
}
