// Spec: specs/100-a-deleted-path-is-judged-where-it-lived/spec.md
//! `couple_json`'s `priorRoots`: a caller without Git names the exported trees,
//! and a deletion is judged where it lived (spec 100 3.1, 3.2, 3.8).

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

/// A tree with one spec, `001-a`, that claims `claimed`, under `specs_dir`.
fn tree(specs_dir: &str, claimed: &[&str]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for path in claimed {
        fs::write(root.join(path), "x\n").unwrap();
    }
    if specs_dir != "specs" {
        fs::write(
            root.join("spec-spine.toml"),
            format!("[layout]\nspecs_dir = \"{specs_dir}\"\n"),
        )
        .unwrap();
    }
    let dir = root.join(specs_dir).join("001-a");
    fs::create_dir_all(&dir).unwrap();
    let units: String = claimed.iter().map(|p| format!("  - \"{p}\"\n")).collect();
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: \"001-a\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
             summary: \"s\"\nestablishes:\n{units}---\n# 001-a\n"
        ),
    )
    .unwrap();
    tmp
}

/// The tree under judgment: `gone.txt` and the claim on it are both gone.
fn head() -> tempfile::TempDir {
    let tmp = tree("specs", &["kept.txt"]);
    for verb in ["compile", "index"] {
        let out = Command::new(env!("CARGO_BIN_EXE_spec-spine"))
            .current_dir(tmp.path())
            .arg(verb)
            .output()
            .unwrap();
        assert!(out.status.success(), "{verb}: {out:?}");
    }
    tmp
}

fn judge(root: &Path, changed: &[&str], prior: Option<Value>) -> Value {
    let mut files = vec![json!({"path": "gone.txt", "deleted": true})];
    files.extend(changed.iter().map(|p| json!({"path": p})));
    let mut request = json!({"repoRoot": root, "diff": {"files": files}});
    if let Some(prior) = prior {
        request["priorRoots"] = prior;
    }
    let report = spec_spine_core::couple_json(&request.to_string()).unwrap();
    serde_json::from_str(&report).unwrap()
}

/// The refused paths, and the snapshot that answered for `gone.txt`.
fn verdict(report: &Value) -> (Vec<&str>, &str) {
    let refused = report["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["path"].as_str().unwrap())
        .collect();
    let deletions = report["deletions"].as_array().unwrap();
    assert_eq!(deletions.len(), 1, "{report}");
    (refused, deletions[0]["snapshot"].as_str().unwrap())
}

#[test]
fn a_deletion_is_judged_at_the_merge_base_root() {
    let (base, head) = (tree("specs", &["gone.txt", "kept.txt"]), head());
    let root = head.path();

    // Without the member the head answers, where nothing claims the path.
    assert_eq!(verdict(&judge(root, &[], None)), (vec![], "head-tree"));

    let prior = json!({"mergeBase": base.path()});
    let report = judge(root, &[], Some(prior.clone()));
    assert_eq!(verdict(&report), (vec!["gone.txt"], "merge-base"));
    assert!(
        report["violations"][0].to_string().contains("001-a"),
        "{report}"
    );

    let report = judge(root, &["specs/001-a/spec.md"], Some(prior));
    assert_eq!(verdict(&report), (vec![], "merge-base"));
}

/// Added and claimed by the commits, deleted by the working tree: only the head
/// commit knows the claim.
#[test]
fn a_working_tree_deletion_is_judged_at_the_head_commit_root() {
    let base = tree("specs", &["kept.txt"]);
    let commit = tree("specs", &["gone.txt", "kept.txt"]);
    let head = head();
    let prior = |worktree: &[&str]| {
        json!({
            "mergeBase": base.path(),
            "headCommit": commit.path(),
            "worktreeDeletions": worktree,
        })
    };
    let report = judge(head.path(), &[], Some(prior(&["gone.txt"])));
    assert_eq!(verdict(&report), (vec!["gone.txt"], "head-commit"));

    let report = judge(head.path(), &[], Some(prior(&[])));
    assert_eq!(verdict(&report), (vec![], "merge-base"));
}

/// The root keeps its corpus elsewhere, and only its own configuration says so.
#[test]
fn a_root_is_read_under_its_own_configuration() {
    let (base, head) = (tree("corpus", &["gone.txt", "kept.txt"]), head());
    let prior = json!({"mergeBase": base.path()});
    let report = judge(head.path(), &[], Some(prior));
    assert_eq!(verdict(&report), (vec!["gone.txt"], "merge-base"));
}
