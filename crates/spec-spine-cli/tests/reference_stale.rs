// Spec: specs/223-a-stale-reference-ledger-names-its-drift/spec.md
//! Spec 223: a stale-ledger refusal from `reference generate`, `model` and
//! `check` names which committed tree drifted, which shards, and the remedy.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../spec-spine-core/tests/fixtures/reference/corpus"
);

fn bin(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .arg("--repo")
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

fn corpus() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(Path::new(FIXTURE), tmp.path());
    for verb in ["compile", "index"] {
        let out = bin(tmp.path(), &[verb]);
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    }
    fs::write(
        tmp.path().join("reference-request.json"),
        r#"{"schemaVersion":"2.0.0","outputDir":"docs/reference","specs":{"select":"all"}}"#,
    )
    .unwrap();
    tmp
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The committed shard of `file` under the tree whose path contains `tree`.
fn shard(root: &Path, tree: &str, file: &str) -> PathBuf {
    fn walk(dir: &Path, tree: &str, file: &str) -> Option<PathBuf> {
        for e in fs::read_dir(dir).ok()? {
            let p = e.ok()?.path();
            if p.is_dir() {
                if let Some(hit) = walk(&p, tree, file) {
                    return Some(hit);
                }
            } else if p.file_name().is_some_and(|n| n == file) && p.to_string_lossy().contains(tree)
            {
                return Some(p);
            }
        }
        None
    }
    walk(root, tree, file).expect("the committed shard")
}

fn reference(root: &Path, verb: &str, json: bool) -> Output {
    let mut args = vec!["reference", verb, "--request", "reference-request.json"];
    if json {
        args.push("--json");
    }
    bin(root, &args)
}

const REMEDY: &str = "run `spec-spine compile`, then `spec-spine index`";

#[test]
fn a_stale_registry_is_named_with_its_shard_and_the_remedy() {
    let repo = corpus();
    let root = repo.path();
    fs::write(
        root.join("specs/002-beta/spec.md"),
        "---\nid: \"002-beta\"\n---\n",
    )
    .unwrap();
    for (verb, json) in [("generate", false), ("model", true)] {
        let out = reference(root, verb, json);
        assert_eq!(out.status.code(), Some(1), "{verb}");
        // The text refusal on stderr, or the JSON envelope on stdout.
        let err = format!("{}{}", stderr(&out), String::from_utf8_lossy(&out.stdout));
        assert!(
            err.contains("committed spec registry with"),
            "{verb}: {err}"
        );
        assert!(err.contains("002-beta.json"), "{verb}: {err}");
        assert!(err.contains(REMEDY), "{verb}: {err}");
        assert!(!err.contains("a stale ledger"), "{verb}: {err}");
    }
    let out = reference(root, "check", true);
    assert_eq!(out.status.code(), Some(1));
    let envelope: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let finding = &envelope["report"]["findings"][0];
    assert_eq!(finding["kind"], "ledger-stale");
    let detail = finding["detail"].as_str().unwrap();
    assert!(detail.contains("committed spec registry with"), "{detail}");
    assert!(detail.contains("002-beta.json"), "{detail}");
    assert!(detail.contains(REMEDY), "{detail}");
}

#[test]
fn a_stale_index_alone_is_named_as_the_index() {
    let repo = corpus();
    let root = repo.path();
    fs::remove_file(shard(root, "codebase-index", "001-alpha.json")).unwrap();
    let out = reference(root, "generate", false);
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(err.contains("committed codebase index with"), "{err}");
    assert!(err.contains("001-alpha.json"), "{err}");
    assert!(!err.contains("committed spec registry with"), "{err}");
    assert!(err.contains(REMEDY), "{err}");
}
