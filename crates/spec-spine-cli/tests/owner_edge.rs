// Spec: specs/255-an-owner-record-names-its-edge/spec.md
//! Spec 255: `index owner --json` names the edge behind each record, through
//! the shipped binary.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn run(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .arg("--repo")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {text}{err}");
    text
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// One spec for each way to own `crate-a/src/lib.rs`, and the specs that own
/// `001`'s document by amending it.
fn corpus() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"crate-a\"]\n");
    write(
        root,
        "crate-a/Cargo.toml",
        "[package]\nname = \"crate-a\"\nversion = \"0.1.0\"\n\
         [package.metadata.spec-spine]\nspec = \"002-floor\"\n",
    );
    write(
        root,
        "crate-a/src/lib.rs",
        "// Spec: specs/003-header/spec.md\npub fn a() {}\n",
    );
    let lib = "\"crate-a/src/lib.rs\"";
    let doc = "\"specs/001-unit/spec.md\"";
    let specs = [
        ("001-unit", format!("establishes:\n  - {lib}\n  - {doc}\n")),
        ("002-floor", String::new()),
        ("003-header", String::new()),
        (
            "004-extends",
            format!("extends:\n  - {{ spec: \"001-unit\", unit: {lib}, nature: additive }}\n"),
        ),
        (
            "005-refines",
            format!("refines:\n  - {{ aspect: \"x\", unit: {lib} }}\n"),
        ),
        (
            "006-co",
            format!("co_authority:\n  - {{ unit: {lib}, with_specs: [\"001-unit\"] }}\n"),
        ),
        (
            "007-constrains",
            format!("constrains:\n  - {{ unit: {lib}, kind: \"reserved\" }}\n"),
        ),
        (
            "008-partial",
            format!(
                "supersedes:\n  - {{ spec: \"001-unit\", scope: partial, unit: {lib}, rationale: \"r\" }}\n"
            ),
        ),
        // Two steps after 004: it inherits a unit that 004 extended.
        ("009-next", "supersedes: [\"004-extends\"]\n".to_string()),
        ("010-last", "supersedes: [\"009-next\"]\n".to_string()),
        // Supersedes a spec that has nothing to do with 001's document.
        ("011-other", String::new()),
        (
            "012-amends",
            "supersedes: [\"011-other\"]\namends: [\"001-unit\"]\n".to_string(),
        ),
        ("013-record", String::new()),
        // One spec, two claims on one path.
        (
            "014-both",
            format!(
                "establishes:\n  - \"crate-a/src/\"\nextends:\n  - {{ spec: \"001-unit\", unit: {lib}, nature: additive }}\n"
            ),
        ),
    ];
    for (id, edges) in &specs {
        write(
            root,
            &format!("specs/{id}/spec.md"),
            &format!(
                "---\nid: \"{id}\"\ntitle: \"T\"\nstatus: draft\ncreated: \"2026-12-30\"\n\
                 summary: \"s\"\n{edges}---\n# {id}\n"
            ),
        );
    }
    run(root, &["compile"]);
    run(root, &["index"]);
    tmp
}

/// `(spec, kind, edge)` for each record, with `-` for an absent edge.
fn edges(root: &Path, path: &str) -> Vec<(String, String, String)> {
    let doc: Value = serde_json::from_str(&run(root, &["index", "owner", path, "--json"])).unwrap();
    let text = |v: &Value| v.as_str().unwrap().to_string();
    doc["owners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            assert!(o.get("edge").is_none_or(Value::is_string), "{o}");
            let edge = o.get("edge").map_or("-".to_string(), text);
            (text(&o["specId"]), text(&o["kind"]), edge)
        })
        .collect()
}

fn expect(rows: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    rows.iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect()
}

/// §3.1: every record names its own edge, and only a direct `extends` is
/// `extends`. `008` took this unit over from `001`, which is not an owner.
#[test]
fn each_way_of_owning_a_file_names_its_edge() {
    let tmp = corpus();
    assert_eq!(
        edges(tmp.path(), "crate-a/src/lib.rs"),
        expect(&[
            ("002-floor", "floor", "establishes"),
            ("003-header", "header", "establishes"),
            ("004-extends", "unit", "extends"),
            ("005-refines", "unit", "refines"),
            ("006-co", "unit", "co_authority"),
            ("007-constrains", "unit", "constrains"),
            ("008-partial", "unit", "supersedes"),
            ("009-next", "inherited", "supersedes"),
            ("010-last", "inherited", "supersedes"),
            ("014-both", "unit", "establishes"),
            ("014-both", "unit", "extends"),
        ])
    );
}

/// §3.1: an owner of a spec's document by amendment. `012` also supersedes a
/// spec that owns nothing here, and that is not why it is an owner (D-4).
#[test]
fn an_owner_by_amendment_is_amends() {
    let tmp = corpus();
    let path = "specs/001-unit/spec.md";
    assert_eq!(
        edges(tmp.path(), path),
        expect(&[
            ("001-unit", "unit", "establishes"),
            ("012-amends", "inherited", "amends"),
        ])
    );
    let text = run(tmp.path(), &["index", "owner", path]);
    assert!(text.contains("amends 001-unit"), "{text}");
    assert!(!text.contains("supersedes 011-other"), "{text}");
}

/// §3.1: the spec that a document names as its amendment record is `amends`
/// too, and an owner with no relation to name has no edge. The corpus above
/// gives neither case, so the library is asked about an index that does.
#[test]
fn an_amendment_record_is_amends_and_an_unknown_relation_is_absent() {
    let tmp = corpus();
    let config = spec_spine_types::Config::default();
    let registry = spec_spine_core::compile(&config, tmp.path())
        .unwrap()
        .registry;
    let mut index = spec_spine_core::index(&config, tmp.path()).unwrap().index;
    let at = |index: &spec_spine_core::CodebaseIndex, id: &str| {
        index
            .traceability
            .mappings
            .iter()
            .position(|m| m.spec_id == id)
            .unwrap()
    };
    let first = at(&index, "001-unit");
    index.traceability.mappings[first].amendment_record = Some("013-record".to_string());
    // An implementing path with no claim behind it: the gate counts the spec.
    let mut path = index.traceability.mappings[first].implementing_paths[0].clone();
    path.path = "specs/001-unit/spec.md".to_string();
    path.source = spec_spine_types::TraceSource::SpecEdge;
    let other = at(&index, "011-other");
    index.traceability.mappings[other]
        .implementing_paths
        .push(path);

    let report = spec_spine_core::owner_with(&config, &registry, &index, "specs/001-unit/spec.md");
    let of = |id: &str| report.owners.iter().find(|o| o.spec_id == id).unwrap();
    assert_eq!(of("013-record").edge.as_deref(), Some("amends"));
    assert_eq!(of("013-record").claim, "amendment record of 001-unit");
    assert_eq!(of("011-other").edge, None);
    assert_eq!(of("011-other").claim, "inherited");
    let json = serde_json::to_value(of("011-other")).unwrap();
    assert!(json.get("edge").is_none(), "absent, not null: {json}");
}

/// §3.2: the text form does not show the member, and still ends a unit's claim
/// with its edge.
#[test]
fn the_text_form_is_unchanged() {
    let tmp = corpus();
    let text = run(tmp.path(), &["index", "owner", "crate-a/src/lib.rs"]);
    let line = text.lines().find(|l| l.contains("004-extends")).unwrap();
    assert!(line.ends_with("crate-a/src/lib.rs (extends)"), "{line}");
    assert!(!text.contains("edge"), "{text}");
}
