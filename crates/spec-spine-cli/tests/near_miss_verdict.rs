// Spec: specs/075-a-claim-below-the-header-window-is-not-silent/spec.md
//! A near miss is reported and decides nothing (spec 075 3.5).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn spine(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A spec, its lifecycle, and the rest of its front matter.
fn spec(root: &Path, id: &str, status: &str, implementation: &str, keys: &str) {
    write(
        root,
        &format!("specs/{id}/spec.md"),
        &format!(
            "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: {status}\nimplementation: {implementation}\n\
             created: \"2026-12-25\"\nsummary: \"s\"\n{keys}---\n# {id}\n"
        ),
    );
}

fn refresh(root: &Path) {
    for verb in ["compile", "index"] {
        let out = spine(root, &[verb]);
        assert!(
            out.status.success(),
            "{verb}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The one source file is claimed, and carries a header naming no spec. The
/// present suite compares verdicts over trees that already fail, where a near
/// miss could not show.
#[test]
fn a_near_miss_on_a_claimed_file_refuses_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"p\"\nversion = \"0.1.0\"\n",
    );
    write(root, "src/lib.rs", "// Spec: specs/999-none/spec.md\n");
    spec(
        root,
        "001-a",
        "approved",
        "complete",
        "establishes: [\"src/lib.rs\"]\n",
    );
    refresh(root);
    let args = ["index", "coverage", "--fail-on-untraced", "--json"];
    let out = spine(root, &args);
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["nearMissHeaders"][0]["path"], "src/lib.rs", "{doc}");
    assert_eq!(out.status.code(), Some(0), "{doc}");

    // A file nothing claims does refuse, so the flag is in force here.
    write(root, "src/unclaimed.rs", "");
    refresh(root);
    assert_eq!(spine(root, &args).status.code(), Some(1));
}
