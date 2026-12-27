// Spec: specs/245-four-reports-match-their-specs/spec.md
//! Four reports say what the specs that define them ask for (spec 245).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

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

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(&out.stderr)))
}

fn spec(root: &Path, id: &str, edges: &str, body: &str) {
    let dir = root.join("specs").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-26\"\n\
             summary: \"s\"\n{edges}---\n# {id}\n{body}"
        ),
    )
    .unwrap();
}

/// 001's acceptance is carried by 002; 003 runs its own.
fn amended() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let block = |c: &str| format!("\n## Verification\n\n```verify:cli\n{c}\n```\n");
    spec(tmp.path(), "001-a", "", &block("exit 7"));
    spec(
        tmp.path(),
        "002-b",
        "amends: [\"001-a\"]\namends_verification: [\"001-a\"]\n",
        &block("echo carried"),
    );
    spec(tmp.path(), "003-c", "", &block("echo own"));
    tmp
}

/// 3.1: the JSON report names the spec whose block ran, and only when that is
/// another spec.
#[test]
fn verify_json_names_the_spec_whose_acceptance_ran() {
    let tmp = amended();
    let report = json(&spine(tmp.path(), &["verify", "001", "--json"]))["report"].clone();
    assert_eq!(report["specId"], "001-a");
    assert_eq!(report["acceptanceFrom"], "002-b");
    assert_eq!(report["outcome"], "passed");
    let own = json(&spine(tmp.path(), &["verify", "003", "--json"]))["report"].clone();
    assert!(own.get("acceptanceFrom").is_none(), "{own}");
}

/// 3.1: the text plan says it on stderr, and stdout is the commands alone.
#[test]
fn verify_plan_names_it_beside_the_commands() {
    let tmp = amended();
    let out = spine(tmp.path(), &["verify", "001", "--plan"]);
    assert_eq!(text(&out.stdout), "echo carried\n");
    let err = text(&out.stderr);
    assert!(err.contains("001-a") && err.contains("002-b"), "{err}");
    let own = spine(tmp.path(), &["verify", "003", "--plan"]);
    assert_eq!(text(&own.stdout), "echo own\n");
    assert_eq!(text(&own.stderr), "");
}

/// 3.1: the text form of a run stays as it is: it names the spec before the
/// first command (spec 082 3.4).
#[test]
fn verify_text_names_it_before_the_first_command() {
    let tmp = amended();
    let out = text(&spine(tmp.path(), &["verify", "001"]).stdout);
    let named = out.find("acceptance amended by 002-b").expect(&out);
    let first = out.find("[verify] $ echo carried").expect(&out);
    assert!(named < first, "{out}");
}

/// 3.2: a parser's message of several lines gives a `summary` of one, and
/// `error.message` keeps the whole.
#[test]
fn a_summary_is_one_line() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("spec-spine.toml"), "[layout\n").unwrap();
    let doc = json(&spine(tmp.path(), &["check", "--json"]));
    let summary = doc["summary"].as_str().unwrap();
    let message = doc["error"]["message"].as_str().unwrap();
    assert!(message.lines().count() > 1, "{message}");
    assert_eq!(summary, message.lines().next().unwrap());
}

/// 3.3: a device that refuses the write is I/O, exit 4, with the reason.
#[cfg(target_os = "linux")]
#[test]
fn a_failed_write_exits_four() {
    let tmp = amended();
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(tmp.path())
        .args(["verify", "003", "--plan"])
        .stdout(full)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    assert!(text(&out.stderr).contains("cannot write to stdout"));
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
}

fn commit(root: &Path) {
    for verb in ["compile", "index"] {
        let out = spine(root, &[verb]);
        assert!(out.status.success(), "{verb}: {}", text(&out.stderr));
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "c"]);
}

/// A repository whose last commit deletes `src/gone.rs` from the directory
/// 001 claims, editing 001 as well when `authored`.
fn deletion(authored: bool) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("src")).unwrap();
    for f in ["gone.rs", "kept.rs"] {
        fs::write(root.join("src").join(f), "pub fn f() {}\n").unwrap();
    }
    let claim = "establishes:\n  - { kind: directory, path: \"src/\" }\n";
    spec(root, "001-a", claim, "");
    git(root, &["init", "-q"]);
    commit(root);
    fs::remove_file(root.join("src/gone.rs")).unwrap();
    if authored {
        spec(root, "001-a", claim, "\nThe file is gone.\n");
    }
    commit(root);
    tmp
}

const RANGE: [&str; 5] = ["couple", "--base", "HEAD~1", "--head", "HEAD"];
const AT_BASE: &str = "\n  deleted 'src/gone.rs': owners read from merge-base\n";

/// 3.4: passed, refused and waived all say which snapshot judged the deletion.
#[test]
fn couple_says_which_snapshot_judged_a_deletion() {
    let tmp = deletion(true);
    let out = spine(tmp.path(), &RANGE);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains(AT_BASE), "{}", text(&out.stdout));

    let tmp = deletion(false);
    let out = spine(tmp.path(), &RANGE);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    assert!(text(&out.stderr).contains(AT_BASE), "{}", text(&out.stderr));

    let body = tmp.path().join("body.txt");
    fs::write(&body, "Spec-Drift-Waiver: a test\n").unwrap();
    let waived = [&RANGE[..], &["--pr-body", body.to_str().unwrap()]].concat();
    let out = spine(tmp.path(), &waived);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains(AT_BASE), "{}", text(&out.stdout));
}

/// 3.4: a deletion only the working tree has is judged at `HEAD`, and the text
/// names the snapshot the JSON form names.
#[test]
fn couple_names_the_head_commit_for_an_uncommitted_deletion() {
    let tmp = deletion(true);
    let root = tmp.path();
    fs::write(root.join("src/brief.rs"), "pub fn f() {}\n").unwrap();
    commit(root);
    fs::remove_file(root.join("src/brief.rs")).unwrap();
    let args = [&RANGE[..], &["--include-uncommitted"]].concat();
    let out = spine(root, &args);
    let all = text(&out.stdout) + &text(&out.stderr);
    assert!(
        all.contains("\n  deleted 'src/brief.rs': owners read from head-commit\n"),
        "{all}"
    );
    let doc = json(&spine(root, &[&args[..], &["--json"]].concat()));
    assert_eq!(doc["report"]["deletions"][0]["snapshot"], "head-commit");
}

/// 3.4: a report with no deletion keeps its text.
#[test]
fn couple_without_a_deletion_is_unchanged() {
    let tmp = deletion(true);
    let root = tmp.path();
    fs::write(root.join("notes.md"), "n\n").unwrap();
    commit(root);
    let out = spine(root, &RANGE);
    assert_eq!(
        text(&out.stdout),
        "spec-spine couple: OK: 1 path(s) checked, no drift.\n"
    );
}
