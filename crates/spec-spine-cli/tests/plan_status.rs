// Spec: specs/240-a-draft-is-marked-in-the-plan/spec.md
//! `registry plan` in its text form marks a ready spec nobody has approved
//! (spec 240).

use std::fs;
use std::path::Path;
use std::process::Command;

fn run(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn corpus(specs: &[(&str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for (id, status) in specs {
        let dir = tmp.path().join("specs").join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("spec.md"),
            format!(
                "---\nid: \"{id}\"\ntitle: \"Title {id}\"\nstatus: {status}\n\
                 created: \"2026-12-25\"\nimplementation: pending\nsummary: \"s\"\n---\n# {id}\n"
            ),
        )
        .unwrap();
    }
    run(tmp.path(), &["compile"]);
    tmp
}

/// 3.1: the draft is marked, the approved spec's line is what it was.
#[test]
fn the_list_marks_a_draft_and_leaves_an_approved_line_alone() {
    let tmp = corpus(&[("001-a", "approved"), ("002-b", "draft")]);
    let text = run(tmp.path(), &["registry", "plan"]);
    assert!(text.contains("ready (2):\n"), "{text}");
    assert!(text.contains("  001-a  Title 001-a\n"), "{text}");
    assert!(
        text.contains("  002-b  Title 002-b (draft: not approved)\n"),
        "{text}"
    );
}

/// 3.1: the pick is the same spec it was, and says when it is a draft.
#[test]
fn the_next_pick_says_when_it_is_a_draft() {
    let tmp = corpus(&[("001-a", "draft"), ("002-b", "approved")]);
    assert_eq!(
        run(tmp.path(), &["registry", "plan", "--next"]),
        "001-a  Title 001-a (draft: not approved)\n"
    );
    let tmp = corpus(&[("001-a", "approved"), ("002-b", "draft")]);
    assert_eq!(
        run(tmp.path(), &["registry", "plan", "--next"]),
        "001-a  Title 001-a\n"
    );
}

/// 3.2: the document carries the status already, and no new member.
#[test]
fn the_json_form_is_unchanged() {
    let tmp = corpus(&[("001-a", "draft")]);
    let doc: serde_json::Value =
        serde_json::from_str(&run(tmp.path(), &["registry", "plan", "--json"])).unwrap();
    assert_eq!(
        doc["ready"],
        serde_json::json!([{ "id": "001-a", "status": "draft", "title": "Title 001-a" }])
    );
}
