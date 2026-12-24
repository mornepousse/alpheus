//! Reading the protocol: the server's `RequestDecoder` (a header line, then bounded blobs) and
//! the client's `decode_reply`, with the header grammar and the bounded field readers they share.

mod fields;
mod header;
mod words;

use self::fields::{cut, number, sized_body, text};
use self::header::{Header, bare_request, parse_header};
use super::dmenu_flags::DmenuFlags;
use super::error::IpcError;
use super::limits::{MAX_DMENU_BYTES, MAX_ERROR, MAX_FEATURE_BODY, MAX_HEADER, MAX_LINES, MAX_SETTINGS_BODY, MAX_SHIELD_BODY};
use super::reply::Reply;
use super::request::Request;
use super::verbs::settings::SettingsVerb;
use crate::displays::wire::MAX_OUTPUTS_BODY;

/// Incremental decoder (the daemon reads without blocking).
#[derive(Debug, Default)]
pub struct RequestDecoder {
    pub(super) buf: Vec<u8>,
    header: Option<Header>,
    /// '\n' seen in the dmenu body so far (lines = newlines + 1).
    newlines: usize,
    done: bool,
    /// Set to the first error `feed` ever returned; once set, every later
    /// `feed` call returns it again without touching any other state.
    poisoned: Option<IpcError>,
}

impl RequestDecoder {
    pub fn new() -> RequestDecoder {
        RequestDecoder::default()
    }

    /// Ok(Some) once a whole request arrived (extra bytes after it → Malformed);
    /// Ok(None): need more. Limits checked as soon as the header is known; the
    /// line count, which only the body reveals, as the body arrives.
    ///
    /// **After an `Err`, the decoder is poisoned and must be discarded** (or
    /// treated as permanently failed): every later `feed` call returns the
    /// same error again and never yields a request, even if the bytes that
    /// follow would otherwise complete a valid one. A connection that sends
    /// something malformed does not get a second chance mid-stream.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Option<Request>, IpcError> {
        if let Some(e) = &self.poisoned {
            return Err(e.clone());
        }
        match self.feed_inner(bytes) {
            Err(e) => {
                self.poisoned = Some(e.clone());
                Err(e)
            }
            ok => ok,
        }
    }

    fn feed_inner(&mut self, bytes: &[u8]) -> Result<Option<Request>, IpcError> {
        if self.done {
            return if bytes.is_empty() { Ok(None) } else { Err(IpcError::Malformed("bytes after the request".into())) };
        }
        let (header, bytes) = match self.header.clone() {
            Some(h) => (h, bytes),
            None => match self.take_header(bytes)? {
                Some(taken) => taken,
                None => return Ok(None),
            },
        };
        match header {
            Header::Dmenu { prompt, body, flags } => self.dmenu(bytes, prompt, body, flags),
            Header::OutputsTry { body } => match self.fill(bytes, body)? {
                Some(data) => Ok(Some(Request::OutputsTry(text(data, "outputs body")?))),
                None => Ok(None),
            },
            Header::SettingsValue { check, key, body } => {
                let Some(data) = self.fill(bytes, body)? else { return Ok(None) };
                let value = text(data, "settings value")?;
                if value.is_empty() || value.chars().any(char::is_control) {
                    return Err(IpcError::Malformed("settings value is empty or not one line".into()));
                }
                let (key, value) = (key.to_string(), value);
                Ok(Some(Request::Settings(if check { SettingsVerb::Check { key, value } } else { SettingsVerb::Set { key, value } })))
            }
            bare => {
                if !bytes.is_empty() {
                    return Err(IpcError::Malformed("bytes after the request".into()));
                }
                self.done = true;
                Ok(bare_request(bare))
            }
        }
    }

    /// Reads the header line from `bytes`: the header and what follows it, or None while the line
    /// is not complete. The buffer is sized for the body the header announces.
    fn take_header<'a>(&mut self, bytes: &'a [u8]) -> Result<Option<(Header, &'a [u8])>, IpcError> {
        // Never buffer more than one header line, '\n' included.
        let room = (MAX_HEADER + 1).saturating_sub(self.buf.len());
        let window = &bytes[..bytes.len().min(room)];
        let Some(end) = window.iter().position(|&b| b == b'\n') else {
            self.buf.extend_from_slice(window);
            return if self.buf.len() > MAX_HEADER { Err(IpcError::TooLarge("header")) } else { Ok(None) };
        };
        self.buf.extend_from_slice(&window[..end]);
        let h = parse_header(&self.buf)?;
        self.buf = Vec::new();
        if let Header::Dmenu { prompt, body, .. } = h {
            // Bounded by the header check; the pages are only touched as the body arrives.
            self.buf.reserve_exact(prompt.unwrap_or(0) + body);
        }
        if let Header::OutputsTry { body } | Header::SettingsValue { body, .. } = h {
            self.buf.reserve_exact(body);
        }
        self.header = Some(h.clone());
        Ok(Some((h, &bytes[end + 1..])))
    }

    /// The dmenu body: the prompt (when announced) then the lines, as `bytes` come.
    fn dmenu(&mut self, bytes: &[u8], prompt: Option<usize>, body: usize, flags: DmenuFlags) -> Result<Option<Request>, IpcError> {
        let prompt_len = prompt.unwrap_or(0);
        let total = prompt_len + body;
        if self.buf.len() + bytes.len() > total {
            return Err(IpcError::Malformed("bytes after the request".into()));
        }
        let start = self.buf.len();
        self.newlines += bytes.iter().enumerate().filter(|&(i, &b)| b == b'\n' && start + i >= prompt_len).count();
        if self.newlines >= MAX_LINES {
            return Err(IpcError::TooLarge("lines"));
        }
        self.buf.extend_from_slice(bytes);
        if self.buf.len() < total {
            return Ok(None);
        }
        self.done = true;
        // One buffer of exactly `total` bytes: the prompt is copied out (≤ MAX_PROMPT),
        // the body becomes the String in place (no second 4 MiB copy).
        let mut data = std::mem::take(&mut self.buf);
        let prompt = match prompt {
            Some(n) => Some(text(data[..n].to_vec(), "prompt")?),
            None => None,
        };
        data.drain(..prompt_len);
        let body = text(data, "dmenu input")?;
        // The dmenu rule: a blank line carries nothing, so it is dropped
        // rather than turned into an empty entry (matches fuzzel/wofi).
        let lines = body.split('\n').filter(|l| !l.is_empty()).map(str::to_string).collect();
        Ok(Some(Request::Dmenu { prompt, lines, flags }))
    }

    /// Adds `bytes` to a body of `want` bytes: None while it is short, the whole body (and the
    /// decoder done) once it is complete; more than `want` bytes is malformed.
    fn fill(&mut self, bytes: &[u8], want: usize) -> Result<Option<Vec<u8>>, IpcError> {
        if self.buf.len() + bytes.len() > want {
            return Err(IpcError::Malformed("bytes after the request".into()));
        }
        self.buf.extend_from_slice(bytes);
        if self.buf.len() < want {
            return Ok(None);
        }
        self.done = true;
        Ok(Some(std::mem::take(&mut self.buf)))
    }

    /// Bytes buffered so far: test-only (the memory-guard tests below),
    /// never read by the daemon itself.
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }
}

pub fn decode_reply(bytes: &[u8]) -> Result<Reply, IpcError> {
    let Some(end) = bytes.iter().position(|&b| b == b'\n') else {
        return Err(IpcError::Truncated);
    };
    let line = std::str::from_utf8(&bytes[..end]).map_err(|_| IpcError::Malformed("reply is not UTF-8".into()))?;
    let rest = &bytes[end + 1..];
    let alone = |r: Reply| if rest.is_empty() { Ok(r) } else { Err(IpcError::Malformed("bytes after the reply".into())) };
    match line.split_once(' ') {
        None => match line {
            "done" => alone(Reply::Done),
            "cancelled" => alone(Reply::Cancelled),
            "busy" => alone(Reply::Busy),
            other => Err(IpcError::Malformed(format!("unknown reply {:?}", cut(other)))),
        },
        Some(("error", t)) => {
            if t.len() > MAX_ERROR {
                return Err(IpcError::TooLarge("error text"));
            }
            alone(Reply::Error(t.to_string()))
        }
        Some(("index", "-")) => alone(Reply::Index(None)),
        Some(("index", n)) => {
            let n = number(n, "index")?;
            if n >= MAX_LINES {
                return Err(IpcError::TooLarge("index"));
            }
            alone(Reply::Index(Some(n)))
        }
        Some(("outputs", len)) => Ok(Reply::Outputs(sized_body(rest, len, "outputs", "outputs body", MAX_OUTPUTS_BODY)?)),
        Some(("shield", len)) => Ok(Reply::Shield(sized_body(rest, len, "shield", "shield body", MAX_SHIELD_BODY)?)),
        Some(("chosen", len)) => Ok(Reply::Chosen(sized_body(rest, len, "chosen", "chosen line", MAX_DMENU_BYTES)?)),
        Some(("settings", len)) => Ok(Reply::Settings(sized_body(rest, len, "settings", "settings body", MAX_SETTINGS_BODY)?)),
        Some(("restart", t)) => {
            if t.len() > MAX_ERROR {
                return Err(IpcError::TooLarge("restart reason"));
            }
            alone(Reply::Restart(t.to_string()))
        }
        Some((kind @ ("battery" | "night-light" | "shield-devices"), len)) => {
            let body = sized_body(rest, len, kind, "feature body", MAX_FEATURE_BODY)?;
            Ok(match kind {
                "battery" => Reply::Battery(body),
                "night-light" => Reply::NightLight(body),
                _ => Reply::ShieldDevices(body),
            })
        }
        Some((verb, _)) => Err(IpcError::Malformed(format!("unknown reply {:?}", cut(verb)))),
    }
}
