//! gcr's `sx-aes-1` secret exchange: how the typed password reaches gnome-keyring without crossing
//! the session bus in clear.
//!
//! Each side sends a Diffie-Hellman public key over the 1536-bit IKE MODP group (RFC 3526,
//! group 5; generator 2), both derive the same 16-byte AES key with HKDF-SHA256 (no salt, no info)
//! from the shared secret, and the password travels AES-128-CBC encrypted, PKCS#7 padded, under a
//! random 16-byte IV. The messages are GKeyFile groups `[sx-aes-1]` with base64 fields `public`,
//! `secret` and `iv`.
//!
//! Byte compatibility follows gcr's `gcr/gcr-secret-exchange.c` and egg's `egg-dh-libgcrypt.c`
//! (GNOME GitLab, main) and oo7's `server/src/gnome/secret_exchange.rs` and
//! `server/src/gnome/crypto/native.rs` (0.7.3):
//! - the public key is the minimal big-endian integer (`gcry_mpi_aprint` USG, oo7's
//!   `to_bytes_be`); a peer's key may carry leading zero bytes (gcr on GnuTLS exports it signed);
//! - the shared secret is left padded with zeros to the prime's 192 bytes before HKDF
//!   (`egg_dh_gen_secret`: "Pad the secret with zero bytes to match length of prime in bytes");
//! - the private key is 1535 random bits, as `egg_dh_gen_pair` clears the bits above `pbits - 1`;
//! - the key is derived once, on the first message received (`gcr_secret_exchange_receive`).
//!
//! The arithmetic is crypto-bigint's constant-time Montgomery `pow`, the block cipher is RustCrypto's
//! `aes`; CBC, PKCS#7, HMAC, HKDF and base64 are the few lines below, checked against RFC vectors
//! and a reference exchange from an independent implementation (`exchange/tests.rs`).
//! See docs/decisions.md, "The keyring prompt's crypto".
//!
//! Never:
//! - hold a private key, a shared secret, a derived key or a plain text outside a `Wiped` buffer or
//!   `alpheus_card::secret::Secret`; never `Clone` or `Debug` them;
//! - log anything of an exchange: the public parts are harmless, but a fixed word costs nothing.

use std::sync::LazyLock;
use std::sync::atomic::{Ordering, compiler_fence};

use aes::Aes128;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use alpheus_card::secret::{CAPACITY, Secret, wipe_bytes};
use crypto_bigint::modular::{FixedMontyForm, FixedMontyParams};
use crypto_bigint::{Odd, U1536};
use sha2::{Digest, Sha256};

/// The prime's length in bytes: the length of a private key and of the padded shared secret.
const LEN: usize = 192;
const KEY: usize = 16;
const IV: usize = 16;
const BLOCK: usize = 16;
/// The longest plain text (`CAPACITY`) once padded: PKCS#7 always adds at least one byte.
const MAX_PADDED: usize = (CAPACITY / BLOCK + 1) * BLOCK;
const GROUP: &str = "sx-aes-1";

/// RFC 3526 group 5, byte for byte gcr's `dh_group_1536_prime` (egg/egg-dh.c).
const PRIME: [u8; LEN] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xC9, 0x0F, 0xDA, 0xA2, 0x21, 0x68, 0xC2, 0x34, 0xC4, 0xC6, 0x62, 0x8B, 0x80, 0xDC,
    0x1C, 0xD1, 0x29, 0x02, 0x4E, 0x08, 0x8A, 0x67, 0xCC, 0x74, 0x02, 0x0B, 0xBE, 0xA6, 0x3B, 0x13, 0x9B, 0x22, 0x51, 0x4A, 0x08, 0x79,
    0x8E, 0x34, 0x04, 0xDD, 0xEF, 0x95, 0x19, 0xB3, 0xCD, 0x3A, 0x43, 0x1B, 0x30, 0x2B, 0x0A, 0x6D, 0xF2, 0x5F, 0x14, 0x37, 0x4F, 0xE1,
    0x35, 0x6D, 0x6D, 0x51, 0xC2, 0x45, 0xE4, 0x85, 0xB5, 0x76, 0x62, 0x5E, 0x7E, 0xC6, 0xF4, 0x4C, 0x42, 0xE9, 0xA6, 0x37, 0xED, 0x6B,
    0x0B, 0xFF, 0x5C, 0xB6, 0xF4, 0x06, 0xB7, 0xED, 0xEE, 0x38, 0x6B, 0xFB, 0x5A, 0x89, 0x9F, 0xA5, 0xAE, 0x9F, 0x24, 0x11, 0x7C, 0x4B,
    0x1F, 0xE6, 0x49, 0x28, 0x66, 0x51, 0xEC, 0xE4, 0x5B, 0x3D, 0xC2, 0x00, 0x7C, 0xB8, 0xA1, 0x63, 0xBF, 0x05, 0x98, 0xDA, 0x48, 0x36,
    0x1C, 0x55, 0xD3, 0x9A, 0x69, 0x16, 0x3F, 0xA8, 0xFD, 0x24, 0xCF, 0x5F, 0x83, 0x65, 0x5D, 0x23, 0xDC, 0xA3, 0xAD, 0x96, 0x1C, 0x62,
    0xF3, 0x56, 0x20, 0x85, 0x52, 0xBB, 0x9E, 0xD5, 0x29, 0x07, 0x70, 0x96, 0x96, 0x6D, 0x67, 0x0C, 0x35, 0x4E, 0x4A, 0xBC, 0x98, 0x04,
    0xF1, 0x74, 0x6C, 0x08, 0xCA, 0x23, 0x73, 0x27, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

static PARAMS: LazyLock<FixedMontyParams<{ U1536::LIMBS }>> = LazyLock::new(|| {
    let prime = Odd::new(U1536::from_be_slice(&PRIME)).expect("the prime is odd");
    // The modulus is public: the variable-time setup leaks nothing.
    FixedMontyParams::new_vartime(prime)
});

/// A fixed buffer of key material, zeroed with volatile writes on drop. Never `Clone` or `Debug`.
struct Wiped<const N: usize>([u8; N]);

impl<const N: usize> Drop for Wiped<N> {
    fn drop(&mut self) {
        wipe_bytes(&mut self.0);
    }
}

/// A `Wiped` buffer on whole pages of its own, `mlock`ed best effort so it stays out of swap, as
/// `alpheus_card::secret::Secret` is: the private key, the shared secret and the AES key. The page
/// alignment keeps the lock its own: `munlock` is per page, not counted, so a neighbour sharing the
/// page would unlock it when dropped.
struct Locked<const N: usize> {
    buf: Box<Page<N>>,
}

#[repr(align(4096))]
struct Page<const N: usize>(Wiped<N>);

impl<const N: usize> Locked<N> {
    fn new() -> Locked<N> {
        let buf = Box::new(Page(Wiped([0u8; N])));
        // SAFETY: the pointer and length describe the box's own, live buffer.
        unsafe { libc::mlock(buf.0.0.as_ptr().cast(), N) };
        Locked { buf }
    }
}

impl<const N: usize> std::ops::Deref for Locked<N> {
    type Target = Wiped<N>;
    fn deref(&self) -> &Wiped<N> {
        &self.buf.0
    }
}

impl<const N: usize> std::ops::DerefMut for Locked<N> {
    fn deref_mut(&mut self) -> &mut Wiped<N> {
        &mut self.buf.0
    }
}

impl<const N: usize> Drop for Locked<N> {
    fn drop(&mut self) {
        // Wiped before the unlock; the buffer's own drop wipes once more.
        wipe_bytes(&mut self.buf.0.0);
        // SAFETY: the same live buffer `new` locked; munlock on an unlocked range is harmless.
        unsafe { libc::munlock(self.buf.0.0.as_ptr().cast(), N) };
    }
}

/// One side of an exchange: a fresh key pair per prompt, the AES key once the peer's key arrived.
pub struct Exchange {
    private: Locked<LEN>,
    /// The public key, minimal big-endian: not a secret.
    public: Vec<u8>,
    key: Option<Locked<KEY>>,
    /// The IV of the reference vector; random otherwise.
    #[cfg(test)]
    iv: Option<[u8; IV]>,
}

impl Default for Exchange {
    fn default() -> Exchange {
        Exchange::new()
    }
}

impl Exchange {
    /// A fresh key pair.
    pub fn new() -> Exchange {
        let mut private = Locked::new();
        loop {
            random(&mut private.0);
            // 1535 bits, as egg_dh_gen_pair clears the bits above the prime's length minus one.
            private.0[0] &= 0x7F;
            if private.0.iter().any(|&b| b != 0) {
                break;
            }
        }
        Exchange::with_private(private)
    }

    fn with_private(private: Locked<LEN>) -> Exchange {
        let public = modpow(&U1536::from_u8(2), &private.0).to_be_bytes();
        let bytes = public.as_ref();
        let first = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
        Exchange {
            private,
            public: bytes[first..].to_vec(),
            key: None,
            #[cfg(test)]
            iv: None,
        }
    }

    /// The first message, and the reply that carries no secret (gcr's `send (NULL)`): the group and
    /// the public key, `"[sx-aes-1]\npublic=<base64>\n"` as GKeyFile writes it.
    pub fn begin(&self) -> String {
        format!("[{GROUP}]\npublic={}\n", b64(&self.public))
    }

    /// Reads the peer's message and, the first time, derives the AES key from its public key.
    /// `false` for a string that is not an `sx-aes-1` group or whose key is not a valid group
    /// element (empty, longer than the prime, 0, 1, p - 1 or beyond).
    pub fn receive(&mut self, peer: &str) -> bool {
        let Some(fields) = parse(peer) else {
            return false;
        };
        if self.key.is_some() {
            return true;
        }
        let Some(mut peer) = fields.public.and_then(unb64).and_then(|b| element(&b)) else {
            return false;
        };
        let shared = shared_secret(&peer, &self.private);
        let mut key = Locked::new();
        hkdf_sha256(&shared.0, &mut key);
        wipe_uint(&mut peer);
        self.key = Some(key);
        true
    }

    /// The reply that carries `secret`: `None` before the peer's key arrived or past `CAPACITY`.
    pub fn send(&self, secret: &[u8]) -> Option<String> {
        let key = self.key.as_ref()?;
        if secret.len() > CAPACITY {
            return None;
        }
        let mut iv = [0u8; IV];
        random(&mut iv);
        #[cfg(test)]
        if let Some(fixed) = self.iv {
            iv = fixed;
        }
        // PKCS#7: n bytes of value n, a whole block when the text fills its last block.
        let n = (secret.len() / BLOCK + 1) * BLOCK;
        let mut padded = Wiped([0u8; MAX_PADDED]);
        padded.0[..secret.len()].copy_from_slice(secret);
        padded.0[secret.len()..n].fill((n - secret.len()) as u8);
        let cipher = Aes128::new(GenericArray::from_slice(&key.0));
        let mut previous = iv;
        for block in padded.0[..n].as_chunks_mut::<BLOCK>().0 {
            for (b, p) in block.iter_mut().zip(previous) {
                *b ^= p;
            }
            cipher.encrypt_block(GenericArray::from_mut_slice(block));
            previous = *block;
        }
        Some(format!("[{GROUP}]\npublic={}\nsecret={}\niv={}\n", b64(&self.public), b64(&padded.0[..n]), b64(&iv)))
    }

    /// The client's side: decrypts the `secret` of `exchange` into `out` (wiped first). `false`
    /// without a key, a field, a whole number of blocks, valid padding or UTF-8 (gcr hands the
    /// secret on as a string), or past `out`'s capacity.
    pub fn open(&self, exchange: &str, out: &mut Secret) -> bool {
        out.wipe();
        let Some(key) = self.key.as_ref() else {
            return false;
        };
        let Some(fields) = parse(exchange) else {
            return false;
        };
        let (Some(text), Some(iv)) = (fields.secret.and_then(unb64), fields.iv.and_then(unb64)) else {
            return false;
        };
        let n = text.len();
        if iv.len() != IV || n == 0 || !n.is_multiple_of(BLOCK) || n > MAX_PADDED {
            return false;
        }
        let cipher = Aes128::new(GenericArray::from_slice(&key.0));
        let mut plain = Wiped([0u8; MAX_PADDED]);
        let mut previous = iv.as_slice();
        for (block, coded) in plain.0[..n].as_chunks_mut::<BLOCK>().0.iter_mut().zip(text.as_chunks::<BLOCK>().0) {
            block.copy_from_slice(coded);
            cipher.decrypt_block(GenericArray::from_mut_slice(block));
            for (b, p) in block.iter_mut().zip(previous) {
                *b ^= p;
            }
            previous = coded.as_slice();
        }
        let pad = usize::from(plain.0[n - 1]);
        if pad == 0 || pad > BLOCK || plain.0[n - pad..n].iter().any(|&b| usize::from(b) != pad) {
            return false;
        }
        let Ok(text) = std::str::from_utf8(&plain.0[..n - pad]) else {
            return false;
        };
        if !text.chars().all(|c| out.push(c)) {
            out.wipe();
            return false;
        }
        true
    }

    /// The exchange of the reference vector: a fixed private key and IV.
    #[cfg(test)]
    fn fixed(private: &[u8; LEN], iv: [u8; IV]) -> Exchange {
        let mut locked = Locked::new();
        locked.0.copy_from_slice(private);
        let mut exchange = Exchange::with_private(locked);
        exchange.iv = Some(iv);
        exchange
    }

    /// An exchange that already holds `key`, to open a string recorded elsewhere.
    #[cfg(test)]
    fn with_key(key: [u8; KEY]) -> Exchange {
        let mut exchange = Exchange::new();
        let mut locked = Locked::new();
        locked.0 = key;
        exchange.key = Some(locked);
        exchange
    }
}

/// `peer ^ private mod p`, left padded to the prime's length, written limb by limb into a locked
/// buffer: no unlocked byte copy of the shared secret is made; the integer itself is wiped.
fn shared_secret(peer: &U1536, private: &Wiped<LEN>) -> Locked<LEN> {
    let mut shared = modpow(peer, &private.0);
    let mut out = Locked::new();
    let size = size_of::<crypto_bigint::Word>();
    for (i, word) in shared.as_words().iter().enumerate() {
        out.0[LEN - size * (i + 1)..LEN - size * i].copy_from_slice(&word.to_be_bytes());
    }
    wipe_uint(&mut shared);
    out
}

/// `base ^ exponent mod p`, constant time in the exponent; the temporaries are wiped.
fn modpow(base: &U1536, exponent: &[u8; LEN]) -> U1536 {
    let mut exponent = U1536::from_be_slice(exponent);
    let mut base = FixedMontyForm::new(base, &PARAMS);
    let mut power = base.pow(&exponent);
    let result = power.retrieve();
    wipe_uint(&mut exponent);
    wipe_uint(base.as_montgomery_mut());
    wipe_uint(power.as_montgomery_mut());
    result
}

/// The peer's public key as a group element: leading zeros dropped, at most the prime's length,
/// and strictly between 1 and p - 1 (0, 1 and p - 1 would force a known shared secret).
fn element(bytes: &[u8]) -> Option<U1536> {
    let first = bytes.iter().position(|&b| b != 0)?;
    let bytes = &bytes[first..];
    if bytes.len() > LEN {
        return None;
    }
    let mut padded = [0u8; LEN];
    padded[LEN - bytes.len()..].copy_from_slice(bytes);
    let value = U1536::from_be_slice(&padded);
    let top = PARAMS.modulus().as_ref().wrapping_sub(&U1536::ONE);
    (value.cmp_vartime(&U1536::ONE).is_gt() && value.cmp_vartime(&top).is_lt()).then_some(value)
}

fn wipe_uint(value: &mut U1536) {
    for word in value.as_mut_words().iter_mut() {
        // SAFETY: `word` is a valid, aligned, exclusive reference to one initialised word.
        unsafe { std::ptr::write_volatile(word, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

/// HKDF-SHA256 (RFC 5869) with no salt and no info, to at most one hash (32 bytes); all this
/// exchange needs. An absent salt is a hash's length of zeros, as in egg_hkdf_perform.
fn hkdf_sha256<const N: usize>(ikm: &[u8], okm: &mut Wiped<N>) {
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

/// The kernel's random source, the one gcr's libgcrypt and GnuTLS draw from.
fn random(buf: &mut [u8]) {
    let mut filled = 0;
    while filled < buf.len() {
        let rest = &mut buf[filled..];
        // SAFETY: the pointer and length describe `rest`, a live, exclusive slice.
        let n = unsafe { libc::getrandom(rest.as_mut_ptr().cast(), rest.len(), 0) };
        if n < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            panic!("no random source");
        }
        filled += n as usize;
    }
}

/// The fields of an `sx-aes-1` group, as GKeyFile reads them: blank lines and `#` comments
/// skipped, spaces around `=` trimmed, keys in any order, the last of a repeated key kept.
struct Fields<'a> {
    public: Option<&'a str>,
    secret: Option<&'a str>,
    iv: Option<&'a str>,
}

fn parse(text: &str) -> Option<Fields<'_>> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next()? != format!("[{GROUP}]") {
        return None;
    }
    let mut fields = Fields { public: None, secret: None, iv: None };
    for line in lines {
        if line.starts_with('[') {
            break;
        }
        let (key, value) = line.split_once('=')?;
        match key.trim_end() {
            "public" => fields.public = Some(value.trim_start()),
            "secret" => fields.secret = Some(value.trim_start()),
            "iv" => fields.iv = Some(value.trim_start()),
            _ => {}
        }
    }
    Some(fields)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding, as `g_base64_encode`.
fn b64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Strict standard base64: whole quads, padding only at the end, no stray bits.
fn unb64(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for (q, quad) in text.as_chunks::<4>().0.iter().enumerate() {
        let last = q == text.len() / 4 - 1;
        let pads = quad.iter().rev().take_while(|&&c| c == b'=').count();
        if pads > 2 || (pads > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &quad[..4 - pads] {
            let v = ALPHABET.iter().position(|&a| a == c)?;
            n = n << 6 | v as u32;
        }
        n <<= 6 * pads as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        let keep = 3 - pads;
        if bytes[keep..].iter().any(|&b| b != 0) {
            return None;
        }
        out.extend_from_slice(&bytes[..keep]);
    }
    Some(out)
}

#[cfg(test)]
mod tests;
