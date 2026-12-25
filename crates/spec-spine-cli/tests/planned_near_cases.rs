// Spec: specs/219-writing-planned-territory-is-not-an-authority-change/spec.md
//! Near cases of a planned claim that keep their full class (spec 219 3.2, 3.3).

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

const LATER_MD: &str = "specs/001-later/spec.md";
const LATER_RS: &str = "later/a.rs";

/// `001-later`, pending, with these units; `(path, planned)`.
fn later(root: &Path, units: &[(&str, bool)]) {
    let units: String = units
        .iter()
        .map(|(path, planned)| match planned {
            true => format!("  - {{ kind: file, path: \"{path}\", planned: true }}\n"),
            false => format!("  - \"{path}\"\n"),
        })
        .collect();
    spec(
        root,
        "001-later",
        "approved",
        "pending",
        &format!("establishes:\n{units}"),
    );
}

fn has(change: &Value, class: &str) -> bool {
    change["classes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c == class)
}

/// Both flags are dropped and one directory is written: not every unit that
/// lost its flag resolves, so the edit stays authority. Writing the second one
/// makes it fulfilled.
#[test]
fn every_unit_that_lost_its_flag_must_be_written() {
    let trees = trees(|root| later(root, &[("later/", true), ("other/", true)]));
    let head = trees.head.path();
    later(head, &[("later/", false), ("other/", false)]);
    write(head, LATER_RS, "");
    let one = change(&trees, &[LATER_MD, LATER_RS], LATER_MD);
    assert!(has(&one, "authority") && !has(&one, "fulfilled"), "{one}");

    write(head, "other/b.rs", "");
    let both = change(&trees, &[LATER_MD, LATER_RS, "other/b.rs"], LATER_MD);
    assert!(
        has(&both, "fulfilled") && !has(&both, "authority"),
        "{both}"
    );
}

/// The spec that planned the path no longer owns it at the head.
#[test]
fn a_planner_that_let_go_of_the_path_does_not_fulfil_it() {
    let trees = trees(|root| later(root, &[("later/", true), ("other/", true)]));
    let head = trees.head.path();
    write(head, LATER_RS, "");
    let kept = change(&trees, &[LATER_RS], LATER_RS);
    assert!(
        has(&kept, "fulfilled") && !has(&kept, "authority"),
        "{kept}"
    );

    later(head, &[("other/", true)]);
    spec(
        head,
        "002-b",
        "approved",
        "pending",
        "establishes: [\"later/\"]\n",
    );
    let taken = change(
        &trees,
        &[LATER_MD, LATER_RS, "specs/002-b/spec.md"],
        LATER_RS,
    );
    assert!(
        has(&taken, "authority") && !has(&taken, "fulfilled"),
        "{taken}"
    );

    fs::remove_dir_all(head.join("specs/002-b")).unwrap();
    let nobody = change(&trees, &[LATER_MD, LATER_RS], LATER_RS);
    assert!(!has(&nobody, "fulfilled"), "{nobody}");
}

/// Only an added path fulfils a plan; a file that was already there does not.
#[test]
fn a_modified_path_under_a_plan_is_implementation() {
    let trees = trees(|root| {
        later(root, &[("later/", true)]);
        write(root, LATER_RS, "");
    });
    write(trees.head.path(), LATER_RS, "// changed\n");
    let change = change(&trees, &[LATER_RS], LATER_RS);
    assert_eq!(change["classes"], json!(["implementation"]), "{change}");
}
