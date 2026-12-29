//! HKDF-SHA256 with an empty salt and no info, into a wiped buffer.

use aes::cipher::generic_array::GenericArray;
use alpheus_card::secret::wipe_bytes;
use sha2::{Digest, Sha256};

use super::Wiped;

/// HKDF-SHA256 (RFC 5869) with no salt and no info, to at most one hash (32 bytes); all this
/// exchange needs. An absent salt is a hash's length of zeros, as in egg_hkdf_perform.
pub(super) fn hkdf_sha256<const N: usize>(ikm: &[u8], okm: &mut Wiped<N>) {
    const { assert!(N <= 32) };
    let mut prk = Wiped([0u8; 32]);
    hmac_sha256(&[0u8; 32], &[ikm], &mut prk);
    let mut t1 = Wiped([0u8; 32]);
    hmac_sha256(&prk.0, &[&[1]], &mut t1);
    okm.0.copy_from_slice(&t1.0[..N]);
}

/// HMAC-SHA256 (RFC 2104) for a key of at most one block, over the concatenation of `parts`.
/// The pads and the inner hash are wiped; the `Sha256` states, which hold the keyed block's
/// compression, are not (sha2 does not wipe them): best effort.
fn hmac_sha256(key: &[u8; 32], parts: &[&[u8]], out: &mut Wiped<32>) {
    let mut pad = Wiped([0u8; 64]);
    for (p, k) in pad.0.iter_mut().zip(key) {
        *p = k ^ 0x36;
    }
    pad.0[32..].fill(0x36);
    let mut inner = Sha256::new();
    inner.update(&pad.0);
    for part in parts {
        inner.update(part);
    }
    let mut inner_hash = GenericArray::default();
    inner.finalize_into(&mut inner_hash);
    for (p, k) in pad.0.iter_mut().zip(key) {
        *p = k ^ 0x5C;
    }
    pad.0[32..].fill(0x5C);
    let mut outer = Sha256::new();
    outer.update(&pad.0);
    outer.update(inner_hash.as_slice());
    wipe_bytes(&mut inner_hash);
    outer.finalize_into(GenericArray::from_mut_slice(&mut out.0));
}
