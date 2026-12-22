// Spec: specs/228-a-gate-names-what-it-left-out/spec.md
//! Two messages that name what they used to leave out (spec 228): the
//! uncommitted paths an unflagged `couple` did not judge, and the file whose
//! edit made the inputs record stale.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// One owned source file and one hashed governance input, committed fresh.
fn repo(root: &Path) {
    write(
        root,
        "spec-spine.toml",
        "[index]\nextra_hashed_inputs = [\"AGENTS.md\", \"rules/*.md\"]\n",
    );
    write(root, "AGENTS.md", "# agents\n");
    write(root, "rules/one.md", "# one\n");
    write(
        root,
        "specs/001-a/spec.md",
        "---\nid: \"001-a\"\ntitle: \"a\"\nstatus: approved\ncreated: \"2026-12-22\"\n\
         implementation: complete\nsummary: \"s\"\nestablishes:\n  - \"src/\"\n---\n\n# a\n",
    );
    write(root, "src/a.rs", "pub fn a() {}\n");
    write(root, ".gitignore", "build-meta.json\n");
    for verb in ["compile", "index"] {
        let out = run(root, &[verb]);
        assert!(out.status.success(), "{verb}: {}", text(&out.stderr));
    }
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
}

const COUPLE: [&str; 5] = ["couple", "--base", "main", "--head", "HEAD"];

/// 3.1: the pass stands, on the same stdout, and the note says it was over
/// less than the tree holds.
#[test]
fn couple_says_when_uncommitted_paths_were_not_judged() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    repo(root);
    let clean = run(root, &COUPLE);
    assert_eq!(clean.status.code(), Some(0));
    assert_eq!(text(&clean.stderr), "", "a clean tree draws no note");

    write(root, "src/a.rs", "pub fn a() { /* drift */ }\n");
    let dirty = run(root, &COUPLE);
    assert_eq!(dirty.status.code(), Some(0), "the verdict does not move");
    assert_eq!(dirty.stdout, clean.stdout, "nor does stdout");
    let note = text(&dirty.stderr);
    assert!(
        note.contains("1 uncommitted path(s) were not judged")
            && note.contains("--include-uncommitted"),
        "{note}"
    );

    // Staged is still uncommitted.
    git(root, &["add", "-A"]);
    assert_eq!(text(&run(root, &COUPLE).stderr), note);
}

/// 3.1: no note when the paths were judged, when the question was not about
/// this checkout, or in the JSON form.
#[test]
fn couple_stays_quiet_when_the_note_would_be_wrong() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    repo(root);
    git(root, &["switch", "-q", "-c", "feature"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "later"]);
    write(root, "src/a.rs", "pub fn a() { /* drift */ }\n");
    let quiet = |args: &[&str]| {
        let out = run(root, args);
        let err = text(&out.stderr);
        assert!(!err.contains("were not judged"), "{args:?}: {err}");
    };
    quiet(&[
        "couple",
        "--base",
        "main",
        "--head",
        "HEAD",
        "--include-uncommitted",
    ]);
    quiet(&["couple", "--base", "main", "--head", "main"]);
    quiet(&["couple", "--base", "main", "--head", "HEAD", "--json"]);
    write(root, "paths.txt", "src/a.rs\n");
    quiet(&["couple", "--paths-from", "paths.txt"]);
}

/// 3.2: the line names the file that moved and how, in both `check` forms.
#[test]
fn a_stale_inputs_record_names_the_file_that_moved() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    repo(root);
    write(root, "AGENTS.md", "# agents, edited\n");
    fs::remove_file(root.join("rules/one.md")).unwrap();
    // Never added to git: `check` reads the working tree, so it counts.
    write(root, "rules/two.md", "# two\n");

    let out = run(root, &["check"]);
    assert_eq!(out.status.code(), Some(1));
    let all = text(&out.stdout) + &text(&out.stderr);
    let line = "modified inputs.json (AGENTS.md changed, rules/one.md removed, rules/two.md added)";
    assert!(all.contains(line), "{all}");
    assert!(
        all.contains("1 stale shard(s)"),
        "one record, one line: {all}"
    );
    let json = run(root, &["check", "--json"]);
    assert!(text(&json.stdout).contains(line), "{}", text(&json.stdout));
}

/// 3.2: a long list is cut and says so, and a record whose entries all agree
/// keeps the bare line.
#[test]
fn the_moved_list_is_capped_and_empty_when_no_entry_moved() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    repo(root);
    for i in 10..23 {
        write(root, &format!("rules/r{i}.md"), "# r\n");
    }
    let out = run(root, &["check"]);
    let all = text(&out.stdout) + &text(&out.stderr);
    assert!(all.contains("rules/r19.md added, and 3 more)"), "{all}");
    for i in 10..23 {
        fs::remove_file(root.join(format!("rules/r{i}.md"))).unwrap();
    }

    let record = root.join(".derived/codebase-index/inputs.json");
    let committed = fs::read_to_string(&record).unwrap();
    fs::write(
        &record,
        committed.replacen("  \"inputs\"", " \"inputs\"", 1),
    )
    .unwrap();
    let out = run(root, &["check"]);
    assert_eq!(out.status.code(), Some(1), "the bytes still decide");
    let all = text(&out.stdout) + &text(&out.stderr);
    assert!(all.contains("modified inputs.json\n"), "{all}");
}
