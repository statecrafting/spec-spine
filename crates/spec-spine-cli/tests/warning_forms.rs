// Spec: specs/064-compile-warnings-reach-the-gate/spec.md
//! `--fail-on-warn` on every form of `compile` (spec 064 3.2).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

/// The exit code of `compile` with `args`.
fn compile(root: &Path, args: &[&str]) -> i32 {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .arg("compile")
        .args(args)
        .output()
        .unwrap()
        .status
        .code()
        .unwrap()
}

fn spec(root: &Path, id: &str, keys: &str) {
    let dir = root.join("specs").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
             summary: \"s\"\n{keys}---\n# {id}\n"
        ),
    )
    .unwrap();
}

/// Every form reports the warning through its exit code when asked to, and only
/// then. The warning is a `depends_on` that names no spec.
#[test]
fn every_form_fails_on_a_warning_only_with_the_flag() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    spec(root, "001-a", "");
    spec(root, "002-b", "depends_on: [\"999-gone\"]\n");
    assert_eq!(compile(root, &[]), 0);
    for form in [
        &[][..],
        &["--check"],
        &["--check", "--json"],
        &["--spec", "002-b"],
    ] {
        assert_eq!(compile(root, form), 0, "{form:?}");
        let strict = [form, &["--fail-on-warn"]].concat();
        assert_eq!(compile(root, &strict), 1, "{strict:?}");
    }

    spec(root, "002-b", "depends_on: [\"001-a\"]\n");
    assert_eq!(compile(root, &[]), 0);
    for form in [
        &[][..],
        &["--check"],
        &["--check", "--json"],
        &["--spec", "002-b"],
    ] {
        let strict = [form, &["--fail-on-warn"]].concat();
        assert_eq!(compile(root, &strict), 0, "{strict:?}");
    }
}

fn shards(root: &Path) -> BTreeMap<String, String> {
    fs::read_dir(root.join(".derived/spec-registry/by-spec"))
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            (name, fs::read_to_string(entry.path()).unwrap())
        })
        .collect()
}

/// The refused writing run writes what the passing one writes. `--spec` writes
/// nothing (spec 049 3.1), refused or not.
#[test]
fn the_flag_changes_no_written_byte() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    spec(root, "001-a", "");
    spec(root, "002-b", "depends_on: [\"999-gone\"]\n");
    let shard = root.join(".derived/spec-registry/by-spec/002-b.json");

    assert_eq!(compile(root, &[]), 0);
    let plain = shards(root);
    assert!(plain.contains_key("002-b.json"), "{:?}", plain.keys());
    fs::remove_file(&shard).unwrap();
    assert_eq!(compile(root, &["--fail-on-warn"]), 1);
    assert_eq!(shards(root), plain);

    fs::remove_file(&shard).unwrap();
    for form in [
        &["--spec", "002-b"][..],
        &["--spec", "002-b", "--fail-on-warn"],
    ] {
        compile(root, form);
        assert!(!shard.exists(), "{form:?}");
    }
}
