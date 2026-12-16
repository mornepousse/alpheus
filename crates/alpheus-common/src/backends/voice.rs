//! The voice settings, asked of the alpheus daemon: what the Voice tab shows (names only, never
//! the engine's values), what it changes, and the sample. Never a TTS engine.
//!
//! Never: log a voice name or the sentence read.
//! See: docs/features/control-center.md (Voice), docs/features/voice.md.

use super::daemon::{self, UNEXPECTED};
use crate::launcher_ipc::{ReadVerb, Reply, Request, VoiceSet};
use crate::wire::voice::{VoiceBody, decode};
use std::path::PathBuf;

pub trait VoiceControl: Send + Sync {
    fn read(&self) -> Result<VoiceBody, String>;
    /// Saves a speed or a voice, or forgets what the page saved.
    fn set(&self, to: &VoiceSet) -> Result<(), String>;
    /// Reads the configured sample with the chosen settings.
    fn sample(&self) -> Result<(), String>;
}

/// The client of the daemon's `voice` verbs.
pub struct DaemonVoice {
    socket: PathBuf,
}

impl DaemonVoice {
    pub fn new(socket: PathBuf) -> Self {
        DaemonVoice { socket }
    }
}

impl VoiceControl for DaemonVoice {
    fn read(&self) -> Result<VoiceBody, String> {
        match daemon::ask(&self.socket, &Request::VoiceSettings)? {
            Reply::Voice(body) => decode(&body).map_err(|e| format!("unreadable voice state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn set(&self, to: &VoiceSet) -> Result<(), String> {
        daemon::done(&self.socket, &Request::VoiceSet(to.clone()))
    }

    fn sample(&self) -> Result<(), String> {
        daemon::done(&self.socket, &Request::Read(ReadVerb::Sample))
    }
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A voice that answers `body` and notes what it was asked.
    pub struct FakeVoice {
        pub body: Mutex<Result<VoiceBody, String>>,
        pub set_to: Mutex<Vec<VoiceSet>>,
        pub samples: Mutex<u32>,
    }

    impl FakeVoice {
        pub fn new(body: Result<VoiceBody, String>) -> Self {
            FakeVoice { body: Mutex::new(body), set_to: Mutex::new(Vec::new()), samples: Mutex::new(0) }
        }
    }

    impl VoiceControl for FakeVoice {
        fn read(&self) -> Result<VoiceBody, String> {
            self.body.lock().unwrap().clone()
        }

        fn set(&self, to: &VoiceSet) -> Result<(), String> {
            self.set_to.lock().unwrap().push(to.clone());
            Ok(())
        }

        fn sample(&self) -> Result<(), String> {
            *self.samples.lock().unwrap() += 1;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::daemon::{NOT_RUNNING, OLDER, serve};
    use crate::temp_path::TempPath;
    use crate::wire::voice::{FeedKind, SpeedPlace, VoiceFrom, VoicePick, VoiceSettings, encode};

    fn on() -> VoiceBody {
        VoiceBody::On(VoiceSettings {
            feed: FeedKind::Lines,
            speed: 150,
            speed_saved: false,
            speed_at: SpeedPlace::Engine,
            voice: Some(VoicePick { index: 0, from: VoiceFrom::Config }),
            lexicon: None,
            voices: vec!["Alpha".into(), "Beta".into()],
        })
    }

    #[test]
    fn voice_decodes_the_daemon_body() {
        let dir = TempPath::dir("voice-read");
        let (socket, h) = serve(&dir, Reply::Voice(encode(&on()).unwrap()));
        assert_eq!(DaemonVoice::new(socket).read(), Ok(on()));
        assert_eq!(h.join().unwrap(), Request::VoiceSettings);
    }

    #[test]
    fn voice_sends_the_exact_request() {
        let dir = TempPath::dir("voice-set");
        for to in [VoiceSet::Speed(150), VoiceSet::Voice("Alpha".into()), VoiceSet::Reset] {
            let (socket, h) = serve(&dir, Reply::Done);
            assert_eq!(DaemonVoice::new(socket).set(&to), Ok(()));
            assert_eq!(h.join().unwrap(), Request::VoiceSet(to));
        }
        let (socket, h) = serve(&dir, Reply::Done);
        assert_eq!(DaemonVoice::new(socket).sample(), Ok(()));
        assert_eq!(h.join().unwrap(), Request::Read(ReadVerb::Sample));
    }

    #[test]
    fn an_older_daemon_reads_as_older() {
        let dir = TempPath::dir("voice-older");
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"voice-settings\"".into()));
        assert_eq!(DaemonVoice::new(socket).read(), Err(OLDER.to_string()));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown read word \"sample\"".into()));
        assert_eq!(DaemonVoice::new(socket).sample(), Err(OLDER.to_string()));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
        assert_eq!(DaemonVoice::new(socket).read(), Err("not yet".to_string()));
        h.join().unwrap();
    }

    #[test]
    fn no_daemon_reads_as_not_running() {
        let dir = TempPath::dir("voice-absent");
        let v = DaemonVoice::new(dir.join("alpheus-launcher.sock"));
        assert_eq!(v.read(), Err(NOT_RUNNING.to_string()));
        assert_eq!(v.sample(), Err(NOT_RUNNING.to_string()));
    }

    #[test]
    fn an_unreadable_body_is_unexpected() {
        let dir = TempPath::dir("voice-bad");
        let (socket, h) = serve(&dir, Reply::Voice("reads maybe\n".into()));
        let e = DaemonVoice::new(socket).read().unwrap_err();
        assert!(e.starts_with("unreadable voice state from the daemon"), "{e}");
        assert!(!e.contains("Alpha"));
        h.join().unwrap();
    }
}
