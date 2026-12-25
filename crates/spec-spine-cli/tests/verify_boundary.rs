// Spec: specs/043-verify-declared-acceptance/spec.md
//! What `verify` hands to the commands it runs, and what it makes of one that
//! ends without an exit code (spec 043).
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn verify(root: &Path, command: &str, stack: Option<&str>) -> Output {
    let dir = root.join("specs/001-a");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: \"001-a\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
             summary: \"s\"\n---\n# 001-a\n\n## Verification\n\n```verify:cli\n{command}\n```\n"
        ),
    )
    .unwrap();
    let mut verify = Command::new(env!("CARGO_BIN_EXE_spec-spine"));
    verify
        .current_dir(root)
        .args(["verify", "001-a", "--json"])
        .env_remove("SPEC_SPINE_VERIFY_STACK");
    if let Some(stack) = stack {
        verify.env("SPEC_SPINE_VERIFY_STACK", stack);
    }
    verify.output().unwrap()
}

/// 3.7: a command sees every id in progress, the inherited ones included. With
/// its own id alone, two specs that verify each other would never stop. The
/// block only writes the variable down, so a break here starts no recursion.
#[test]
fn a_command_inherits_every_id_in_progress() {
    let tmp = tempfile::tempdir().unwrap();
    let write = "printf %s \"$SPEC_SPINE_VERIFY_STACK\" > stack.txt";
    for (inherited, seen) in [
        (None, "001-a"),
        (Some("002-b"), "002-b,001-a"),
        (Some("003-c,002-b"), "003-c,002-b,001-a"),
    ] {
        let out = verify(tmp.path(), write, inherited);
        assert_eq!(out.status.code(), Some(0), "{inherited:?}");
        let stack = fs::read_to_string(tmp.path().join("stack.txt")).unwrap();
        assert_eq!(stack, seen, "{inherited:?}");
    }
}

/// 3.7: an id anywhere in the inherited stack is refused before a command runs.
#[test]
fn an_id_already_in_progress_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let out = verify(tmp.path(), "touch ran.txt", Some("001-a,002-b"));
    assert_eq!(out.status.code(), Some(1));
    let doc = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(doc.contains("R-001"), "{doc}");
    assert!(!tmp.path().join("ran.txt").exists());
}

/// 3.3: a command that a signal ended has no exit code to report, and is a
/// failure all the same.
#[test]
fn a_command_ended_by_a_signal_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let out = verify(tmp.path(), "kill -9 $$", None);
    assert_eq!(out.status.code(), Some(1));
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["report"]["outcome"], "failed", "{doc}");
    let failure = doc["report"]["failure"].as_object().unwrap();
    assert!(
        failure
            .get("exitCode")
            .is_none_or(serde_json::Value::is_null),
        "{doc}"
    );
}
