use super::*;

/// The prompter's private key of the reference vector: the bytes 1 to 192.
fn prompter_private() -> [u8; LEN] {
    std::array::from_fn(|i| (i + 1) as u8)
}

/// The client's private key of the reference vector: the first seed (104) whose shared secret has a
/// leading zero byte, so the vector also pins the secret's left padding to 192 bytes.
fn client_private() -> [u8; LEN] {
    std::array::from_fn(|i| {
        let b = ((i * 7 + 104) % 256) as u8;
        if i == 0 { b & 0x7F } else { b }
    })
}

const VECTOR_IV: [u8; IV] = [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xAB, 0xAC, 0xAD, 0xAE, 0xAF];

fn opened(exchange: &Exchange, sent: &str) -> Option<Vec<u8>> {
    let mut out = Secret::new();
    exchange.open(sent, &mut out).then(|| out.bytes().to_vec())
}

#[test]
fn round_trip() {
    let mut prompter = Exchange::new();
    let mut client = Exchange::new();
    assert!(client.receive(&prompter.begin()));
    assert!(prompter.receive(&client.begin()));
    let sent = prompter.send(b"p\xc3\xa9ss").unwrap();
    assert_eq!(opened(&client, &sent).as_deref(), Some(&b"p\xc3\xa9ss"[..]));
}

#[test]
fn round_trip_at_every_padding_length() {
    // 0 to 33 bytes crosses two block boundaries: a full block of padding at 0, 16 and 32.
    let mut prompter = Exchange::new();
    let mut client = Exchange::new();
    assert!(client.receive(&prompter.begin()));
    assert!(prompter.receive(&client.begin()));
    for n in 0..=33 {
        let secret = vec![b'x'; n];
        let sent = prompter.send(&secret).unwrap();
        assert_eq!(opened(&client, &sent), Some(secret), "length {n}");
    }
    let longest = vec![b'y'; CAPACITY];
    let sent = prompter.send(&longest).unwrap();
    assert_eq!(opened(&client, &sent), Some(longest));
    assert_eq!(prompter.send(&[b'z'; CAPACITY + 1]), None);
}

#[test]
fn send_needs_the_peer_key() {
    assert_eq!(Exchange::new().send(b"pw"), None);
}

#[test]
fn wrong_key_fails() {
    let mut prompter = Exchange::new();
    let mut client = Exchange::new();
    let mut third = Exchange::new();
    assert!(client.receive(&prompter.begin()));
    assert!(third.receive(&prompter.begin()));
    assert!(prompter.receive(&client.begin()));
    let sent = prompter.send(b"secret").unwrap();
    assert_eq!(opened(&third, &sent), None);
}

#[test]
fn bad_strings_refused() {
    let good = Exchange::new().begin();
    let public = good.strip_prefix("[sx-aes-1]\n").unwrap();
    for bad in [
        String::new(),
        public.to_owned(),                                        // no [sx-aes-1] header
        format!("[sx-aes-2]\n{public}"),                          // another protocol
        "[sx-aes-1]\n".to_owned(),                                // no public key
        "[sx-aes-1]\npublic=AA$A\n".to_owned(),                   // not base64
        "[sx-aes-1]\npublic=AAA\n".to_owned(),                    // base64 without its padding
        "[sx-aes-1]\npublic=\n".to_owned(),                       // empty key
        format!("[sx-aes-1]\npublic={}\n", b64(&[1u8; LEN + 1])), // 193 significant bytes
        format!("[sx-aes-1]\npublic={}\n", b64(&[1])),            // 1: a degenerate key
        format!("[sx-aes-1]\npublic={}\n", b64(&PRIME)),          // p itself
    ] {
        assert!(!Exchange::new().receive(&bad), "{bad:?}");
    }
    let mut p_minus_one = PRIME;
    p_minus_one[LEN - 1] -= 1;
    assert!(!Exchange::new().receive(&format!("[sx-aes-1]\npublic={}\n", b64(&p_minus_one))));
}

#[test]
fn a_leading_zero_byte_on_the_peer_key_is_accepted() {
    // gcr built on GnuTLS exports the key as a signed integer: a zero byte before a high bit.
    let mut prompter = Exchange::new();
    let client = Exchange::new();
    let mut padded = vec![0u8];
    padded.extend_from_slice(&client.public);
    assert!(prompter.receive(&format!("[sx-aes-1]\npublic={}\n", b64(&padded))));
}

#[test]
fn key_file_layout_is_tolerated() {
    // GKeyFile allows blank lines, comments and spaces around '=', and keys in any order.
    let mut prompter = Exchange::new();
    let client = Exchange::new();
    let begin = client.begin();
    let public = begin.strip_prefix("[sx-aes-1]\npublic=").unwrap().trim_end();
    let loose = format!("\n# comment\n[sx-aes-1]\nother=1\npublic = {public}\n");
    assert!(prompter.receive(&loose));
}

#[test]
fn begin_is_the_key_file_of_gcr() {
    let begin = Exchange::new().begin();
    let public = begin.strip_prefix("[sx-aes-1]\npublic=").unwrap();
    assert!(public.ends_with('\n') && !public[..public.len() - 1].contains('\n'));
}

// The reference vector was computed by an implementation independent of this one: Python's own
// integers for the modexp and pyca/cryptography for HKDF-SHA256 and AES-128-CBC with PKCS#7.
// The prime of the script was checked equal to gcr's `dh_group_1536_prime` (egg/egg-dh.c).
// Reproduce it in an empty `mktemp -d` with the script below saved as vector.py and
//   nix shell --impure --expr 'with import <nixpkgs> {}; python3.withPackages (p: [p.cryptography])' \
//     -c python3 -I vector.py
//
//   import base64
//   from cryptography.hazmat.primitives.kdf.hkdf import HKDF
//   from cryptography.hazmat.primitives import hashes, padding
//   from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
//   P = int("<the 1536-bit prime of RFC 3526 group 5, hex>", 16)
//   minimal = lambda n: n.to_bytes((n.bit_length() + 7) // 8, "big")
//   a = int.from_bytes(bytes(range(1, 193)), "big")
//   seed = 0
//   while True:
//       b = int.from_bytes(bytes(((i * 7 + seed) % 256) & (0x7F if i == 0 else 0xFF)
//                                for i in range(192)), "big")
//       shared = pow(pow(2, a, P), b, P)
//       if shared < 1 << (191 * 8): break          # seed 104: a leading zero byte
//       seed += 1
//   key = HKDF(algorithm=hashes.SHA256(), length=16, salt=None, info=b"") \
//       .derive(shared.to_bytes(192, "big"))
//   iv = bytes(range(0xA0, 0xB0))
//   padder = padding.PKCS7(128).padder()
//   plain = padder.update("pé".encode() + b"ss") + padder.finalize()
//   enc = Cipher(algorithms.AES(key), modes.CBC(iv)).encryptor()
//   ct = enc.update(plain) + enc.finalize()
//   b64 = lambda x: base64.b64encode(x).decode()
//   print(b64(minimal(pow(2, b, P))), key.hex())
//   print(f"[sx-aes-1]\npublic={b64(minimal(pow(2, a, P)))}\nsecret={b64(ct)}\niv={b64(iv)}\n")
const VECTOR_CLIENT_PUBLIC: &str = "vFFj0R+W8AxuCIVPJ3xt1A0RYz+rFTfYaUxIXpvYyv+0XTl2vZUuMuERjKnwybEj8mEgfbPcJjmdpfb/SlHWyNxdQ8Nr/8Mc1GdSLH4cAS1zg57ZxIKiW5V6gRqQXdgZGZXK3h4NycLiNOIbUeHg1A9ds13/DZWdPnz3T6OfDXO6y7nfwDuIIWTpHEuTjjj/3wBzz4mpKs4u0xPDDyvp76JmLne6nXy58kZO5iwBaOY6IftSfE3LCLvZN6yUwUad";
const VECTOR_KEY: [u8; KEY] = [0x5f, 0x8f, 0x20, 0x3c, 0xbb, 0xf2, 0x39, 0xd8, 0xe5, 0xb4, 0x7d, 0xb6, 0x94, 0x21, 0x5a, 0xe5];
const VECTOR_EXCHANGE: &str = "[sx-aes-1]\npublic=LASsBjWLE4ye+NUvO/errmtiyLcQfDSijVjojJ9mDAmUW/kpFX+zlT699a/uF3dvmZDKlNTVbc1n79bQ3fXcrvrpQUcgI5qT+mSZ4kAbDcAm3ydYJh0OmA7JZPp/pz1EJTpFQ6ArfvkTcuqU5nN40bA4en3zmYf0VYW+zGY4sk0RSOBhXo7FMmMhxCPa9xj3U/4TQZ8T0TFkNrMHSup2o+fyjwHk4D9KxpcDWQ/cdn7nNz6DlcoPQamkrivMSjmx\nsecret=4DntNxdZNFGirzEcvw6tiw==\niv=oKGio6SlpqeoqaqrrK2urw==\n";

#[test]
fn reference_vector() {
    let mut prompter = Exchange::fixed(&prompter_private(), VECTOR_IV);
    let mut client = Exchange::fixed(&client_private(), VECTOR_IV);
    assert_eq!(client.begin(), format!("[sx-aes-1]\npublic={VECTOR_CLIENT_PUBLIC}\n"));
    assert!(prompter.receive(&client.begin()));
    assert_eq!(prompter.key.as_deref().map(|k| k.0), Some(VECTOR_KEY));
    assert_eq!(prompter.send(b"p\xc3\xa9ss").as_deref(), Some(VECTOR_EXCHANGE));
    assert!(client.receive(&prompter.begin()));
    assert_eq!(opened(&client, VECTOR_EXCHANGE).as_deref(), Some(&b"p\xc3\xa9ss"[..]));
}

#[test]
fn oo7_vector_opens() {
    // oo7 0.7.3, server/src/gnome/secret_exchange.rs, test_retrieve: an AES key and a final
    // exchange string recorded from a gcr session.
    let exchange = "[sx-aes-1]\npublic=/V6FpknNXlOGJwPqXtN0RaED2bS5JyYbftv7WbD0gWiVTMoNgxkAuOX2g+zUO/4TdfBJ6viPRcNdYV+KcxskGvhYouFXs+IgKqNO0MF0CNnWra1I6G56SM4Bgstkx9M5J+1f83l/BTAxlLsAppeLkqEEVSQoy9jXhPOrl5XlIzF2DvriYh+FInB7SFz4VzE3KVq40p7tA9+iAVQg1o9qkQHLazFb1DfbWRgvhDVhwNkk1fIlepIeM426gdmHIAxP\nsecret=DBeLBvEgGuGygDm+XnkxyQ==\niv=8e3N+gx553PgQlfTKRK3JA==";
    let key = [204, 53, 139, 40, 55, 167, 183, 240, 191, 252, 186, 174, 28, 36, 229, 26];
    assert_eq!(opened(&Exchange::with_key(key), exchange).as_deref(), Some(&b"password"[..]));
}

#[test]
fn open_refuses_a_broken_ciphertext() {
    let mut prompter = Exchange::new();
    let mut client = Exchange::new();
    assert!(client.receive(&prompter.begin()));
    assert!(prompter.receive(&client.begin()));
    let sent = prompter.send(b"pw").unwrap();
    let no_iv = sent.lines().filter(|l| !l.starts_with("iv=")).collect::<Vec<_>>().join("\n");
    assert_eq!(opened(&client, &no_iv), None);
    let short = sent.replace(&field(&sent, "secret"), &b64(&[0u8; 15]));
    assert_eq!(opened(&client, &short), None);
    let short_iv = sent.replace(&field(&sent, "iv"), &b64(&[0u8; 8]));
    assert_eq!(opened(&client, &short_iv), None);
    let long = sent.replace(&field(&sent, "secret"), &b64(&[0u8; MAX_PADDED + 16]));
    assert_eq!(opened(&client, &long), None);
}

fn field(sent: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    sent.lines().find_map(|l| l.strip_prefix(prefix.as_str())).unwrap().to_owned()
}

#[test]
fn hkdf_matches_rfc_5869_case_3() {
    // RFC 5869, A.3: SHA-256, 22 bytes of 0x0b, no salt, no info; the first 16 bytes of the OKM.
    let mut okm = Wiped([0u8; KEY]);
    hkdf_sha256(&[0x0b; 22], &mut okm);
    assert_eq!(okm.0, [0x8d, 0xa4, 0xe7, 0x75, 0xa5, 0x63, 0xc1, 0x8f, 0x71, 0x5f, 0x80, 0x2a, 0x06, 0x3c, 0x5a, 0x31]);
}

#[test]
fn base64_matches_rfc_4648() {
    for (plain, coded) in
        [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")]
    {
        assert_eq!(b64(plain.as_bytes()), coded);
        assert_eq!(unb64(coded).as_deref(), Some(plain.as_bytes()));
    }
    assert_eq!(b64(&[0xfb, 0xff]), "+/8=");
    assert_eq!(unb64("+/8=").as_deref(), Some(&[0xfb, 0xff][..]));
    for bad in ["Zg", "Zg=", "Z===", "Zm9v=", "Zm-v", "Zg==Zg==", "Zh=="] {
        assert_eq!(unb64(bad), None, "{bad}");
    }
}

#[test]
fn keys_are_wiped_on_drop() {
    let mut key = std::mem::ManuallyDrop::new(Wiped([0xA5u8; KEY]));
    // SAFETY: dropped once and never used as a key again; the bytes are read only to check them.
    unsafe { std::mem::ManuallyDrop::drop(&mut key) };
    assert!(key.0.iter().all(|&b| b == 0));
}

#[test]
fn the_keys_are_held_in_wiped_buffers() {
    let mut prompter = Exchange::new();
    assert!(prompter.receive(&Exchange::new().begin()));
    let _private: &Wiped<LEN> = &prompter.private;
    let _key: &Wiped<KEY> = prompter.key.as_deref().unwrap();
}

/// The `Locked:` figure of the mapping of `/proc/self/smaps` that holds `addr`, in kB: this test
/// process's own map, nothing else's.
fn locked_kb(addr: usize) -> u64 {
    let smaps = std::fs::read_to_string("/proc/self/smaps").unwrap();
    let mut inside = false;
    for line in smaps.lines() {
        let range = line.split_whitespace().next().and_then(|r| r.split_once('-'));
        if let Some((Ok(start), Ok(end))) = range.map(|(a, b)| (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16))) {
            inside = (start..end).contains(&addr);
        } else if inside && let Some(kb) = line.strip_prefix("Locked:") {
            return kb.trim().trim_end_matches("kB").trim().parse().unwrap();
        }
    }
    panic!("no mapping holds the address");
}

/// Whether `mlock` can succeed here at all: a zero `RLIMIT_MEMLOCK` (some CI sandboxes) refuses
/// every lock, and the lock is best effort.
fn can_lock() -> bool {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: `limit` is a valid, writable rlimit.
    unsafe { libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut limit) == 0 && limit.rlim_cur >= 64 * 1024 }
}

#[test]
fn the_keys_are_locked_in_memory() {
    if !can_lock() {
        return;
    }
    let mut prompter = Exchange::new();
    assert!(prompter.receive(&Exchange::new().begin()));
    let private: &Locked<LEN> = &prompter.private;
    let key: &Locked<KEY> = prompter.key.as_ref().unwrap();
    let shared: Locked<LEN> = shared_secret(&U1536::from_u8(2), private);
    for addr in [private.0.as_ptr() as usize, key.0.as_ptr() as usize, shared.0.as_ptr() as usize] {
        assert!(locked_kb(addr) > 0, "an mlocked page");
    }
}

#[test]
fn the_public_key_is_minimal_big_endian() {
    // Private key 1: the public key is the generator, 2, one byte as gcry_mpi_aprint writes it.
    let mut one = [0u8; LEN];
    one[LEN - 1] = 1;
    assert_eq!(Exchange::fixed(&one, VECTOR_IV).begin(), "[sx-aes-1]\npublic=Ag==\n");
}

#[test]
fn each_send_draws_a_new_iv() {
    let mut prompter = Exchange::new();
    assert!(prompter.receive(&Exchange::new().begin()));
    let (first, second) = (prompter.send(b"pw").unwrap(), prompter.send(b"pw").unwrap());
    assert_ne!(field(&first, "iv"), field(&second, "iv"));
    assert_ne!(field(&first, "secret"), field(&second, "secret"));
}

#[test]
fn the_key_is_derived_once() {
    // gcr_secret_exchange_receive derives only on the first message; later ones keep the key.
    let mut prompter = Exchange::new();
    let mut client = Exchange::new();
    assert!(client.receive(&prompter.begin()));
    assert!(prompter.receive(&client.begin()));
    assert!(prompter.receive(&Exchange::new().begin()));
    let sent = prompter.send(b"pw").unwrap();
    assert_eq!(opened(&client, &sent).as_deref(), Some(&b"pw"[..]));
}
