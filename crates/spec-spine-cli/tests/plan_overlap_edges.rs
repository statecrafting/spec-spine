// Spec: specs/072-two-ready-specs-can-collide/spec.md
//! `registry plan` reads overlaps from every ownership-bearing edge
//! (spec 072 3.1, 3.2), and says what an absent one means (3.4).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn spine(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A spec, its lifecycle, and the rest of its front matter.
fn spec(root: &Path, id: &str, status: &str, implementation: &str, keys: &str) {
    write(
        root,
        &format!("specs/{id}/spec.md"),
        &format!(
            "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: {status}\nimplementation: {implementation}\n\
             created: \"2026-12-25\"\nsummary: \"s\"\n{keys}---\n# {id}\n"
        ),
    );
}

/// Two ready specs: `001-a` establishes `src/a.rs`, `002-b` declares `keys`.
fn plan(keys: &str, args: &[&str]) -> String {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    spec(root, "000-base", "approved", "complete", "");
    spec(
        root,
        "001-a",
        "approved",
        "pending",
        "establishes: [\"src/a.rs\"]\n",
    );
    spec(root, "002-b", "approved", "pending", keys);
    let out = spine(root, &["compile"]);
    assert!(
        out.status.success(),
        "{keys}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = spine(root, &[&["registry", "plan"][..], args].concat());
    assert!(
        out.status.success(),
        "{keys}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn an_overlap_is_found_through_every_owning_edge() {
    let overlaps = |keys: &str| -> Vec<serde_json::Value> {
        let doc: serde_json::Value = serde_json::from_str(&plan(keys, &["--json"])).unwrap();
        doc["overlaps"].as_array().cloned().unwrap_or_default()
    };
    for keys in [
        "establishes: [\"src/a.rs\"]\n",
        "establishes: [{ kind: section, file: \"src/a.rs\", anchor: \"x\" }]\n",
        "establishes: [{ kind: directory, path: \"src\" }]\n",
        "extends: [{ spec: \"000-base\", unit: \"src/a.rs\", nature: additive }]\n",
        "refines: [{ aspect: \"a\", refines_specs: [\"000-base\"], unit: \"src/a.rs\" }]\n",
        "supersedes: [{ spec: \"000-base\", scope: partial, unit: \"src/a.rs\" }]\n",
        "co_authority: [{ unit: \"src/a.rs\", with_specs: [\"000-base\"] }]\n",
        "constrains: [{ target_specs: [\"000-base\"], unit: \"src/a.rs\", note: \"n\" }]\n",
    ] {
        let found = overlaps(keys);
        assert_eq!(found.len(), 1, "{keys}: {found:?}");
        assert_eq!(
            found[0]["specs"],
            serde_json::json!(["001-a", "002-b"]),
            "{keys}"
        );
    }
    for keys in [
        "references: [{ unit: \"src/a.rs\", role: context }]\n",
        "establishes: [\"src/a.rs.bak\"]\n",
    ] {
        assert!(overlaps(keys).is_empty(), "{keys}");
    }
}

/// The count and its limit share a line, so nobody reads one without the other.
#[test]
fn the_count_and_its_caveat_are_on_one_line() {
    let text = plan("establishes: [\"src/a.rs\"]\n", &[]);
    assert!(
        text.lines()
            .any(|l| l.contains("1 pair(s)") && l.contains("not a safety verdict")),
        "{text}"
    );
}
