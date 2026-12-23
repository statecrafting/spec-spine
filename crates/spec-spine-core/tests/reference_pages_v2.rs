//! Spec 230: a reference page reads as a page.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use spec_spine_core::shard::{self, BY_PACKAGE_DIR, BY_SPEC_DIR};
use spec_spine_core::{
    reference_check, reference_generate, reference_model, render_reference_page,
};
use spec_spine_types::{
    Config, OwningEdge, ReferencePage, ReferenceRequest, ReferenceUnit, UnitResolution,
};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn spec(root: &Path, id: &str, extra: &str) {
    write(
        root,
        &format!("specs/{id}/spec.md"),
        &format!(
            "---\nid: \"{id}\"\ntitle: \"Title of {id}\"\nstatus: approved\n\
             created: \"2026-12-22\"\nimplementation: complete\n\
             summary: \"What {id} says.\"\n{extra}---\n# {id}\n"
        ),
    );
}

fn commit_ledger(root: &Path) {
    let cfg = Config::default();
    let compiled = spec_spine_core::compile(&cfg, root).unwrap();
    assert!(
        compiled.validation_passed,
        "{:?}",
        compiled.registry.validation
    );
    shard::sync_dir(
        &spec_spine_core::registry_dir(&cfg, root).join(BY_SPEC_DIR),
        &spec_spine_core::registry_shard_files(&compiled.shards).unwrap(),
    )
    .unwrap();
    let outcome = spec_spine_core::index(&cfg, root).unwrap();
    let dir = spec_spine_core::index_dir(&cfg, root);
    let (by_spec, by_package) = spec_spine_core::index_shard_files(&outcome.shards).unwrap();
    shard::sync_dir(&dir.join(BY_SPEC_DIR), &by_spec).unwrap();
    shard::sync_dir(&dir.join(BY_PACKAGE_DIR), &by_package).unwrap();
    let (name, inputs) = spec_spine_core::index_inputs_file(&outcome.shards).unwrap();
    fs::write(dir.join(name), inputs).unwrap();
}

/// 001 owns a file, a directory whose name needs encoding, and a planned file;
/// 002 extends and amends it.
fn corpus() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "docs/one.md", "# One\n");
    write(root, "docs/a (b)/two.md", "# Two\n");
    spec(
        root,
        "001-alpha",
        "establishes:\n  - \"docs/one.md\"\n  - { kind: directory, path: \"docs/a (b)\" }\n  \
         - { kind: file, path: \"docs/later.md\", planned: true }\n",
    );
    spec(
        root,
        "002-beta",
        "amends: [\"001-alpha\"]\nextends:\n  \
         - { spec: \"001-alpha\", unit: \"docs/one.md\", nature: additive }\n",
    );
    commit_ledger(root);
    tmp
}

fn request(specs: &str) -> ReferenceRequest {
    serde_json::from_str(&format!(
        r#"{{"schemaVersion":"2.0.0","outputDir":"docs/reference","specs":{specs}}}"#
    ))
    .unwrap()
}

const ALL: &str = r#"{"select":"all"}"#;

fn generate(root: &Path, r: &ReferenceRequest) -> BTreeMap<String, String> {
    let export = reference_generate(&Config::default(), root, r).unwrap();
    for (path, text) in &export.pages {
        write(root, path, text);
    }
    export.pages.into_iter().collect()
}

fn model(root: &Path) -> ReferencePage {
    reference_model(&Config::default(), root, &request(ALL))
        .unwrap()
        .pages
        .remove(0)
}

const ALPHA: &str = "docs/reference/001-alpha.md";
const BETA: &str = "docs/reference/002-beta.md";

/// 3.1.
#[test]
fn a_page_opens_with_its_number_title_and_summary() {
    let tmp = corpus();
    let pages = generate(tmp.path(), &request(ALL));
    assert!(
        pages[ALPHA].starts_with(
            "<!-- spec-spine:begin generated id=\"header\" -->\n\
             # 001: Title of 001-alpha\n\n\
             `001-alpha`, from [`specs/001-alpha/spec.md`](../../specs/001-alpha/spec.md)\n\n\
             What 001-alpha says.\n\n\
             - Reference page schema: `2.0.0`\n"
        ),
        "{}",
        pages[ALPHA]
    );
    let mut page = model(tmp.path());
    page.header.id = "unnumbered".into();
    assert!(render_reference_page(&page).contains("\n# unnumbered: Title"));
}

/// 3.2: each unit kind in words, linked only when it is a resolved path.
#[test]
fn ownership_units_read_as_what_they_are() {
    let tmp = corpus();
    let pages = generate(tmp.path(), &request(ALL));
    let alpha = &pages[ALPHA];
    for row in [
        "| [`docs/one.md`](../../docs/one.md) (file) | no | `resolved` |",
        "| [`docs/a (b)/`](../../docs/a%20%28b%29/) (directory) | no | `resolved` |",
        "| `docs/later.md` (file) | yes |",
    ] {
        assert!(alpha.contains(row), "{row}\n{alpha}");
    }
    assert!(!alpha.contains("{\"kind\""), "no unit is shown as JSON");

    let mut page = model(tmp.path());
    page.ownership.units = [
        r#"{"anchor":"a-b","file":"docs/one.md","kind":"section"}"#,
        r#"{"id":"demo::f","kind":"symbol"}"#,
        r#"{"id":"demo","kind":"crate"}"#,
        r#"{"id":"demo::m","kind":"module"}"#,
        r#"{"kind":"file","path":"docs/tree/"}"#,
    ]
    .map(|unit| ReferenceUnit {
        edge: OwningEdge::Establishes,
        target_spec: None,
        unit: unit.into(),
        planned: false,
        resolution: UnitResolution::Resolved,
    })
    .to_vec();
    let text = render_reference_page(&page);
    for shown in [
        "| `docs/one.md` (section `a-b`) |",
        "| `demo::f` (symbol) |",
        "| `demo` (crate) |",
        "| `demo::m` (module) |",
        "| [`docs/tree/`](../../docs/tree/) (directory) |",
    ] {
        assert!(text.contains(shown), "{shown}\n{text}");
    }
}

/// 3.3: every link a page writes opens something, and a spec outside the
/// export is named without one.
#[test]
fn links_open_and_an_unexported_spec_has_none() {
    let tmp = corpus();
    let root = tmp.path();
    let pages = generate(root, &request(ALL));
    assert!(pages[ALPHA].contains("| amended by | [`002-beta`](002-beta.md) |"));
    assert!(pages[BETA].contains("| amends | [`001-alpha`](001-alpha.md) |"));
    assert!(pages[BETA].contains("| `extends` | [`001-alpha`](001-alpha.md) |"));
    let mut links = 0;
    for text in pages.values() {
        for target in text
            .split("](")
            .skip(1)
            .map(|t| t.split(')').next().unwrap())
        {
            let plain = target
                .replace("%20", " ")
                .replace("%28", "(")
                .replace("%29", ")");
            assert!(
                root.join("docs/reference").join(&plain).exists(),
                "broken link {target}"
            );
            links += 1;
        }
    }
    assert!(links >= 9, "only {links} links");

    let alone = generate(root, &request(r#"{"ids":["002-beta"]}"#));
    assert!(alone[BETA].contains("| amends | `001-alpha` |"));
    assert!(!alone[BETA].contains("001-alpha.md)"));
}

/// 3.1: a summary that opens like a Markdown block stays a paragraph, and the
/// page still parses.
#[test]
fn a_summary_cannot_open_a_block() {
    let tmp = corpus();
    let mut page = model(tmp.path());
    for (summary, line) in [
        ("# loud", "\\# loud"),
        ("- item", "\\- item"),
        ("1. first", "1\\. first"),
        ("---", "\\---"),
        ("* * *", "\\* * *"),
        ("```rust", "\\```rust"),
        ("~~~", "\\~~~"),
        // Ordinary openings are left alone.
        ("`check` reads", "`check` reads"),
        ("*Now* it", "*Now* it"),
        ("2026 was", "2026 was"),
        ("#565 asked", "#565 asked"),
        ("", "None declared."),
    ] {
        page.header.summary = summary.into();
        let text = render_reference_page(&page);
        assert!(
            text.contains(&format!("\n\n{line}\n\n- Reference")),
            "{text}"
        );
    }

    let root = tmp.path();
    let path = root.join("specs/001-alpha/spec.md");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        text.replace("What 001-alpha says.", "```rust never closed"),
    )
    .unwrap();
    commit_ledger(root);
    generate(root, &request(ALL));
    let check = reference_check(&Config::default(), root, &request(ALL)).unwrap();
    assert!(check.findings.is_empty(), "{:?}", check.findings);
}

/// 3.4: a 1.x page's notes carry forward, and the check reports it until then.
#[test]
fn an_older_page_upgrades_with_its_notes() {
    let tmp = corpus();
    let root = tmp.path();
    let fresh = generate(root, &request(ALL));
    let head = fresh[ALPHA].find("\n# 001").unwrap();
    let end = fresh[ALPHA]
        .find("<!-- spec-spine:end generated id=\"header\"")
        .unwrap();
    let old = format!(
        "{}\n# `001-alpha` Title of 001-alpha\n\n- Path: `specs/001-alpha/spec.md`\n\
         - Summary: What 001-alpha says.\n- Reference page schema: `1.0.0`\n{}",
        &fresh[ALPHA][..head],
        &fresh[ALPHA][end..]
    )
    .replace(
        "<!-- spec-spine:begin authored id=\"notes\" -->\n",
        "<!-- spec-spine:begin authored id=\"notes\" -->\nKept by hand.\n",
    );
    write(root, ALPHA, &old);
    let check = reference_check(&Config::default(), root, &request(ALL)).unwrap();
    assert_eq!(check.findings.len(), 1, "{:?}", check.findings);
    let upgraded = generate(root, &request(ALL));
    assert!(upgraded[ALPHA].contains("\nKept by hand.\n"));
    assert!(upgraded[ALPHA].contains("# 001: Title of 001-alpha"));
    assert!(!upgraded[ALPHA].contains("1.0.0"));
}
