//! Spec 227: a reference export has an index page.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use spec_spine_core::shard::{self, BY_PACKAGE_DIR, BY_SPEC_DIR};
use spec_spine_core::{
    reference_check, reference_generate, reference_model, reference_model_document,
};
use spec_spine_types::{
    Config, Error, REFERENCE_PAGE_SCHEMA, REFERENCE_PAGE_SCHEMA_VERSION,
    REFERENCE_SPEC_PAGE_VERSION, ReferenceFindingKind, ReferenceRequest,
};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/reference");
const INDEX: &str = "docs/reference/README.md";

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        let kind = e.file_type().unwrap();
        assert!(
            !kind.is_symlink(),
            "fixture entry {} is a symbolic link",
            e.path().display()
        );
        if kind.is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// Commit the registry and index shards as `compile` and `index` write them.
fn commit_ledger(root: &Path) {
    let cfg = Config::default();
    let compiled = spec_spine_core::compile(&cfg, root).unwrap();
    assert!(
        compiled.validation_passed,
        "{:?}",
        compiled.registry.validation
    );
    let dir = spec_spine_core::registry_dir(&cfg, root).join(BY_SPEC_DIR);
    shard::sync_dir(
        &dir,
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

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.insert(p.clone(), fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn corpus() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&Path::new(FIXTURE).join("corpus"), tmp.path());
    write(
        tmp.path(),
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    commit_ledger(tmp.path());
    tmp
}

fn request(index: Option<&str>) -> ReferenceRequest {
    let mut r: ReferenceRequest = serde_json::from_str(
        r#"{"schemaVersion":"1.0.0","outputDir":"docs/reference","specs":{"select":"all"}}"#,
    )
    .unwrap();
    r.index = index.map(str::to_string);
    r
}

fn generate(root: &Path, r: &ReferenceRequest) -> Result<Vec<(String, String)>, Error> {
    reference_generate(&Config::default(), root, r).map(|e| e.pages)
}

fn commit(root: &Path, r: &ReferenceRequest) {
    for (path, text) in generate(root, r).unwrap() {
        write(root, &path, &text);
    }
}

fn findings(root: &Path, r: &ReferenceRequest) -> Vec<(ReferenceFindingKind, String, Vec<String>)> {
    reference_check(&Config::default(), root, r)
        .unwrap()
        .findings
        .into_iter()
        .map(|f| (f.kind, f.path.unwrap_or_default(), f.regions))
        .collect()
}

#[test]
fn the_index_lists_every_exported_spec_with_a_link_to_its_page() {
    let tmp = corpus();
    let pages = generate(tmp.path(), &request(Some("README.md"))).unwrap();
    let (path, text) = pages.last().unwrap();
    assert_eq!(path, INDEX, "the index follows every spec page");
    assert!(
        text.starts_with(
            "<!-- spec-spine:begin authored id=\"intro\" -->\n\
             <!-- spec-spine:end authored id=\"intro\" -->\n\n\
             <!-- spec-spine:begin generated id=\"specs\" -->\n## Specs\n\n\
             | Spec | Title | Status | Implementation | Summary |\n"
        ),
        "{text}"
    );
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("| [")).collect();
    assert_eq!(rows.len(), pages.len() - 1);
    for ((page, _), row) in pages.iter().zip(&rows) {
        let id = page
            .strip_prefix("docs/reference/")
            .and_then(|p| p.strip_suffix(".md"))
            .unwrap();
        assert!(row.starts_with(&format!("| [`{id}`]({id}.md) | ")), "{row}");
    }
    // One row whole, against the registry record it restates.
    let model =
        reference_model(&Config::default(), tmp.path(), &request(Some("README.md"))).unwrap();
    let index = model.index.expect("the model carries the index");
    assert_eq!(index.rows.len(), rows.len());
    let retired = rows.iter().find(|r| r.contains("005-epsilon")).unwrap();
    assert!(retired.contains("| `retired` |"), "{retired}");
    assert!(text.ends_with("<!-- spec-spine:end generated id=\"specs\" -->\n"));
}

#[test]
fn an_index_leaves_every_spec_page_and_an_indexless_export_unchanged() {
    let tmp = corpus();
    let without = generate(tmp.path(), &request(None)).unwrap();
    let mut with = generate(tmp.path(), &request(Some("README.md"))).unwrap();
    with.pop();
    assert_eq!(with, without);

    // 3.5: the axis moved; the version a page's bytes state did not.
    assert_ne!(REFERENCE_PAGE_SCHEMA_VERSION, REFERENCE_SPEC_PAGE_VERSION);
    let stamp = format!("- Reference page schema: `{REFERENCE_SPEC_PAGE_VERSION}`\n");
    assert!(without.iter().all(|(_, t)| t.contains(&stamp)));

    let doc = |r| {
        let m = reference_model(&Config::default(), tmp.path(), &r).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&reference_model_document(&m).unwrap()).unwrap();
        v
    };
    let schema: serde_json::Value = serde_json::from_str(REFERENCE_PAGE_SCHEMA).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let plain = doc(request(None));
    assert!(plain.get("index").is_none(), "absent, not null");
    assert!(validator.is_valid(&plain));
    let indexed = doc(request(Some("README.md")));
    assert_eq!(indexed["index"]["path"], INDEX);
    assert!(validator.is_valid(&indexed));
}

#[test]
fn the_intro_survives_regeneration() {
    let tmp = corpus();
    let r = request(Some("README.md"));
    let begin = "<!-- spec-spine:begin authored id=\"intro\" -->\n";
    let intro = "# Our specs\n\nHand-written.  \n\n";
    let fresh = generate(tmp.path(), &r).unwrap().pop().unwrap().1;
    let authored = fresh.replacen(begin, &format!("{begin}{intro}"), 1);
    for bytes in [authored.clone(), authored.replace('\n', "\r\n")] {
        write(tmp.path(), INDEX, &bytes);
        let again = generate(tmp.path(), &r).unwrap().pop().unwrap().1;
        assert_eq!(again, authored);
    }
}

#[test]
fn the_check_covers_the_index() {
    let tmp = corpus();
    let r = request(Some("README.md"));
    commit(tmp.path(), &r);
    assert_eq!(findings(tmp.path(), &r), []);

    let good = fs::read_to_string(tmp.path().join(INDEX)).unwrap();
    let before = tree(tmp.path());
    write(
        tmp.path(),
        INDEX,
        &good.replacen("`retired`", "`approved`", 1),
    );
    assert_eq!(
        findings(tmp.path(), &r),
        [(
            ReferenceFindingKind::PageChanged,
            INDEX.to_string(),
            vec!["specs".to_string()]
        )]
    );
    write(tmp.path(), INDEX, "# Hand-written\n");
    assert_eq!(
        findings(tmp.path(), &r),
        [(
            ReferenceFindingKind::PageMalformed,
            INDEX.to_string(),
            vec![]
        )]
    );
    fs::remove_file(tmp.path().join(INDEX)).unwrap();
    assert_eq!(
        findings(tmp.path(), &r),
        [(ReferenceFindingKind::PageMissing, INDEX.to_string(), vec![])]
    );
    write(tmp.path(), INDEX, &good);
    assert_eq!(tree(tmp.path()), before, "the check wrote nothing");

    // Without `index`, the file is not this export's and is never judged.
    assert_eq!(findings(tmp.path(), &request(None)), []);
}

#[test]
fn a_spec_change_stales_the_index() {
    let tmp = corpus();
    let r = request(Some("README.md"));
    commit(tmp.path(), &r);
    let dir = tmp.path().join("specs/002-beta/spec.md");
    let text = fs::read_to_string(&dir).unwrap();
    let title = text.lines().find(|l| l.starts_with("title:")).unwrap();
    fs::write(&dir, text.replacen(title, "title: \"Renamed\"", 1)).unwrap();
    commit_ledger(tmp.path());
    let changed: Vec<String> = findings(tmp.path(), &r).into_iter().map(|f| f.1).collect();
    assert!(changed.contains(&INDEX.to_string()), "{changed:?}");
}

#[test]
fn an_authored_file_at_the_index_path_is_never_overwritten() {
    let tmp = corpus();
    write(tmp.path(), INDEX, "# Hand-written\n");
    let before = tree(tmp.path());
    let err = generate(tmp.path(), &request(Some("README.md"))).unwrap_err();
    assert!(
        matches!(&err, Error::Refused(m) if m.contains("page-malformed") && m.contains("intro")),
        "{err}"
    );
    assert_eq!(tree(tmp.path()), before);

    // A directory at the path refuses too, before any page is built.
    fs::remove_file(tmp.path().join(INDEX)).unwrap();
    fs::create_dir(tmp.path().join(INDEX)).unwrap();
    let err = generate(tmp.path(), &request(Some("README.md"))).unwrap_err();
    assert!(
        matches!(&err, Error::Refused(m) if m.contains("not a file")),
        "{err}"
    );
}

#[cfg(unix)]
#[test]
fn a_symlinked_index_refuses() {
    let tmp = corpus();
    write(tmp.path(), "elsewhere.md", "keep\n");
    fs::create_dir_all(tmp.path().join("docs/reference")).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("elsewhere.md"), tmp.path().join(INDEX)).unwrap();
    let err = generate(tmp.path(), &request(Some("README.md"))).unwrap_err();
    assert!(
        matches!(&err, Error::Refused(m) if m.contains("symbolic link")),
        "{err}"
    );
}

#[test]
fn an_index_name_is_one_plain_markdown_file() {
    let tmp = corpus();
    for name in ["README.md", "index.md", "all_specs.v2.md"] {
        assert!(generate(tmp.path(), &request(Some(name))).is_ok(), "{name}");
    }
    for name in [
        "",
        ".md",
        "README",
        "README.txt",
        "../README.md",
        "sub/README.md",
        "sub\\README.md",
        ".hidden.md",
        "a b.md",
        "001-alpha.md",
        "001-Alpha.md",
        "999-not-exported.md",
    ] {
        let err = generate(tmp.path(), &request(Some(name))).unwrap_err();
        assert!(matches!(err, Error::Usage(_)), "{name}: {err}");
    }
}

#[test]
fn the_page_limit_binds_the_index() {
    let tmp = corpus();
    let mut r = request(Some("README.md"));
    let pages = generate(tmp.path(), &r).unwrap();
    r.specs = serde_json::from_str(r#"{"ids":["002-beta"]}"#).unwrap();
    let one = generate(tmp.path(), &r).unwrap();
    assert_eq!(one.len(), 2, "one spec page and the index");
    assert!(one[1].1.len() < pages.last().unwrap().1.len());
    r.limits.max_page_bytes = 64;
    let err = generate(tmp.path(), &r).unwrap_err();
    assert!(
        matches!(&err, Error::Refused(m) if m.contains("limit-exceeded")),
        "{err}"
    );
}
