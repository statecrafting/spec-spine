// Spec: specs/003-conformance-lint/spec.md
//! The first five `L-` checks and the three tiers they are gated by (spec 003).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

/// `lint --json` with `flags`: the exit code and every `(code, severity,
/// message)` it reported.
fn lint(root: &Path, flags: &[&str]) -> (i32, Vec<(String, String, String)>) {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .args(["lint", "--json"])
        .args(flags)
        .output()
        .unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    let member = |v: &serde_json::Value, key: &str| v[key].as_str().unwrap().to_string();
    let found = doc["report"]
        .as_array()
        .unwrap_or_else(|| panic!("no report: {doc}"))
        .iter()
        .map(|v| {
            (
                member(v, "code"),
                member(v, "severity"),
                member(v, "message"),
            )
        })
        .collect();
    (out.status.code().unwrap(), found)
}

/// Write one spec. `keys` are further front matter lines, `body` all the
/// text below them.
fn spec(root: &Path, id: &str, keys: &str, body: &str) {
    let dir = root.join("specs").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
             summary: \"s\"\n{keys}---\n{body}"
        ),
    )
    .unwrap();
}

const CLAIM: &str = "establishes:\n  - \"src/a.rs\"\n";
const SECTION: &str = "# Title\n\n## 1. Purpose\n\nText.\n";

fn codes(found: &[(String, String, String)]) -> BTreeSet<(&str, &str)> {
    found
        .iter()
        .map(|(code, severity, _)| (code.as_str(), severity.as_str()))
        .collect()
}

/// `L-002` and `L-003` fire on a missing `domain` and `kind`, and only where
/// the project lists the allowed values.
#[test]
fn an_unclassified_spec_is_reported_where_the_taxonomy_is_on() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    spec(root, "001-a", CLAIM, SECTION);
    assert_eq!(lint(root, &[]), (0, vec![]));

    fs::write(
        root.join("spec-spine.toml"),
        "[domains]\nallowed = [\"core\"]\n\n[kind]\nallowed = [\"tooling\"]\n",
    )
    .unwrap();
    let (code, found) = lint(root, &[]);
    assert_eq!(code, 0);
    assert_eq!(
        codes(&found),
        BTreeSet::from([("L-002", "warning"), ("L-003", "warning")]),
        "{found:?}"
    );

    let classified = format!("domain: \"core\"\nkind: \"tooling\"\n{CLAIM}");
    spec(root, "001-a", &classified, SECTION);
    assert_eq!(lint(root, &[]), (0, vec![]));
}

/// `L-004` names the absent spec, whichever edge names it. A `references` item
/// is not among them: its grammar has a unit and a source, and no spec.
#[test]
fn an_edge_to_an_absent_spec_is_reported_for_every_edge() {
    let edges = [
        "extends:\n  - { spec: \"999-gone\", nature: additive }\n",
        "co_authority:\n  - { unit: \"src/a.rs\", with_specs: [\"999-gone\"] }\n",
        "constrains:\n  - { target_specs: [\"999-gone\"], note: \"n\" }\n",
        "refines:\n  - { aspect: \"a\", refines_specs: [\"999-gone\"] }\n",
        "supersedes: [\"999-gone\"]\n",
        "amends: [\"999-gone\"]\n",
    ];
    for edge in edges {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        spec(root, "001-a", &format!("{CLAIM}{edge}"), SECTION);
        let (code, found) = lint(root, &[]);
        assert_eq!(code, 0, "{edge}");
        let l004: Vec<_> = found.iter().filter(|(c, _, _)| c == "L-004").collect();
        assert_eq!(l004.len(), 1, "{edge}{found:?}");
        assert_eq!(l004[0].1, "warning", "{edge}");
        assert!(l004[0].2.contains("'999-gone'"), "{edge}{found:?}");
        assert_eq!(lint(root, &["--fail-on-warn"]).0, 1, "{edge}");

        spec(
            root,
            "999-gone",
            "establishes:\n  - \"src/b.rs\"\n",
            SECTION,
        );
        let (_, found) = lint(root, &[]);
        assert!(
            found.iter().all(|(c, _, _)| c != "L-004"),
            "{edge}{found:?}"
        );
    }
}

/// `L-005` reports a body with no heading, and is info: only `--fail-on-info` turns it into a failure.
#[test]
fn a_stub_fails_only_under_fail_on_info() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    spec(root, "001-a", CLAIM, "Text under no heading.\n");
    let (code, found) = lint(root, &[]);
    assert_eq!(code, 0);
    assert_eq!(codes(&found), BTreeSet::from([("L-005", "info")]));
    assert_eq!(lint(root, &["--fail-on-warn"]).0, 0);
    assert_eq!(lint(root, &["--fail-on-info"]).0, 1);
}

/// 3.1: an error fails with no flag at all, in either form.
#[test]
fn an_error_fails_without_a_flag() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("spec-spine.toml"),
        "[lint]\nrequire_ordinal_monotonic_depends_on = true\n",
    )
    .unwrap();
    spec(
        root,
        "001-a",
        &format!("depends_on: [\"002-b\"]\n{CLAIM}"),
        SECTION,
    );
    spec(root, "002-b", "establishes:\n  - \"src/b.rs\"\n", SECTION);
    let (code, found) = lint(root, &[]);
    assert_eq!(code, 1);
    assert_eq!(codes(&found), BTreeSet::from([("L-007", "error")]));

    let text = Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .arg("lint")
        .output()
        .unwrap();
    assert_eq!(text.status.code(), Some(1));
}
