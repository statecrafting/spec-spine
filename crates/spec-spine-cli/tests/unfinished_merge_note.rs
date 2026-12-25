// Spec: specs/241-a-stale-verdict-names-the-unfinished-merge/spec.md
//! A stale verdict over an unfinished merge says so and names the verb that
//! finishes it (spec 241).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const NOTE: &str = "derived file(s) are in an unfinished merge";

fn command(program: &str, root: &Path, args: &[&str]) -> Output {
    Command::new(program)
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn spine(root: &Path, args: &[&str]) -> Output {
    command(env!("CARGO_BIN_EXE_spec-spine"), root, args)
}

fn git(root: &Path, args: &[&str]) {
    let out = command("git", root, args);
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn commit(root: &Path, message: &str) {
    for verb in ["compile", "index"] {
        let out = spine(root, &[verb]);
        assert!(out.status.success(), "{verb}: {}", stderr(&out));
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", message]);
}

fn edit(root: &Path, from: &str, to: &str) {
    let path = root.join("specs/001-a/spec.md");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{text}");
    fs::write(&path, text.replacen(from, to, 1)).unwrap();
}

/// `feature` checked out, `main` diverged from it, both editing one spec far
/// enough apart that only its shards conflict.
fn diverged() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("specs/001-a")).unwrap();
    fs::write(root.join("spec-spine.toml"), "").unwrap();
    fs::write(root.join(".gitignore"), "build-meta.json\n").unwrap();
    fs::write(
        root.join("specs/001-a/spec.md"),
        "---\nid: \"001-a\"\ntitle: \"a\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
         summary: \"s\"\n---\n\n# a\n\nfirst\n\n1\n\n2\n\n3\n\n4\n\nlast\n",
    )
    .unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "t"),
        ("user.email", "t@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.hooksPath", "/dev/null"),
    ] {
        git(root, &["config", key, value]);
    }
    commit(root, "base");
    git(root, &["checkout", "-qb", "feature"]);
    edit(root, "last\n", "last, on feature\n");
    commit(root, "feature");
    git(root, &["checkout", "-q", "main"]);
    edit(root, "first\n", "first, on main\n");
    commit(root, "main");
    git(root, &["checkout", "-q", "feature"]);
    tmp
}

const READS: [&[&str]; 3] = [&["check"], &["compile", "--check"], &["index", "check"]];

/// 3.1: each freshness read names the cause and the remedy, and running the
/// remedy it names ends both the staleness and the note.
#[test]
fn a_stopped_rebase_is_named_until_it_is_resolved() {
    let tmp = diverged();
    let root = tmp.path();
    assert!(!command("git", root, &["rebase", "main"]).status.success());
    for args in READS {
        let out = spine(root, args);
        let err = stderr(&out);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {err}");
        assert_eq!(err.matches(NOTE).count(), 1, "{args:?}: {err}");
        assert!(
            err.contains("`spec-spine resolve-derived`"),
            "{args:?}: {err}"
        );
    }
    let out = spine(root, &["resolve-derived"]);
    assert!(out.status.success(), "{}", stderr(&out));
    for args in READS {
        let out = spine(root, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr(&out));
        assert!(!stderr(&out).contains(NOTE), "{args:?}");
    }
}

/// 3.1: ordinary staleness draws no note, and neither does the JSON form.
#[test]
fn no_note_without_an_unfinished_merge_or_in_the_json_form() {
    let tmp = diverged();
    let root = tmp.path();
    edit(root, "last, on feature\n", "edited\n");
    for args in READS {
        let out = spine(root, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {}", stderr(&out));
        assert!(!stderr(&out).contains(NOTE), "{args:?}");
    }
    git(root, &["checkout", "-q", "."]);
    assert!(!command("git", root, &["rebase", "main"]).status.success());
    for args in READS {
        let json: Vec<&str> = args.iter().copied().chain(["--json"]).collect();
        let out = spine(root, &json);
        assert_eq!(out.status.code(), Some(1), "{json:?}");
        assert_eq!(stderr(&out), "", "{json:?}");
    }
}

/// 3.1: with no git repository the verdict stands and there is no note.
#[test]
fn a_tree_without_git_is_judged_without_a_note() {
    let tmp = diverged();
    let root = tmp.path();
    fs::remove_dir_all(root.join(".git")).unwrap();
    edit(root, "last, on feature\n", "edited\n");
    for args in READS {
        let out = spine(root, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {}", stderr(&out));
        assert!(!stderr(&out).contains(NOTE), "{args:?}");
    }
}
