use super::job::Job;
use super::loaded::Loaded;
use super::loader::{adopt, spawn_with, sync};
use super::preview_content::TEXT_HEAD;
use super::preview_content::{PreviewContent, load};
use super::preview_env::PreviewEnv;
use super::started::Started;
use super::thumb::{MAX_THUMB_FILE, Thumb, candidates, decode_thumb};
use crate::matching::mode::Mode;
use crate::matching::source::Source;
use crate::state::launcher::Launcher;
use crate::state::outcome::Outcome;
use crate::testing::file;
use alpheus_launcher_kit::files::file_facts::FileFacts;
use alpheus_launcher_kit::files::file_kind::FileKind;
use alpheus_launcher_kit::files::md5;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use alpheus_surface::keys::key::Key;
use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const HREF: &str = "file:///home/user/a%20b.png";
const MOUNTS_LOCAL: &str = "1 1 0:1 / / rw - ext4 /dev/root rw\n";

/// A scratch directory of the test's own, with a cache home and a mount table in it.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(mounts: &str) -> Scratch {
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("alpheus-preview-{}-{n}", std::process::id()));
        std::fs::create_dir_all(root.join("cache/thumbnails/large")).unwrap();
        std::fs::create_dir_all(root.join("cache/thumbnails/normal")).unwrap();
        std::fs::write(root.join("mountinfo"), mounts).unwrap();
        Scratch { root }
    }

    fn env(&self) -> PreviewEnv {
        PreviewEnv { cache_home: self.root.join("cache"), mountinfo: self.root.join("mountinfo") }
    }

    fn thumb_path(&self, size: &str, href: &str) -> PathBuf {
        self.root.join("cache/thumbnails").join(size).join(format!("{}.png", md5::hex(&md5::md5(href.as_bytes()))))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A `side`-pixel square RGBA thumbnail of one colour, with the given `Thumb::MTime`.
fn png_bytes(side: u32, rgba: [u8; 4], mtime: Option<&str>, with_pixels: bool) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, side, side);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Some(m) = mtime {
            enc.add_text_chunk("Thumb::MTime".into(), m.into()).unwrap();
        }
        let mut w = enc.write_header().unwrap();
        if with_pixels {
            let data: Vec<u8> = rgba.iter().copied().cycle().take(side as usize * side as usize * 4).collect();
            w.write_image_data(&data).unwrap();
            w.finish().unwrap();
        }
    }
    out
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
}

fn image(href: &str, mtime: Option<i64>) -> RecentFile {
    let mut f = file("/home/user/a b.png", false);
    f.href = href.into();
    f.mime = Some("image/png".into());
    f.facts = mtime.map(|mtime| FileFacts { size: 10, mtime });
    f
}

#[test]
fn large_before_normal() {
    let s = Scratch::new(MOUNTS_LOCAL);
    write(&s.thumb_path("normal", HREF), &png_bytes(128, [0, 255, 0, 255], Some("100"), true));
    write(&s.thumb_path("large", HREF), &png_bytes(256, [255, 0, 0, 255], Some("100"), true));
    let PreviewContent::Thumb(t) = load(&image(HREF, Some(100)), &s.env()) else { panic!("no thumbnail") };
    assert_eq!((t.width, t.height), (256, 256));
    assert_eq!(t.rgba.get(..4), Some(&[255, 0, 0, 255][..]));
    assert_eq!(t.rgba.len(), 256 * 256 * 4);
}

#[test]
fn x_large_before_large_before_normal() {
    let s = Scratch::new(MOUNTS_LOCAL);
    std::fs::create_dir_all(s.root.join("cache/thumbnails/x-large")).unwrap();
    write(&s.thumb_path("normal", HREF), &png_bytes(128, [0, 255, 0, 255], Some("100"), true));
    write(&s.thumb_path("large", HREF), &png_bytes(256, [255, 0, 0, 255], Some("100"), true));
    write(&s.thumb_path("x-large", HREF), &png_bytes(400, [0, 0, 255, 255], Some("100"), true));
    let PreviewContent::Thumb(t) = load(&image(HREF, Some(100)), &s.env()) else { panic!("no thumbnail") };
    assert_eq!(t.width, 400);
    // A refused x-large falls through to the next size.
    write(&s.thumb_path("x-large", HREF), &png_bytes(400, [0, 0, 255, 255], Some("1"), true));
    let PreviewContent::Thumb(t) = load(&image(HREF, Some(100)), &s.env()) else { panic!("no thumbnail") };
    assert_eq!(t.width, 256);
}

#[test]
fn only_the_thumbnails_that_exist_are_candidates() {
    let s = Scratch::new(MOUNTS_LOCAL);
    assert!(candidates(HREF, &s.env()).is_empty(), "no thumbnail, no mount table to read");
    write(&s.thumb_path("normal", HREF), &png_bytes(8, [0; 4], Some("1"), true));
    assert_eq!(candidates(HREF, &s.env()), vec![s.thumb_path("normal", HREF)]);
    std::fs::create_dir_all(s.root.join("cache/thumbnails/x-large")).unwrap();
    write(&s.thumb_path("x-large", HREF), &png_bytes(8, [0; 4], Some("1"), true));
    assert_eq!(candidates(HREF, &s.env()), vec![s.thumb_path("x-large", HREF), s.thumb_path("normal", HREF)]);
}

#[test]
fn normal_when_large_is_refused() {
    let s = Scratch::new(MOUNTS_LOCAL);
    write(&s.thumb_path("large", HREF), &png_bytes(256, [255, 0, 0, 255], Some("1"), true));
    write(&s.thumb_path("normal", HREF), &png_bytes(128, [0, 255, 0, 255], Some("100"), true));
    let PreviewContent::Thumb(t) = load(&image(HREF, Some(100)), &s.env()) else { panic!("no thumbnail") };
    assert_eq!(t.width, 128);
}

#[test]
fn the_hash_of_the_href_as_written() {
    let s = Scratch::new(MOUNTS_LOCAL);
    assert_eq!(s.thumb_path("large", HREF).file_name().and_then(|n| n.to_str()), Some("8636bc335304df3227efbc80fd88d481.png"));
    write(&s.thumb_path("large", HREF), &png_bytes(64, [1, 2, 3, 255], Some("5"), true));
    assert!(matches!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Thumb(_)));
    // The decoded form of the same name hashes elsewhere: nothing.
    let mut other = image(HREF, Some(5));
    other.href = "file:///home/user/a b.png".into();
    assert_eq!(load(&other, &s.env()), PreviewContent::Nothing);
}

#[test]
fn stale_and_unmarked_are_refused() {
    let s = Scratch::new(MOUNTS_LOCAL);
    write(&s.thumb_path("large", HREF), &png_bytes(64, [1, 2, 3, 255], Some("5"), true));
    assert_eq!(load(&image(HREF, Some(6)), &s.env()), PreviewContent::Nothing, "stale");
    assert_eq!(load(&image(HREF, None), &s.env()), PreviewContent::Nothing, "nothing to compare with");
    write(&s.thumb_path("large", HREF), &png_bytes(64, [1, 2, 3, 255], None, true));
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing, "unmarked");
    write(&s.thumb_path("large", HREF), &png_bytes(64, [1, 2, 3, 255], Some("five"), true));
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing, "not a number");
}

#[test]
fn a_remote_file_skips_the_comparison() {
    let s = Scratch::new(MOUNTS_LOCAL);
    write(&s.thumb_path("large", HREF), &png_bytes(64, [1, 2, 3, 255], Some("5"), true));
    let mut f = image(HREF, None);
    f.remote = true;
    assert!(matches!(load(&f, &s.env()), PreviewContent::Thumb(_)));
}

/// Not the side cap's test (`a_wide_thumbnail_within_the_byte_limit_is_refused_by_its_side` is): at
/// 1024 px the decoded size is over `MAX_DECODED` too, so either limit refuses it.
#[test]
fn a_1024_px_thumbnail_with_no_pixels_is_refused() {
    let s = Scratch::new(MOUNTS_LOCAL);
    // Header only: no IDAT, so the refusal can only come from the header.
    write(&s.thumb_path("large", HREF), &png_bytes(1024, [0; 4], Some("5"), false));
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
    assert!(decode_thumb(&s.thumb_path("large", HREF), Some(5)).is_none());
}

#[test]
fn a_512_px_thumbnail_is_accepted() {
    let s = Scratch::new(MOUNTS_LOCAL);
    write(&s.thumb_path("large", HREF), &png_bytes(512, [9, 9, 9, 255], Some("5"), true));
    assert!(matches!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Thumb(t) if t.width == 512));
}

#[test]
fn a_thumbnail_file_over_the_cap_is_refused() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let mut bytes = png_bytes(64, [1, 2, 3, 255], Some("5"), true);
    bytes.resize(MAX_THUMB_FILE as usize + 1, 0);
    write(&s.thumb_path("large", HREF), &bytes);
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
}

#[test]
fn hostile_thumbnails_show_nothing() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let p = s.thumb_path("large", HREF);
    for bytes in [&b""[..], b"not a png", b"\x89PNG\r\n\x1a\n\0\0\0\0IEND"] {
        write(&p, bytes);
        assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
    }
    // A folder where the file should be, a link to a file elsewhere.
    std::fs::remove_file(&p).unwrap();
    std::fs::create_dir(&p).unwrap();
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
}

#[test]
fn a_cache_on_a_remote_mount_shows_nothing() {
    let s = Scratch::new(MOUNTS_LOCAL);
    write(&s.thumb_path("large", HREF), &png_bytes(64, [1, 2, 3, 255], Some("5"), true));
    let remote = format!("{MOUNTS_LOCAL}2 1 0:2 / {} rw - nfs4 server:/x rw\n", s.root.join("cache").display());
    std::fs::write(s.root.join("mountinfo"), remote).unwrap();
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
    std::fs::write(s.root.join("mountinfo"), "garbage").unwrap();
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing, "an unreadable table is not trusted");
    std::fs::remove_file(s.root.join("mountinfo")).unwrap();
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
}

#[test]
fn gray_and_palette_expand_to_rgba() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 2, 1);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk("Thumb::MTime".into(), "5".into()).unwrap();
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[10, 200]).unwrap();
        w.finish().unwrap();
    }
    write(&s.thumb_path("large", HREF), &out);
    let PreviewContent::Thumb(t) = load(&image(HREF, Some(5)), &s.env()) else { panic!("no thumbnail") };
    assert_eq!(t.rgba, [10, 10, 10, 255, 200, 200, 200, 255]);
}

fn text_file(s: &Scratch, name: &str, bytes: &[u8], mime: &str) -> RecentFile {
    let path = s.root.join(name);
    std::fs::write(&path, bytes).unwrap();
    let mut f = file(path.to_str().unwrap(), false);
    f.mime = Some(mime.into());
    f.facts = Some(FileFacts { size: bytes.len() as u64, mtime: 0 });
    f
}

#[test]
fn text_head_table() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let env = s.env();
    let text = |bytes: &[u8], mime: &str| load(&text_file(&s, "t.txt", bytes, mime), &env);
    assert_eq!(text(b"hello\n\tworld", "text/plain"), PreviewContent::Text("hello\n    world".into()));
    for mime in
        ["application/json", "application/xml", "application/x-shellscript", "application/toml", "application/x-toml", "text/x-rust"]
    {
        assert!(matches!(text(b"x", mime), PreviewContent::Text(_)), "{mime}");
    }
    assert_eq!(text(b"x", "application/pdf"), PreviewContent::Nothing);
    assert_eq!(text(b"x", "application/octet-stream"), PreviewContent::Nothing);
    assert_eq!(text(b"ab\0cd", "text/plain"), PreviewContent::Nothing, "a NUL");
    assert_eq!(text(b"ab\xffcd", "text/plain"), PreviewContent::Nothing, "invalid UTF-8 in the middle");
    // The head is cut inside a two-byte character: the character is dropped, the rest kept.
    let mut cut = vec![b'a'; TEXT_HEAD - 1];
    cut.extend("é and more".as_bytes());
    let PreviewContent::Text(t) = text(&cut, "text/plain") else { panic!("no text") };
    assert_eq!(t.len(), TEXT_HEAD - 1);
    assert!(t.bytes().all(|b| b == b'a'));
    // A long file is read only up to the head.
    let long = vec![b'z'; TEXT_HEAD * 4];
    assert_eq!(text(&long, "text/plain"), PreviewContent::Text("z".repeat(TEXT_HEAD)));
}

#[test]
fn text_refused_for_remote_missing_folders_and_non_files() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let env = s.env();
    let mut f = text_file(&s, "t.txt", b"hello", "text/plain");
    assert!(matches!(load(&f, &env), PreviewContent::Text(_)));
    f.remote = true;
    assert_eq!(load(&f, &env), PreviewContent::Nothing, "remote");
    f.remote = false;
    f.missing = true;
    assert_eq!(load(&f, &env), PreviewContent::Nothing, "missing");
    f.missing = false;
    f.kind = FileKind::Folder;
    assert_eq!(load(&f, &env), PreviewContent::Nothing, "folder");
    // A directory named like a text file.
    let dir = s.root.join("d.txt");
    std::fs::create_dir(&dir).unwrap();
    let mut d = file(dir.to_str().unwrap(), false);
    d.mime = Some("text/plain".into());
    assert_eq!(load(&d, &env), PreviewContent::Nothing, "a directory");
    // A FIFO is never opened for reading (this would block).
    let fifo = s.root.join("p.txt");
    let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    // SAFETY: `c` is a NUL-terminated path that lives through the call.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let mut p = file(fifo.to_str().unwrap(), false);
    p.mime = Some("text/plain".into());
    assert_eq!(load(&p, &env), PreviewContent::Nothing, "a FIFO");
}

#[test]
fn env_from_the_cache_variable_or_home() {
    let var =
        |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v));
    assert_eq!(PreviewEnv::from_env(var(&[("XDG_CACHE_HOME", "/c"), ("HOME", "/h")])).map(|e| e.cache_home), Some(PathBuf::from("/c")));
    assert_eq!(PreviewEnv::from_env(var(&[("HOME", "/h")])).map(|e| e.cache_home), Some(PathBuf::from("/h/.cache")));
    assert_eq!(
        PreviewEnv::from_env(var(&[("XDG_CACHE_HOME", "rel"), ("HOME", "/h")])).map(|e| e.cache_home),
        Some(PathBuf::from("/h/.cache"))
    );
    assert!(PreviewEnv::from_env(var(&[])).is_none());
}

fn on_files() -> Launcher {
    let mut l = crate::files::tests::action_row::launcher("");
    l.set_recent(vec![file("/home/user/a.txt", false), file("/home/user/b.txt", false)]);
    l.key(Key::Char('~'));
    assert_eq!(l.mode, Mode::Files);
    l
}

#[test]
fn ctrl_space_toggles_and_follows() {
    let mut l = on_files();
    assert!(l.preview_wants().is_none(), "off: nothing is wanted");
    assert_eq!(l.key(Key::CtrlSpace), Outcome::Redraw);
    let first = l.preview_wants().expect("the selected file");
    let name = |l: &Launcher, i: usize| l.recent.as_ref().and_then(|r| r.get(i)).map(|f| f.path.clone()).unwrap();
    l.set_preview(name(&l, first), PreviewContent::Text("one".into()));
    assert_eq!(l.preview_wants(), None, "loaded");
    assert_eq!(l.preview(), Some(&PreviewContent::Text("one".into())));
    l.key(Key::Down);
    let second = l.preview_wants().expect("it follows the selection");
    assert_ne!(first, second);
    assert_eq!(l.preview(), None, "the old content is not shown for the new row");
    // Esc: off, the box stays open.
    assert_eq!(l.key(Key::Escape), Outcome::Redraw);
    assert!(l.preview_wants().is_none());
    assert_eq!(l.key(Key::Escape), Outcome::Close, "a second Esc closes the box");
}

/// The identity the draw compares to skip an unchanged frame: the shown thumbnail's file and request.
#[test]
fn a_shown_thumbnail_has_an_identity_that_follows_its_file_and_request() {
    let thumb = || PreviewContent::Thumb(Thumb { width: 1, height: 1, rgba: vec![0; 4] });
    let mut l = on_files();
    assert_eq!(l.thumbnail_id(), None, "off: no thumbnail");
    l.key(Key::CtrlSpace);
    let first = l.preview_wants().expect("the selected file");
    let path = l.recent.as_ref().and_then(|r| r.get(first)).map(|f| f.path.clone()).unwrap();
    l.set_preview(path.clone(), PreviewContent::Text("x".into()));
    assert_eq!(l.thumbnail_id(), None, "a text head is not a thumbnail");
    l.set_preview(path.clone(), thumb());
    assert_eq!(l.thumbnail_id(), Some((path.as_str(), 0)));
    l.preview.as_mut().unwrap().generation += 1;
    assert_eq!(l.thumbnail_id(), Some((path.as_str(), 1)), "another request is another thumbnail");
    l.key(Key::Down);
    assert_eq!(l.thumbnail_id(), None, "the selection left the loaded file");
}

fn kept(l: &Launcher) -> bool {
    l.preview.as_ref().is_some_and(|p| p.loaded.is_some())
}

#[test]
fn ctrl_space_again_turns_it_off_and_frees_the_content() {
    let mut l = on_files();
    l.key(Key::CtrlSpace);
    l.set_preview("/home/user/a.txt".into(), PreviewContent::Text("x".into()));
    assert!(kept(&l));
    assert_eq!(l.key(Key::CtrlSpace), Outcome::Redraw);
    assert!(l.preview().is_none() && l.preview_wants().is_none());
    assert!(l.preview.is_none(), "nothing is kept once off");
}

#[test]
fn an_app_row_shows_the_card_and_frees_the_content() {
    // Backspace to All, where the first row is an app: no preview, and the sync frees the file's content.
    let mut l = on_files();
    l.key(Key::CtrlSpace);
    l.set_preview("/home/user/a.txt".into(), PreviewContent::Text("x".into()));
    l.key(Key::Backspace);
    assert_eq!(l.mode, Mode::All);
    assert!(l.preview().is_none() && l.preview_wants().is_none(), "an app is not a file");
    sync(&mut l, &PreviewEnv { cache_home: PathBuf::from("/nonexistent"), mountinfo: PathBuf::from("/nonexistent") }, |_| {
        unreachable!("an app row asks nothing")
    });
    assert!(!kept(&l), "the content is freed");
    assert!(l.preview.as_ref().is_some_and(|p| p.on), "still on: it comes back with the next file");
}

#[test]
fn the_preview_is_a_row_action() {
    let l = crate::files::tests::action_row::launcher("");
    let rows = crate::files::action_row::row_actions(&l, Source::File(0));
    let preview = rows.iter().find(|r| r.action == crate::files::row_action::RowAction::Preview).expect("listed");
    assert_eq!((preview.label.as_ref(), preview.keys), ("Preview", &["Ctrl", "Space"][..]));
}

#[test]
fn sync_loads_once_per_file() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let mut l = on_files();
    let path = s.root.join("t.txt");
    std::fs::write(&path, "hello").unwrap();
    l.set_recent(vec![{
        let mut f = file(path.to_str().unwrap(), false);
        f.mime = Some("text/plain".into());
        f.facts = Some(FileFacts { size: 5, mtime: 0 });
        f
    }]);
    l.key(Key::CtrlSpace);
    assert!(l.preview_wants().is_some());
    sync_inline(&mut l, &s.env());
    assert_eq!(l.preview(), Some(&PreviewContent::Text("hello".into())));
    assert!(l.preview_wants().is_none(), "already loaded");
}

#[test]
fn a_folder_has_no_preview_action_or_key() {
    let mut l = on_files();
    l.set_recent(vec![file("/home/user/Projects", true)]);
    assert!(matches!(l.selected_hit().map(|h| h.source), Some(Source::File(0))));
    assert_eq!(l.key(Key::CtrlSpace), Outcome::Nothing);
    assert!(l.preview.is_none());
    let rows = crate::files::action_row::row_actions(&l, Source::File(0));
    assert!(rows.iter().all(|r| r.action != crate::files::row_action::RowAction::Preview));
}

#[test]
fn a_wide_thumbnail_within_the_byte_limit_is_refused_by_its_side() {
    let s = Scratch::new(MOUNTS_LOCAL);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 600, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk("Thumb::MTime".into(), "5".into()).unwrap();
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[7u8; 600 * 4]).unwrap();
        w.finish().unwrap();
    }
    write(&s.thumb_path("large", HREF), &out);
    assert_eq!(load(&image(HREF, Some(5)), &s.env()), PreviewContent::Nothing);
}

/// `sync`, the loader's work done on the spot: the job is run and its result adopted.
fn sync_inline(l: &mut Launcher, env: &PreviewEnv) {
    let mut jobs = Vec::new();
    sync(l, env, |j| {
        jobs.push(j);
        Started::Yes
    });
    for j in jobs {
        let got = Loaded { generation: j.generation, path: j.file.path.clone(), content: load(&j.file, &j.env) };
        assert!(adopt(l, env, got, |_| unreachable!()));
    }
}

/// A launcher on a file with Quick Look on, over `n` recent files.
fn previewing(n: usize) -> Launcher {
    let mut l = on_files();
    l.set_recent((0..n).map(|i| file(&format!("/home/user/f{i}.txt"), false)).collect());
    l.key(Key::CtrlSpace);
    l
}

fn gone() -> PreviewEnv {
    PreviewEnv { cache_home: PathBuf::from("/nonexistent"), mountinfo: PathBuf::from("/nonexistent") }
}

fn loaded(j: &Job, content: PreviewContent) -> Loaded {
    Loaded { generation: j.generation, path: j.file.path.clone(), content }
}

#[test]
fn a_request_shows_an_ellipsis_and_loads_nothing_on_the_loop() {
    let mut l = previewing(2);
    let mut asked = Vec::new();
    sync(&mut l, &gone(), |j| {
        asked.push(j);
        Started::Yes
    });
    assert_eq!(asked.len(), 1);
    assert_eq!(l.preview(), Some(&PreviewContent::Loading));
    assert!(l.preview_wants().is_none(), "asked once, not once per draw");
}

/// Spawns are serialised on the loader flag, as the scan's tests are.
static LOADER_GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
static HOLD: std::sync::Mutex<()> = std::sync::Mutex::new(());
static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn hanging(_: &RecentFile, _: &PreviewEnv) -> PreviewContent {
    RUNS.fetch_add(1, Ordering::SeqCst);
    let _held = HOLD.lock().unwrap_or_else(|e| e.into_inner());
    PreviewContent::Text("late".into())
}

fn job(n: u64) -> Job {
    Job { generation: n, file: file("/home/user/a.txt", false), env: gone() }
}

#[test]
fn a_hanging_load_does_not_block_and_a_second_request_spawns_no_second_loader() {
    let _gate = LOADER_GATE.lock().unwrap_or_else(|e| e.into_inner());
    RUNS.store(0, Ordering::SeqCst);
    let (tx, rx) = std::sync::mpsc::channel();
    let hold = HOLD.lock().unwrap();
    // The caller comes back at once although the load is stuck.
    assert_eq!(spawn_with(job(1), hanging, move |l| drop(tx.send(l))), Started::Yes);
    assert_eq!(spawn_with(job(2), hanging, |_| unreachable!("no second loader")), Started::Busy);
    assert!(rx.try_recv().is_err(), "nothing delivered while the load hangs");
    drop(hold);
    let got = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("the result comes back");
    assert_eq!((got.generation, got.content), (1, PreviewContent::Text("late".into())));
    assert_eq!(RUNS.load(Ordering::SeqCst), 1);
    // The flag is clear before the delivery: the next request starts.
    let (tx, rx) = std::sync::mpsc::channel();
    assert_eq!(spawn_with(job(3), hanging, move |l| drop(tx.send(l))), Started::Yes);
    rx.recv_timeout(std::time::Duration::from_secs(5)).expect("again");
}

#[test]
fn a_stale_result_is_dropped_and_starts_the_waiting_request() {
    let mut l = previewing(3);
    let mut first = None;
    sync(&mut l, &gone(), |j| {
        first = Some(j);
        Started::Yes
    });
    let first = first.expect("asked");
    l.key(Key::Down);
    let mut second = None;
    sync(&mut l, &gone(), |j| {
        second = Some(j);
        Started::Busy
    });
    let second = second.expect("asked");
    assert!(second.generation > first.generation);
    // The first loader finishes: its result is not shown, and the second request starts.
    let mut next = None;
    assert!(!adopt(&mut l, &gone(), loaded(&first, PreviewContent::Text("old".into())), |j| {
        next = Some(j);
        Started::Yes
    }));
    assert_eq!(l.preview(), Some(&PreviewContent::Loading));
    let next = next.expect("the waiting request starts");
    assert_eq!((next.generation, next.file.path.as_str()), (second.generation, second.file.path.as_str()));
    assert!(adopt(&mut l, &gone(), loaded(&next, PreviewContent::Text("new".into())), |_| unreachable!()));
    assert_eq!(l.preview(), Some(&PreviewContent::Text("new".into())));
}

#[test]
fn nothing_starts_with_the_preview_off_or_off_a_file() {
    let mut off = on_files();
    sync(&mut off, &gone(), |_| unreachable!("Quick Look is off"));
    let mut l = previewing(2);
    let mut first = None;
    sync(&mut l, &gone(), |j| {
        first = Some(j);
        Started::Yes
    });
    let first = first.expect("asked");
    // Off, or an app row, or no box: the late result starts and shows nothing.
    l.key(Key::CtrlSpace);
    assert!(!adopt(&mut l, &gone(), loaded(&first, PreviewContent::Nothing), |_| unreachable!("off")));
    let mut closed = on_files();
    assert!(!adopt(&mut closed, &gone(), loaded(&first, PreviewContent::Nothing), |_| unreachable!("no preview")));
}

#[test]
fn a_file_behind_a_mount_since_the_scan_gets_no_text_head() {
    let s = Scratch::new("1 1 0:1 / / rw - ext4 /dev/root rw\n2 1 0:2 / /srv rw - nfs4 server:/x rw\n");
    let mut f = text_file(&s, "t.txt", b"hello", "text/plain");
    assert_eq!(load(&f, &s.env()), PreviewContent::Text("hello".into()));
    f.path = "/srv/t.txt".into();
    assert_eq!(load(&f, &s.env()), PreviewContent::Nothing, "remote now, whatever the scan said");
    let unreadable = PreviewEnv { mountinfo: s.root.join("none"), ..s.env() };
    f.path = s.root.join("t.txt").to_string_lossy().into_owned();
    assert_eq!(load(&f, &unreadable), PreviewContent::Nothing, "an unreadable table counts as remote");
}

#[test]
fn a_result_for_the_same_file_of_an_older_request_is_stale_too() {
    let mut l = previewing(3);
    let ask = |l: &mut Launcher, answer: Started| {
        let mut asked = None;
        sync(l, &gone(), |j| {
            asked = Some(j);
            answer
        });
        asked.expect("asked")
    };
    let old = ask(&mut l, Started::Yes);
    l.key(Key::Down);
    ask(&mut l, Started::Busy);
    l.key(Key::Up);
    let current = ask(&mut l, Started::Busy);
    assert_eq!(old.file.path, current.file.path);
    let mut restarted = None;
    let got = loaded(&old, PreviewContent::Text("old".into()));
    assert!(!adopt(&mut l, &gone(), got, |j| {
        restarted = Some(j);
        Started::Yes
    }));
    assert_eq!(restarted.map(|j| j.generation), Some(current.generation));
    assert_eq!(l.preview(), Some(&PreviewContent::Loading));
}

/// The preview on, its first request out: the pane shows the ellipsis.
fn waiting() -> (Launcher, PreviewEnv) {
    let mut l = crate::files::tests::action_row::launcher("");
    l.set_recent(vec![file("/home/user/a.txt", false), file("/home/user/b.txt", false)]);
    l.key(Key::Char('~'));
    l.key(Key::CtrlSpace);
    let env = PreviewEnv { cache_home: PathBuf::from("/nowhere"), mountinfo: PathBuf::from("/nowhere") };
    sync(&mut l, &env, |_| Started::Yes);
    assert_eq!(l.preview(), Some(&PreviewContent::Loading));
    (l, env)
}

/// An answer of an earlier request: the loader is asked again for the one waited for.
fn stale() -> Loaded {
    Loaded { generation: 0, path: String::new(), content: PreviewContent::Nothing }
}

#[test]
fn a_waiting_request_whose_loader_cannot_start_shows_nothing() {
    let (mut l, env) = waiting();
    assert!(adopt(&mut l, &env, stale(), |_| Started::Failed), "the pane is drawn again");
    assert_eq!(l.preview(), Some(&PreviewContent::Nothing));
}

#[test]
fn a_waiting_file_that_left_the_list_shows_nothing() {
    let (mut l, env) = waiting();
    l.recent = Some(Vec::new());
    assert!(adopt(&mut l, &env, stale(), |_| panic!("no file to ask for")));
    assert_eq!(l.preview.as_ref().and_then(|p| p.loaded.as_ref()).map(|(_, c)| c), Some(&PreviewContent::Nothing));
}

#[test]
fn a_waiting_request_that_starts_or_finds_the_loader_busy_keeps_waiting() {
    for started in [Started::Yes, Started::Busy] {
        let (mut l, env) = waiting();
        assert!(!adopt(&mut l, &env, stale(), |_| started));
        assert_eq!(l.preview(), Some(&PreviewContent::Loading));
    }
}
