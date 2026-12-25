// Spec: specs/044-index-diagnostics-reach-a-gate/spec.md
//! A stale `index check` still reports the ledger's counts, marked as the stale
//! ledger's (spec 044 3.3).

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

#[test]
fn a_stale_report_carries_the_counts_in_both_forms() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let stale = |keys: &str| {
        spec(root, "001-a", "approved", "pending", keys);
        refresh(root);
        write(
            root,
            "specs/001-a/spec.md",
            &format!(
                "{}\nmore\n",
                fs::read_to_string(root.join("specs/001-a/spec.md")).unwrap()
            ),
        );
        let prose = spine(root, &["index", "check"]);
        let json = spine(root, &["index", "check", "--json"]);
        assert_eq!(
            (prose.status.code(), json.status.code()),
            (Some(1), Some(1))
        );
        let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        assert_eq!(json["report"]["fresh"], false, "{json}");
        (String::from_utf8(prose.stderr).unwrap(), json)
    };

    // One pending claim on a file that is not there yet: a W-001.
    let (prose, json) = stale("establishes: [\"src/a.rs\"]\n");
    assert!(prose.contains("is STALE"), "{prose}");
    assert!(
        prose.contains("the stale ledger also records 1 warning(s), 0 error(s): 1 W-001"),
        "{prose}"
    );
    assert_eq!(
        json["report"]["diagnostics"]["byCode"]["W-001"], 1,
        "{json}"
    );

    // Nothing recorded, nothing said.
    let (prose, _) = stale("");
    assert!(prose.contains("is STALE"), "{prose}");
    assert!(!prose.contains("the stale ledger"), "{prose}");
}
