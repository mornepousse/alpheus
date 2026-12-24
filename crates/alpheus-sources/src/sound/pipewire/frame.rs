//! `Arrays`, `pw-dump -m`'s output cut into its top-level JSON arrays, each in one reused buffer.

use std::io::{self, BufRead};

/// The most one array may hold (the whole graph is about 600 KB on a workstation): a stream that
/// never closes its array is an error, not memory without end.
const MAX_ARRAY: usize = 64 << 20;
/// The capacity kept between two arrays: only the first dump is big, the deltas are small.
const KEEP: usize = 64 << 10;

pub(super) struct Arrays<R> {
    input: R,
    buf: Vec<u8>,
    max: usize,
}

impl<R: BufRead> Arrays<R> {
    pub(super) fn new(input: R) -> Self {
        Self { input, buf: Vec::new(), max: MAX_ARRAY }
    }

    /// The next top-level array, as the bytes to parse; `None` when the stream ends between two
    /// arrays. An array cut short by the end of the stream, or a first byte that opens no array,
    /// is handed over as it is: the parser refuses it, as it refuses it today.
    pub(super) fn next_array(&mut self) -> io::Result<Option<&[u8]>> {
        self.buf.clear();
        self.buf.shrink_to(KEEP);
        let first = loop {
            let chunk = fill(&mut self.input)?;
            if chunk.is_empty() {
                return Ok(None);
            }
            let blank = chunk.iter().take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r')).count();
            let found = chunk.get(blank).copied();
            self.input.consume(blank);
            if let Some(b) = found {
                break b;
            }
        };
        self.buf.push(first);
        self.input.consume(1);
        if first != b'[' {
            return Ok(Some(&self.buf));
        }
        let (mut depth, mut in_string, mut escaped) = (1usize, false, false);
        loop {
            let chunk = fill(&mut self.input)?;
            if chunk.is_empty() {
                return Ok(Some(&self.buf));
            }
            let mut used = chunk.len();
            for (i, &b) in chunk.iter().enumerate() {
                if in_string {
                    match (escaped, b) {
                        (true, _) => escaped = false,
                        (false, b'\\') => escaped = true,
                        (false, b'"') => in_string = false,
                        _ => {}
                    }
                } else if b == b'"' {
                    in_string = true;
                } else if b == b'[' {
                    depth += 1;
                } else if b == b']' {
                    depth -= 1;
                    if depth == 0 {
                        used = i + 1;
                        break;
                    }
                }
            }
            if self.buf.len() + used > self.max {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "array too long"));
            }
            self.buf.extend_from_slice(&chunk[..used]);
            self.input.consume(used);
            if depth == 0 {
                return Ok(Some(&self.buf));
            }
        }
    }
}

/// `fill_buf`, retrying an interrupted read as `serde_json`'s reader does.
fn fill<R: BufRead>(input: &mut R) -> io::Result<&[u8]> {
    // The borrow checker refuses the retry loop on the returned slice: ask until a read is no
    // interruption, then take the (already buffered) slice.
    while let Err(e) = input.fill_buf() {
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
    input.fill_buf()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Read};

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
}
