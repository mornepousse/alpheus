use crate::sound::pipewire::frame::{Arrays, KEEP};
use std::io::{self, BufReader, Read};

/// Hands out `n` bytes per read, so a token is cut wherever the test wants.
struct Chunks<'a>(&'a [u8], usize);

impl Read for Chunks<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = self.0.len().min(self.1).min(out.len());
        out[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

fn arrays(text: &str, chunk: usize) -> Vec<String> {
    let mut a = Arrays::new(BufReader::with_capacity(chunk, Chunks(text.as_bytes(), chunk)));
    let mut out = Vec::new();
    while let Some(array) = a.next_array().unwrap() {
        out.push(String::from_utf8(array.to_vec()).unwrap());
    }
    out
}

#[test]
fn arrays_split_across_reads_come_out_whole() {
    for chunk in [1, 2, 3, 7, 4096] {
        assert_eq!(arrays("[{\"id\":1}]\n[{\"id\":2},[3]]\n", chunk), ["[{\"id\":1}]", "[{\"id\":2},[3]]"], "{chunk}");
    }
}

#[test]
fn a_bracket_in_a_string_or_after_an_escape_does_not_count() {
    let text = r#"[{"a":"]]["}] [{"b":"x\"]y"}][{"c":"\\"}][1]"#;
    let want = [r#"[{"a":"]]["}]"#, r#"[{"b":"x\"]y"}]"#, r#"[{"c":"\\"}]"#, "[1]"];
    for chunk in [1, 2, 5, 4096] {
        assert_eq!(arrays(text, chunk), want, "{chunk}");
    }
}

#[test]
fn whitespace_between_arrays_goes_and_an_empty_array_is_an_array() {
    assert_eq!(arrays("\n \r\n[]\n\n\t[ ]  \n", 3), ["[]", "[ ]"]);
    assert!(arrays("", 4096).is_empty() && arrays(" \n\n", 4096).is_empty());
}

#[test]
fn a_truncated_array_and_a_non_array_are_left_to_the_parser() {
    assert_eq!(arrays("[1][{\"id\": 1", 2), ["[1]", "[{\"id\": 1"]);
    let got = arrays("{\"id\":1}", 4096);
    assert!(got[0] == "{" && serde_json::from_slice::<Vec<u8>>(got[0].as_bytes()).is_err());
}

#[test]
fn the_buffer_is_reused_and_does_not_keep_a_big_array() {
    let big = format!("[{}0]", "0,".repeat(200_000));
    let text = format!("{big}[1]");
    let mut a = Arrays::new(text.as_bytes());
    assert_eq!(a.next_array().unwrap().unwrap().len(), big.len());
    assert_eq!(a.next_array().unwrap().unwrap(), b"[1]");
    assert!(a.buf.capacity() <= KEEP, "{}", a.buf.capacity());
}

#[test]
fn an_array_over_the_cap_is_an_error() {
    let mut a = Arrays::new(&b"[0,0,0,0,0,0]"[..]);
    a.max = 8;
    assert_eq!(a.next_array().unwrap_err().kind(), io::ErrorKind::InvalidData);
}

#[test]
fn an_interrupted_read_is_retried_and_another_error_is_passed_on() {
    struct Flaky(u8);
    impl Read for Flaky {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            self.0 += 1;
            match self.0 {
                1 => Err(io::ErrorKind::Interrupted.into()),
                2 => Ok(b"[1]".as_slice().read(out)?),
                _ => Err(io::ErrorKind::BrokenPipe.into()),
            }
        }
    }
    let mut a = Arrays::new(BufReader::new(Flaky(0)));
    assert_eq!(a.next_array().unwrap().unwrap(), b"[1]");
    assert_eq!(a.next_array().unwrap_err().kind(), io::ErrorKind::BrokenPipe);
}
