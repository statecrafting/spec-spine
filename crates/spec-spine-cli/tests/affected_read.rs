// Spec: specs/158-the-affected-selection-is-a-governed-read/spec.md
//! The Git half of `verify --affected-by`: what it refuses, and which revision
//! it reads (spec 158 3.1, 3.2). The selection rules are the core suite's.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(program: &str, root: &Path, args: &[&str]) -> Output {
    Command::new(program)
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn git(root: &Path, args: &[&str]) {
    let out = run("git", root, args);
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn verify(root: &Path, args: &[&str]) -> Output {
    let args = [&["verify"][..], args].concat();
    run(env!("CARGO_BIN_EXE_spec-spine"), root, &args)
}

fn spec(root: &Path, command: &str) {
    fs::create_dir_all(root.join("specs/001-a")).unwrap();
    fs::write(
        root.join("specs/001-a/spec.md"),
        format!(
            "---\nid: \"001-a\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
             summary: \"s\"\n---\n# 001-a\n\n## Verification\n\n```verify:cli\n{command}\n```\n"
        ),
    )
    .unwrap();
}

/// Two commits on `main`, the second changing the block of `001-a`.
fn repository() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "t"]);
    git(root, &["config", "user.email", "t@t"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    for command in ["echo first", "echo second"] {
        spec(root, command);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", command]);
    }
    tmp
}

/// A base the head shares no history with, or that names nothing, is refused.
/// An empty selection there would let a merge queue run nothing and pass.
#[test]
fn a_base_that_cannot_be_compared_is_refused() {
    let tmp = repository();
    let root = tmp.path();
    git(root, &["checkout", "-q", "--orphan", "other"]);
    git(root, &["commit", "-q", "-m", "unrelated"]);
    git(root, &["checkout", "-q", "main"]);
    for base in ["other", "no-such-ref"] {
        let text = verify(root, &["--affected-by", base, "--plan"]);
        assert_eq!(text.status.code(), Some(2), "{base}");
        assert!(text.stdout.is_empty(), "{base}");

        let json = verify(root, &["--affected-by", base, "--plan", "--json"]);
        assert_eq!(json.status.code(), Some(2), "{base}");
        let out = String::from_utf8_lossy(&json.stdout).into_owned();
        assert!(!out.contains("\"selected\""), "{base}: {out}");
    }
}

/// The read executes nothing, so without `--plan` it is a usage refusal.
#[test]
fn a_selection_without_plan_is_a_usage_refusal() {
    let tmp = repository();
    let out = verify(tmp.path(), &["--affected-by", "HEAD~1"]);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
}

/// The plan is the head's, whatever the working tree holds.
#[test]
fn the_plan_is_read_at_the_head_and_not_from_the_working_tree() {
    let tmp = repository();
    let root = tmp.path();
    let read = |head: &str| -> serde_json::Value {
        let args = [
            "--affected-by",
            "main~1",
            "--head",
            head,
            "--plan",
            "--json",
        ];
        let out = verify(root, &args);
        assert_eq!(out.status.code(), Some(0), "{head}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let committed = read("main");
    let selected = committed["selected"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{committed}");
    assert_eq!(selected[0]["id"], "001-a");
    assert_eq!(selected[0]["plan"], serde_json::json!(["echo second"]));

    spec(root, "echo uncommitted");
    assert_eq!(read("main"), committed);

    git(root, &["commit", "-q", "-a", "-m", "third"]);
    git(root, &["checkout", "-q", "main~1"]);
    let moved = read("main");
    assert_eq!(
        moved["selected"][0]["plan"],
        serde_json::json!(["echo uncommitted"])
    );
}
