// Spec: specs/071-a-change-is-classified-under-the-bases-rules/spec.md
//! Every front matter key spec 071 3.3 names, classified by `delta`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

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

/// The merge base, committed ledger included, and a head that starts as a copy.
struct Trees {
    base: tempfile::TempDir,
    head: tempfile::TempDir,
}

fn trees(fill: impl Fn(&Path)) -> Trees {
    let trees = Trees {
        base: tempfile::tempdir().unwrap(),
        head: tempfile::tempdir().unwrap(),
    };
    for tree in [&trees.base, &trees.head] {
        fill(tree.path());
        refresh(tree.path());
    }
    trees
}

/// The report's entry for `path`, when `changed` is what the head changed.
fn change(trees: &Trees, changed: &[&str], path: &str) -> Value {
    let request = json!({
        "baseRoot": trees.base.path(),
        "headRoot": trees.head.path(),
        "changed": changed,
        "commits": {"base": "b".repeat(40), "mergeBase": "c".repeat(40), "head": "d".repeat(40)},
    });
    let report = spec_spine_core::delta_json(&request.to_string()).unwrap();
    let report: Value = serde_json::from_str(&report).unwrap();
    let changes = report["changes"].as_array().unwrap();
    changes
        .iter()
        .find(|c| c["path"] == path)
        .unwrap_or_else(|| panic!("{report}"))
        .clone()
}

const SPEC_A: &str = "specs/001-a/spec.md";

/// `001-a` as the head changed it: `keys` added to a spec that had none.
fn added(status: &str, keys: &str) -> Value {
    let trees = trees(|root| {
        spec(root, "001-a", "approved", "complete", "");
        spec(
            root,
            "002-b",
            "approved",
            "complete",
            "establishes: [\"src/b.rs\"]\n",
        );
        write(root, "src/b.rs", "");
    });
    spec(trees.head.path(), "001-a", status, "complete", keys);
    change(&trees, &[SPEC_A], SPEC_A)
}

#[test]
fn every_edge_and_depends_on_is_authority() {
    for (key, value) in [
        ("establishes", "[\"src/b.rs\"]"),
        (
            "extends",
            "[{ spec: \"002-b\", unit: \"src/b.rs\", nature: additive }]",
        ),
        ("refines", "[{ aspect: \"a\", refines_specs: [\"002-b\"] }]"),
        ("supersedes", "[\"002-b\"]"),
        ("amends", "[\"002-b\"]"),
        (
            "co_authority",
            "[{ unit: \"src/b.rs\", with_specs: [\"002-b\"] }]",
        ),
        ("constrains", "[{ target_specs: [\"002-b\"], note: \"n\" }]"),
        ("references", "[{ unit: \"src/b.rs\", role: context }]"),
        ("depends_on", "[\"002-b\"]"),
    ] {
        let change = added("approved", &format!("{key}: {value}\n"));
        assert_eq!(change["classes"], json!(["authority"]), "{key}: {change}");
        let edges = change["authority"]["edgesAdded"].as_object().unwrap();
        assert_eq!(edges.keys().collect::<Vec<_>>(), [key], "{change}");
    }
}

#[test]
fn every_lifecycle_key_is_lifecycle() {
    for (status, keys) in [
        ("retired", ""),
        ("approved", "superseded_by: \"002-b\"\n"),
        ("approved", "retirement_rationale: \"r\"\n"),
    ] {
        let change = added(status, keys);
        assert_eq!(
            change["classes"],
            json!(["lifecycle"]),
            "{status} {keys}: {change}"
        );
    }
}
