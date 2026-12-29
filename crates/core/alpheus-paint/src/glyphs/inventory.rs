//! The faces worth loading: the inventory of a font directory and the database kept from it.

use alpheus_common::config::font::FontConfig;
use cosmic_text::fontdb;
use std::path::{Path, PathBuf};

fn has_family(f: &fontdb::FaceInfo, family: &str) -> bool {
    f.families.iter().any(|(n, _)| n == family)
}

/// True if `family` has no upright face (normal style, vertical posture) in
/// the database. A family that only has italic or oblique faces is then
/// treated as absent (replacement and warning, see `from_dir`) rather than
/// silently loading no face at all.
pub fn no_upright_face(db: &fontdb::Database, family: &str) -> bool {
    !db.faces().any(|f| has_family(f, family) && f.style == fontdb::Style::Normal)
}

/// Deterministic sort key for a face, to pick a replacement: by family name
/// then path then index, never by `fontdb`'s traversal order (itself
/// `read_dir`, which changes from one machine to another).
fn sort_key(f: &fontdb::FaceInfo) -> (String, String, u32) {
    let family = f.families.first().map(|(n, _)| n.clone()).unwrap_or_default();
    let path = match &f.source {
        fontdb::Source::File(p) => p.display().to_string(),
        _ => String::new(),
    };
    (family, path, f.index)
}

/// Monospace replacement: among upright faces (normal style), the first by
/// `sort_key`, for a stable pick from one machine to another.
pub fn find_replacement<'a>(faces: impl Iterator<Item = &'a fontdb::FaceInfo>) -> Option<String> {
    faces
        .filter(|f| f.monospaced && f.style == fontdb::Style::Normal)
        .min_by_key(|f| sort_key(f))
        .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
}

/// Faces to load for a family: the regular and the bold one (normal style,
/// weight closest to 400 and to 700), with no duplicate. Returned as cloned
/// `FaceInfo` (id reset to `ID::dummy()`, see `from_dir`) rather than as a
/// `Source`: a font packaged as a collection (.ttc, common for system CJK
/// fonts) must only bring THIS face into the final database, never every
/// other face in its file.
fn useful_faces(inventory: &fontdb::Database, family: &str) -> Vec<fontdb::FaceInfo> {
    let faces: Vec<&fontdb::FaceInfo> = inventory.faces().filter(|f| has_family(f, family) && f.style == fontdb::Style::Normal).collect();
    let closest = |target: i32| faces.iter().min_by_key(|f| (i32::from(f.weight.0) - target).abs()).map(|f| f.id);
    let mut ids = Vec::new();
    for id in [closest(400), closest(700)].into_iter().flatten() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.into_iter()
        .filter_map(|id| inventory.face(id))
        .map(|f| {
            let mut info = f.clone();
            info.id = fontdb::ID::dummy();
            info
        })
        .collect()
}

/// A family's name for comparing with a file's: lower case, letters and digits only
/// ("JetBrainsMono Nerd Font" and `JetBrainsMonoNerdFont-Bold.ttf` start alike).
fn name_key(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// The font files under `dir` (subdirectories too, symlinks followed) whose name starts with one of
/// `families`' (`name_key`): the only ones worth parsing for them. Opens nothing but the directories.
fn named_font_files(dir: &Path, families: &[&str]) -> Vec<PathBuf> {
    fn walk(dir: &Path, keys: &[String], depth: u8, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            if meta.is_dir() {
                if depth > 0 {
                    walk(&path, keys, depth - 1, found);
                }
                continue;
            }
            let font = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| ["ttf", "ttc", "otf", "otc"].contains(&e.to_ascii_lowercase().as_str()));
            let key = name_key(&entry.file_name().to_string_lossy());
            if meta.is_file() && font && keys.iter().any(|k| key.starts_with(k.as_str())) {
                found.push(path);
            }
        }
    }
    let keys: Vec<String> = families.iter().map(|f| name_key(f)).collect();
    let mut found = Vec::new();
    walk(dir, &keys, 4, &mut found);
    found
}

/// The metadata of the faces of `dir` worth knowing for `families`. Parsing a face is the cost: only
/// the files named after a wanted family are parsed (the filter assumes all of a family's faces are
/// named alike: a bold under another name is lost when the upright face was found by name), and the
/// whole directory when that does not find every family (a file not named after its family, a family
/// that is not there).
pub fn directory_inventory(dir: &Path, families: &[&str]) -> fontdb::Database {
    let mut inventory = fontdb::Database::new();
    for file in named_font_files(dir, families) {
        let _ = inventory.load_font_file(file);
    }
    if families.iter().any(|f| no_upright_face(&inventory, f)) {
        inventory = fontdb::Database::new();
        inventory.load_fonts_dir(dir);
    }
    inventory
}

/// The faces on offer, metadata only: the package's directory, then the system fonts if one of the
/// configured families has no upright face there.
pub(crate) fn font_inventory(directory: Option<&Path>, font: &FontConfig) -> fontdb::Database {
    let mut inventory = fontdb::Database::new();
    let wanted = std::iter::once(&font.family).chain(&font.fallback);
    if let Some(d) = directory {
        let families: Vec<&str> = wanted.clone().map(String::as_str).collect();
        inventory = directory_inventory(d, &families);
    }
    if wanted.clone().any(|f| no_upright_face(&inventory, f)) {
        inventory.load_system_fonts();
    }
    inventory
}

/// The database of the faces `family` and the fallbacks need, a warning for each fallback with none.
pub(crate) fn useful_database(
    inventory: &fontdb::Database,
    family: &str,
    font: &FontConfig,
    warnings: &mut Vec<String>,
) -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for f in useful_faces(inventory, family) {
        db.push_face_info(f);
    }
    for r in &font.fallback {
        let faces = useful_faces(inventory, r);
        if faces.is_empty() {
            warnings.push(format!("fallback font \"{r}\" not found"));
        }
        for f in faces {
            db.push_face_info(f);
        }
    }
    db
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("alpheus-fonts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in files {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        dir
    }

    fn names(dir: &Path, families: &[&str]) -> Vec<String> {
        let mut found: Vec<String> =
            named_font_files(dir, families).iter().map(|p| p.strip_prefix(dir).unwrap().display().to_string()).collect();
        found.sort();
        found
    }

    #[test]
    fn only_the_files_named_after_a_wanted_family_are_candidates() {
        let dir = dir_with(
            "named",
            &[
                "DejaVuSansMono.ttf",
                "DejaVuSansMono-Bold.TTF",
                "DejaVuSans.ttf",
                "JetBrainsMonoNerdFontMono-Regular.ttf",
                "JetBrainsMonoNLNerdFont-Bold.ttf",
                "dejavu sans mono-oblique.otf",
                "DejaVuSansMono.txt",
                "sub/DejaVuSansMono-Nested.ttf",
            ],
        );
        let found = names(&dir, &["DejaVu Sans Mono", "JetBrainsMono Nerd Font Mono"]);
        std::fs::remove_dir_all(&dir).unwrap();
        // Case, spaces and punctuation of the family are ignored; the extension must be a font's;
        // a subdirectory is searched; `DejaVuSans.ttf` is another family and `...NL...` another file.
        assert_eq!(
            found,
            [
                "DejaVuSansMono-Bold.TTF",
                "DejaVuSansMono.ttf",
                "JetBrainsMonoNerdFontMono-Regular.ttf",
                "dejavu sans mono-oblique.otf",
                "sub/DejaVuSansMono-Nested.ttf"
            ]
        );
    }

    #[test]
    fn a_directory_with_no_candidate_gives_none_so_the_caller_scans_everything() {
        let dir = dir_with("none", &["Unrelated-Regular.ttf", "Other.otf"]);
        let found = names(&dir, &["DejaVu Sans Mono"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(found.is_empty(), "{found:?}");
    }
}
