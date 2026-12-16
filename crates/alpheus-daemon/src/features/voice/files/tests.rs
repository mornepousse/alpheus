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

fn private(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("alpheus-voice-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    dir
}

#[test]
fn answer_path_accepts_only_a_file_of_the_folder() {
    use std::os::unix::fs::symlink;
    let dir = private("answers");
    let folder = make_reading_dir(&dir).unwrap();
    std::fs::write(folder.join("0.wav"), b"RIFF").unwrap();
    std::fs::write(folder.join(".0.wav.part"), b"RIFF").unwrap();
    std::fs::write(folder.join("empty.wav"), b"").unwrap();
    std::fs::create_dir(folder.join("sub")).unwrap();
    std::fs::write(folder.join("sub/0.wav"), b"RIFF").unwrap();
    std::fs::write(dir.join("0.wav"), b"RIFF").unwrap();
    symlink(folder.join("0.wav"), folder.join("link.wav")).unwrap();
    let good = Some(folder.join("0.wav"));
    assert_eq!(answer_path(&folder, "0.wav"), good);
    assert_eq!(answer_path(&folder, "0.wav\r"), good, "a trailing carriage return is dropped");
    assert_eq!(answer_path(&folder, &folder.join("0.wav").to_string_lossy()), good);
    for bad in [
        "../0.wav",
        "sub/0.wav",
        ".0.wav.part",
        "empty.wav",
        "absent.wav",
        "link.wav",
        "",
        "/elsewhere/0.wav",
        "0\0.wav",
        "./0.wav",
        "0.wav/",
        "0.wav/.",
        "//0.wav",
    ] {
        assert_eq!(answer_path(&folder, bad), None, "{bad:?}");
    }
    assert_eq!(answer_path(&folder, &dir.join("0.wav").to_string_lossy()), None, "the folder above");
    let whole = folder.to_string_lossy().into_owned();
    for bad in [format!("{whole}/./0.wav"), format!("{whole}//0.wav"), format!("{whole}/0.wav/")] {
        assert_eq!(answer_path(&folder, &bad), None, "{bad:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_reading_folder_is_private_and_goes_whole() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = private("reading");
    let outside = dir.join("outside.txt");
    std::fs::write(&outside, b"keep").unwrap();
    let folder = make_reading_dir(&dir).unwrap();
    assert_eq!(folder, dir.join(READING_DIR));
    assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
    std::fs::write(folder.join("0.wav"), b"RIFF").unwrap();
    std::fs::write(folder.join("1.wav"), b"RIFF").unwrap();
    symlink(&outside, folder.join("link.wav")).unwrap();
    // A leftover folder is emptied by the next make.
    let again = make_reading_dir(&dir).unwrap();
    assert_eq!(std::fs::read_dir(&again).unwrap().count(), 0, "a leftover is removed first");
    std::fs::write(again.join("0.wav"), b"RIFF").unwrap();
    symlink(&outside, again.join("link.wav")).unwrap();
    remove_reading_dir(&dir);
    assert!(!folder.exists(), "the folder goes with what it held");
    assert_eq!(std::fs::read(&outside).unwrap(), b"keep", "a link is removed, never followed");
    // A link at the name is refused, and left alone.
    symlink(&dir, dir.join(READING_DIR)).unwrap();
    assert!(make_reading_dir(&dir).is_err());
    remove_reading_dir(&dir);
    assert!(std::fs::symlink_metadata(dir.join(READING_DIR)).is_err(), "a stale link is unlinked");
    assert!(dir.join("outside.txt").exists(), "the link's target is untouched");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn remove_stale_removes_the_reading_folder() {
    let dir = private("stale");
    let folder = make_reading_dir(&dir).unwrap();
    std::fs::write(folder.join("0.wav"), b"RIFF").unwrap();
    std::fs::write(dir.join("capture.png"), b"x").unwrap();
    remove_stale(&dir);
    assert!(!folder.exists());
    assert!(dir.join("capture.png").exists(), "only ours");
    let _ = std::fs::remove_dir_all(&dir);
}
