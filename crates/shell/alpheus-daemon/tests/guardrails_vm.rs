//! The session VM test (`tests/vm/`) takes the owner's configuration as an input at run time, so no
//! private path, remote or secret file name is written under it. Separate from `guardrails.rs`,
//! which sits at its ceiling.

use std::path::Path;

/// No private path, remote or secret file name is written under `tests/vm/`, and its lock file
/// holds no local source.
#[test]
fn the_vm_test_carries_no_private_path() {
    let vm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/vm");
    let forbidden = ["/home/", "git+ssh", "git+file", "ssh://", ".age\""];
    let mut stack = vec![vm.clone()];
    let mut files = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            // A `result` link into the store is never walked.
            if e.file_type().unwrap().is_symlink() {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            files += 1;
            for f in forbidden {
                assert!(!text.contains(f), "{} carries {f}", p.display());
            }
        }
    }
    assert!(files > 0, "tests/vm has files to scan");
    let lock: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(vm.join("flake.lock")).unwrap()).unwrap();
    for (name, node) in lock["nodes"].as_object().unwrap() {
        let locked = &node["locked"];
        let url = locked["url"].as_str().unwrap_or("");
        assert!(!(locked["type"] == "git" && url.starts_with("file:")), "lock node {name}: a local git source");
        let path = locked["path"].as_str().unwrap_or("");
        assert!(!(locked["type"] == "path" && path.starts_with('/')), "lock node {name}: an absolute path");
    }
}
