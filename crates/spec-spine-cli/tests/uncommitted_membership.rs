// Spec: specs/081-coupling-sees-the-change-being-committed/spec.md
//! `couple --include-uncommitted` over changes a textual diff has no header for
//! (spec 081 3.1), and over a file git does not track (3.2).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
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

fn spine(root: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_spec-spine"), root, args)
}

/// One commit in which `001-a` claims a script, a binary file and a directory.
fn committed() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("specs/001-a")).unwrap();
    fs::create_dir_all(root.join("src/dir")).unwrap();
    fs::write(root.join("src/run.sh"), "echo a\n").unwrap();
    fs::write(root.join("src/data.bin"), [0u8, 1, 2]).unwrap();
    fs::write(root.join("src/dir/kept.txt"), "kept\n").unwrap();
    fs::write(
        root.join("specs/001-a/spec.md"),
        "---\nid: \"001-a\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
         summary: \"s\"\nestablishes:\n  - \"src/run.sh\"\n  - \"src/data.bin\"\n  - \"src/dir/\"\n\
         ---\n# 001-a\n",
    )
    .unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "t"]);
    git(root, &["config", "user.email", "t@t"]);
    git(root, &["config", "commit.gpgsign", "false"]);
    git(root, &["config", "core.fileMode", "true"]);
    refresh(root);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "c"]);
    tmp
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

/// The exit code and the refused paths, with the working tree judged.
fn judged(root: &Path) -> (i32, Vec<String>) {
    refresh(root);
    let out = spine(
        root,
        &[
            "couple",
            "--base",
            "HEAD",
            "--head",
            "HEAD",
            "--include-uncommitted",
            "--json",
        ],
    );
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let paths = doc["report"]["violations"]
        .as_array()
        .unwrap_or_else(|| panic!("{doc}"))
        .iter()
        .map(|v| v["path"].as_str().unwrap().to_string())
        .collect();
    (out.status.code().unwrap(), paths)
}

/// Each change staged and unstaged: git prints no `+++` header for either kind,
/// so only the name list carries it.
#[test]
fn an_uncommitted_mode_or_binary_change_is_judged() {
    for staged in [false, true] {
        let tmp = committed();
        let root = tmp.path();
        fs::set_permissions(root.join("src/run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
        if staged {
            git(root, &["add", "src/run.sh"]);
        }
        assert_eq!(
            judged(root),
            (1, vec!["src/run.sh".to_string()]),
            "{staged}"
        );

        let tmp = committed();
        let root = tmp.path();
        fs::write(root.join("src/data.bin"), [0u8, 1, 3]).unwrap();
        if staged {
            git(root, &["add", "src/data.bin"]);
        }
        assert_eq!(
            judged(root),
            (1, vec!["src/data.bin".to_string()]),
            "{staged}"
        );
    }
}

/// A new file is judged from the moment it is staged, and not before.
#[test]
fn a_new_file_is_judged_once_it_is_staged() {
    let tmp = committed();
    let root = tmp.path();
    fs::write(root.join("src/dir/new.txt"), "new\n").unwrap();
    assert_eq!(judged(root), (0, vec![]));
    git(root, &["add", "src/dir/new.txt"]);
    assert_eq!(judged(root), (1, vec!["src/dir/new.txt".to_string()]));
}
