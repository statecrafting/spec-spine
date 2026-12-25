// Spec: specs/079-a-blocking-claim-is-not-a-stale-shard/spec.md
//! The unresolved-claim report is capped, and says where the rest is
//! (spec 079 3.3).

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

/// `index check`'s report over a complete spec that claims `n` absent files.
fn report(n: usize) -> String {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let units: String = (0..n)
        .map(|i| format!("  - \"src/f{i:02}.rs\"\n"))
        .collect();
    spec(
        root,
        "001-a",
        "approved",
        "complete",
        &format!("establishes:\n{units}"),
    );
    for verb in ["compile", "index"] {
        assert_eq!(spine(root, &[verb]).status.code(), Some(0), "{verb}");
    }
    let out = spine(root, &["index", "check"]);
    assert_eq!(out.status.code(), Some(1));
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn a_capped_report_points_at_the_full_list() {
    let claims = |text: &str| text.lines().filter(|l| l.starts_with("  I-004 ")).count();
    let whole = report(20);
    assert_eq!(claims(&whole), 20, "{whole}");
    assert!(!whole.contains("index diagnostics"), "{whole}");

    let capped = report(23);
    assert_eq!(claims(&capped), 20, "{capped}");
    assert!(
        capped.contains("and 3 more (`spec-spine index diagnostics` lists them all)"),
        "{capped}"
    );
    assert!(capped.contains("23 unresolved claim(s)"), "{capped}");
}
