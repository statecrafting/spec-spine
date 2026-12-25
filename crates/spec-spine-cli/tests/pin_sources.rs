// Spec: specs/217-acceptance-that-names-a-pin-is-reported/spec.md
//! Where `L-019` reads a pin from, and what it removes from it (spec 217 3.1).

use std::fs;
use std::path::Path;

/// The messages of the `L-019` findings under `config`, over one spec whose
/// acceptance states 0.32.0 as a literal.
fn l019(root: &Path, config: &str) -> Vec<String> {
    let dir = root.join("specs/001-a");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("spec.md"),
        "---\nid: \"001-a\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
         summary: \"s\"\n---\n# 001-a\n\n## Verification\n\n```verify:cli\necho 0.32.0\n```\n",
    )
    .unwrap();
    let config = spec_spine_core::load_config_json(config).unwrap();
    let found = spec_spine_core::lint_json(&config, root.to_str().unwrap()).unwrap();
    let found: serde_json::Value = serde_json::from_str(&found).unwrap();
    found
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["code"] == "L-019")
        .map(|v| v["message"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn one_leading_comparator_is_removed_from_the_engine_pin() {
    let tmp = tempfile::tempdir().unwrap();
    for comparator in ["", "=", "^", "~", ">=", "<=", ">", "<", ">= "] {
        let config = format!("[meta]\nrequired_version = \"{comparator}0.32.0\"\n");
        let found = l019(tmp.path(), &config);
        assert_eq!(found.len(), 1, "{comparator:?}: {found:?}");
        assert!(
            found[0].contains("the engine pin ('0.32.0')"),
            "{comparator:?}: {found:?}"
        );
    }
}

/// The package version comes from `package.version` when there is no workspace
/// one. Sources that agree are one pin, named for the first in the table.
#[test]
fn sources_that_agree_are_one_pin_named_for_the_first() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let engine = "[meta]\nrequired_version = \"0.32.0\"\n";
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"p\"\nversion = \"0.32.0\"\n",
    )
    .unwrap();
    let named = |config: &str, name: &str| {
        let found = l019(root, config);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert!(found[0].contains(name), "{name}: {found:?}");
    };
    named("", "the package version ('0.32.0')");
    named(engine, "the engine pin ('0.32.0')");
    fs::write(
        root.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"0.32.0\"\n",
    )
    .unwrap();
    named(engine, "the toolchain channel ('0.32.0')");
}
