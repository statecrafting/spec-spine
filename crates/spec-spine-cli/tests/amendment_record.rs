// Spec: specs/258-the-index-carries-the-amendment-record/spec.md
//! Spec 258: the index carries a spec's `amendment_record`, so `couple` and
//! `index owner` read the owner that spec 005 §3.3 gives it. Through the
//! shipped binary.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

const DOC: &str = "specs/001-base/spec.md";

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .arg("--repo")
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

fn ok(root: &Path, args: &[&str]) -> String {
    let out = run(root, args);
    let text = String::from_utf8(out.stdout).unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {text}{err}");
    text
}

/// `001` names its record as `record` says. `003` claims `001`'s document when
/// `claimed`, which gives that path the base owner the widening needs.
fn corpus(record: &str, claimed: bool) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let claim = if claimed {
        "establishes:\n  - \"specs/001-base/spec.md\"\n"
    } else {
        ""
    };
    for (id, extra) in [
        ("001-base", record),
        ("002-record", ""),
        ("003-claims", claim),
        ("004-other", ""),
    ] {
        let dir = tmp.path().join("specs").join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("spec.md"),
            format!(
                "---\nid: \"{id}\"\ntitle: \"{id}\"\nstatus: approved\n\
                 created: \"2026-01-01\"\nsummary: \"s\"\n{extra}---\n# {id}\n"
            ),
        )
        .unwrap();
    }
    ok(tmp.path(), &["compile"]);
    ok(tmp.path(), &["index"]);
    tmp
}

/// The exit code of `couple` for a change to exactly these paths.
fn couple(root: &Path, paths: &[&str]) -> i32 {
    let list = root.join("paths.txt");
    fs::write(&list, paths.join("\n") + "\n").unwrap();
    let out = run(root, &["couple", "--paths-from", list.to_str().unwrap()]);
    out.status.code().unwrap()
}

fn owners(root: &Path) -> Vec<(String, String, String)> {
    let json: Value = serde_json::from_str(&ok(root, &["index", "owner", DOC, "--json"])).unwrap();
    let text = |o: &Value, key: &str| o[key].as_str().unwrap_or_default().to_string();
    json["owners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (text(o, "specId"), text(o, "claim"), text(o, "edge")))
        .collect()
}

/// §3.1: the full id and the short one name the same owner.
#[test]
fn index_owner_names_the_record() {
    for named in ["002-record", "002"] {
        let tmp = corpus(&format!("amendment_record: \"{named}\"\n"), true);
        let expected = (
            "002-record".to_string(),
            "amendment record of 001-base".to_string(),
            "amends".to_string(),
        );
        let found = owners(tmp.path());
        assert!(found.contains(&expected), "{named}: {found:?}");
    }
}

/// §3.2: an edit to the record clears a change to the document, and an edit to
/// an unrelated spec does not.
#[test]
fn an_edit_to_the_record_clears_the_document() {
    let tmp = corpus("amendment_record: \"002-record\"\n", true);
    let record = "specs/002-record/spec.md";
    assert_eq!(couple(tmp.path(), &[DOC]), 1);
    assert_eq!(couple(tmp.path(), &[DOC, "specs/004-other/spec.md"]), 1);
    assert_eq!(couple(tmp.path(), &[DOC, record]), 0);

    let without = corpus("", true);
    assert_eq!(couple(without.path(), &[DOC, record]), 1);
}

/// §3.2: a document that no spec claims gains no owner (005 §3.3's guard).
#[test]
fn an_unclaimed_document_gains_no_owner() {
    let tmp = corpus("amendment_record: \"002-record\"\n", false);
    assert_eq!(owners(tmp.path()), vec![]);
    assert_eq!(couple(tmp.path(), &[DOC]), 0);
}

/// §3.3: a spec that names no record has no member in its index record.
#[test]
fn a_spec_without_a_record_is_written_as_before() {
    let tmp = corpus("amendment_record: \"002-record\"\n", true);
    let shard = |id: &str| -> Value {
        let path = tmp
            .path()
            .join(format!(".derived/codebase-index/by-spec/{id}.json"));
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };
    assert_eq!(
        shard("001-base")["mapping"]["amendmentRecord"],
        "002-record"
    );
    for id in ["002-record", "003-claims", "004-other"] {
        assert!(
            shard(id)["mapping"].get("amendmentRecord").is_none(),
            "{id}"
        );
    }
}
