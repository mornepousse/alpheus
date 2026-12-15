use super::*;
use std::os::unix::fs::DirBuilderExt;

#[test]
fn remove_stale_removes_only_voice_files() {
    let dir = std::env::temp_dir().join(format!("alpheus-voice-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let gone = ["voice-3.wav", "dictation.wav", "dictation.txt", ".dictation.txt.123", ".voice-12.wav.9"];
    let kept = ["capture.png", "voice.txt", "notes.txt", "voice-x.wav", "voice-.wav", ".dictation.txt.x", "dictation.txt.bak"];
    for n in gone.iter().chain(&kept) {
        std::fs::write(dir.join(n), b"x").unwrap();
    }
    remove_stale(&dir);
    for n in gone {
        assert!(!dir.join(n).exists(), "{n} stays");
    }
    for n in kept {
        assert!(dir.join(n).exists(), "{n} goes");
    }
    assert_eq!(voice_wav(4), "voice-4.wav");
    let _ = std::fs::remove_dir_all(&dir);
}
