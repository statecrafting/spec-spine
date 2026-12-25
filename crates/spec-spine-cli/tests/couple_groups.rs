// Spec: specs/242-a-refusal-names-shared-owners-once/spec.md
//! `couple`'s text refusal names a set of owners once, however many paths share
//! it, and caps a long set (spec 242).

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

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A corpus of `(id, claims)`, compiled and indexed, with every path in
/// `changed` listed in `paths.txt`.
fn corpus(specs: &[(&str, &[&str])], changed: &[&str]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    for path in changed {
        fs::write(root.join(path), "pub fn f() {}\n").unwrap();
    }
    for (id, claims) in specs {
        let dir = root.join("specs").join(id);
        fs::create_dir_all(&dir).unwrap();
        let claims: String = claims.iter().map(|c| format!("  - \"{c}\"\n")).collect();
        fs::write(
            dir.join("spec.md"),
            format!(
                "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
                 summary: \"s\"\nestablishes:\n{claims}---\n# {id}\n"
            ),
        )
        .unwrap();
    }
    for verb in ["compile", "index"] {
        let out = spine(root, &[verb]);
        assert!(out.status.success(), "{verb}: {}", text(&out.stderr));
    }
    fs::write(root.join("paths.txt"), changed.join("\n") + "\n").unwrap();
    tmp
}

const COUPLE: [&str; 3] = ["couple", "--paths-from", "paths.txt"];

/// 3.1: the shared set is named once under its paths, each still on a line
/// that starts with its code, and a path with owners of its own reads as before.
#[test]
fn paths_with_the_same_owners_are_listed_together() {
    let tmp = corpus(
        &[
            ("001-a", &["src/a.rs", "src/c.rs"]),
            ("002-b", &["src/a.rs", "src/b.rs", "src/c.rs"]),
        ],
        &["src/a.rs", "src/b.rs", "src/c.rs"],
    );
    let out = spine(tmp.path(), &COUPLE);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(err.contains("couple: 3 drift violation(s)"), "{err}");
    assert!(
        err.contains(
            "\n  C-001 'src/a.rs'\n  C-001 'src/c.rs'\n        changed without an authoring \
             edit to any owning spec (001-a, 002-b)\n  C-001 'src/b.rs' changed without an \
             authoring edit to any owning spec (002-b)\n"
        ),
        "{err}"
    );
}

/// 3.2: eight owners are all named, in sorted order though the specs are written
/// in reverse; a ninth is counted, and the read that lists
/// every one is given with the path in it.
#[test]
fn a_long_owner_set_is_counted_past_eight() {
    let ids: Vec<String> = (1..=9).map(|n| format!("00{n}-s")).collect();
    let specs = |n: usize| -> Vec<(&str, &[&str])> {
        ids[..n]
            .iter()
            .rev()
            .map(|id| (id.as_str(), &["src/a.rs"] as &[&str]))
            .collect()
    };
    let first_eight = ids[..8].join(", ");
    let eight = corpus(&specs(8), &["src/a.rs"]);
    let err = text(&spine(eight.path(), &COUPLE).stderr);
    assert!(err.contains(&format!("({first_eight})\n")), "{err}");
    assert!(!err.contains(" more: "), "{err}");

    let nine = corpus(&specs(9), &["src/a.rs"]);
    let err = text(&spine(nine.path(), &COUPLE).stderr);
    assert!(
        err.contains(&format!(
            "({first_eight}, and 1 more: `spec-spine index owner src/a.rs` lists them)\n"
        )),
        "{err}"
    );
}

/// 3.3: the document keeps one violation per path, each with every owner.
#[test]
fn the_json_form_is_neither_grouped_nor_capped() {
    let ids: Vec<String> = (1..=9).map(|n| format!("00{n}-s")).collect();
    let specs: Vec<(&str, &[&str])> = ids
        .iter()
        .map(|id| (id.as_str(), &["src/a.rs", "src/b.rs"] as &[&str]))
        .collect();
    let tmp = corpus(&specs, &["src/a.rs", "src/b.rs"]);
    let out = spine(
        tmp.path(),
        &["couple", "--paths-from", "paths.txt", "--json"],
    );
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let violations = doc["report"]["violations"].as_array().unwrap();
    assert_eq!(violations.len(), 2);
    for v in violations {
        assert_eq!(v["owners"], serde_json::json!(ids));
        assert!(v["message"].as_str().unwrap().contains("009-s"), "{v}");
    }
}
