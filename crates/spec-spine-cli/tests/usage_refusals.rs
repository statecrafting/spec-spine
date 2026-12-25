// Spec: specs/132-one-exit-contract-for-the-family/spec.md
//! Every argument combination spec 132 3.2 lists as usage exits 3.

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

fn spine(root: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_spec-spine"), root, args)
}

fn ok(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Two commits of a compiled, indexed and attested corpus of one spec.
fn repository() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("specs/001-a")).unwrap();
    fs::write(
        root.join("specs/001-a/spec.md"),
        "---\nid: \"001-a\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
         summary: \"s\"\n---\n# 001-a\n",
    )
    .unwrap();
    for args in [&["compile"][..], &["index"], &["attest"]] {
        ok(&spine(root, args), args[0]);
    }
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@t"],
        &["config", "commit.gpgsign", "false"],
        &["add", "-A"],
        &["commit", "-q", "-m", "one"],
        &["commit", "-q", "--allow-empty", "-m", "two"],
    ] {
        ok(&run("git", root, args), args[0]);
    }
    tmp
}

/// Each entry is refused for its combination: the message names the flag, so an
/// exit 3 for some other reason does not pass.
#[test]
fn a_rejected_argument_combination_is_usage() {
    let tmp = repository();
    let root = tmp.path();
    for (args, named) in [
        (&["compile", "--json"][..], "--check"),
        (&["compile", "--spec", "001-a", "--check"], "--check"),
        (&["attest", "--snapshot", "--spec", "001-a"], "--spec"),
        (
            &["attest", "--snapshot", "--with-coupling"],
            "--with-coupling",
        ),
        (&["attest", "--with-coupling", "--spec", "001-a"], "--spec"),
        (&["attest", "--sign"], "--key"),
        (&["verify-attestation"], "--recompute"),
        (
            &[
                "verify-attestation",
                "--recompute",
                "--snapshot",
                "--spec",
                "001-a",
            ],
            "--snapshot",
        ),
        (&["verify-attestation", "--signature"], "--public-key"),
        (
            &[
                "couple",
                "--include-uncommitted",
                "--paths-from",
                "paths.txt",
            ],
            "--paths-from",
        ),
        (
            &[
                "couple",
                "--base",
                "HEAD~1",
                "--head",
                "HEAD~1",
                "--include-uncommitted",
            ],
            "--head",
        ),
    ] {
        let out = spine(root, args);
        let text = [out.stdout, out.stderr].concat();
        let text = String::from_utf8_lossy(&text);
        assert_eq!(out.status.code(), Some(3), "{args:?}: {text}");
        assert!(text.contains(named), "{args:?}: {text}");
    }
}
