use crate::files::md5::{hex, md5};

#[test]
fn rfc1321_vectors() {
    for (input, want) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
        ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", "d174ab98d277d9f5a5611c2c9f419d9f"),
        ("12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a"),
    ] {
        assert_eq!(hex(&md5(input.as_bytes())), want, "{input:?}");
    }
}

#[test]
fn a_thumbnail_name() {
    assert_eq!(hex(&md5(b"file:///home/user/a%20b.png")), "8636bc335304df3227efbc80fd88d481");
}

/// The padding crosses a block at 55, 56, 63, 64 and 65 bytes.
#[test]
fn block_edges() {
    for (n, want) in [
        (55, "ef1772b6dff9a122358552954ad0df65"),
        (56, "3b0c8ac703f828b04c6c197006d17218"),
        (63, "b06521f39153d618550606be297466d5"),
        (64, "014842d480b571495a4a0363793f7367"),
        (65, "c743a45e0d2e6a95cb859adae0248435"),
    ] {
        assert_eq!(hex(&md5(&vec![b'a'; n])), want, "{n}");
    }
}
