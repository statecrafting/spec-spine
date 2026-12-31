// Spec: specs/244-two-specs-can-be-compared-by-territory/spec.md
//! `index overlap <A> <B>` compares two specs by where the committed index
//! resolves their claims, and names each claim it could not place (spec 244).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

fn spine(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spec-spine"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn write(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

/// One crate, `demo`, floored to 009, and the specs given as
/// `(id, status, edges)`, compiled and indexed.
fn corpus(specs: &[(&str, &str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"demo\"]\n");
    write(
        root,
        "demo/Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [package.metadata.spec-spine]\nspec = \"009-floor\"\n",
    );
    write(
        root,
        "demo/src/lib.rs",
        "pub fn first() {\n}\n\npub fn second() {\n}\n",
    );
    write(root, "demo/src/other.rs", "// Spec: specs/001-a/spec.md\n");
    write(
        root,
        "docs/guide.md",
        "# Guide\n\n## One\n\na\n\n## Two\n\nb\n",
    );
    let floor = ("009-floor", "approved", "");
    for (id, status, edges) in specs.iter().chain([&floor]) {
        write(
            root,
            &format!("specs/{id}/spec.md"),
            &format!(
                "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: {status}\ncreated: \"2026-12-26\"\n\
                 summary: \"s\"\n{edges}---\n# {id}\n"
            ),
        );
    }
    for verb in ["compile", "index"] {
        let out = spine(root, &[verb]);
        assert!(out.status.success(), "{verb}: {}", text(&out.stderr));
    }
    tmp
}

fn overlap(root: &Path, a: &str, b: &str) -> Value {
    let out = spine(root, &["index", "overlap", a, b, "--json"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

fn prose(root: &Path, a: &str, b: &str) -> String {
    let out = spine(root, &["index", "overlap", a, b]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    text(&out.stdout)
}

/// `(path, kind)` of each overlap.
fn met(doc: &Value) -> Vec<(String, String)> {
    doc["overlaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["path"].as_str().unwrap_or("-").to_string(),
                o["kind"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn pair(path: &str, kind: &str) -> Vec<(String, String)> {
    vec![(path.to_string(), kind.to_string())]
}

const FIRST: &str = "establishes:\n  - { kind: symbol, id: \"demo::first\" }\n";
const SECOND: &str = "establishes:\n  - { kind: symbol, id: \"demo::second\" }\n";
const LIB: &str = "establishes:\n  - \"demo/src/lib.rs\"\n";

/// 3.2, 3.3: a symbol is compared with the file it lies in, which `registry
/// plan` cannot do, and the answer names each claim as its spec declares it.
#[test]
fn a_symbol_meets_the_file_that_holds_it() {
    let tmp = corpus(&[("001-a", "approved", FIRST), ("002-b", "approved", LIB)]);
    let doc = overlap(tmp.path(), "001", "002-b");
    assert_eq!(
        doc,
        json!({
            "documentVersion": spec_spine_core::ReadDocument::IndexOverlap.version(),
            "schemaVersion": spec_spine_types::READ_SCHEMA_VERSION,
            "specs": ["001-a", "002-b"],
            "overlaps": [{
                "claims": [
                    { "source": "establishes", "unit": { "kind": "symbol", "id": "demo::first" } },
                    { "source": "establishes", "unit": { "kind": "file", "path": "demo/src/lib.rs" } },
                ],
                "path": "demo/src/lib.rs",
                "kind": "same-territory",
            }],
            "notCompared": [],
        })
    );
    let out = prose(tmp.path(), "001", "002");
    assert!(
        out.contains("001-a: establishes symbol:demo::first"),
        "{out}"
    );
    assert!(out.ends_with("\n1 overlapping claim(s)\n"), "{out}");
}

/// 3.2: lines that are apart in one file are `same-file`; the same lines are
/// `same-territory`. For symbols, and for sections.
#[test]
fn claims_with_separate_lines_share_only_the_file() {
    let section = |a: &str| {
        format!("establishes:\n  - {{ kind: section, file: \"docs/guide.md\", anchor: \"{a}\" }}\n")
    };
    let (one, two) = (section("one"), section("two"));
    let tmp = corpus(&[
        ("001-a", "approved", FIRST),
        ("002-b", "approved", SECOND),
        ("003-c", "draft", FIRST),
        ("004-d", "approved", &one),
        ("005-e", "approved", &two),
    ]);
    let root = tmp.path();
    let lib = "demo/src/lib.rs";
    assert_eq!(met(&overlap(root, "001", "002")), pair(lib, "same-file"));
    assert_eq!(
        met(&overlap(root, "001", "003")),
        pair(lib, "same-territory")
    );
    assert_eq!(
        met(&overlap(root, "004", "005")),
        pair("docs/guide.md", "same-file")
    );
}

/// 3.2: a directory, a path ending in `/`, and a crate each cover what is
/// below them, and a neighbour whose name only starts the same is not below.
#[test]
fn a_subtree_covers_what_is_below_it() {
    let tmp = corpus(&[
        ("001-a", "approved", LIB),
        (
            "002-b",
            "approved",
            "establishes:\n  - { kind: directory, path: \"demo/src\" }\n",
        ),
        ("003-c", "approved", "establishes:\n  - \"demo/src/\"\n"),
        (
            "004-d",
            "approved",
            "establishes:\n  - { kind: crate, id: \"demo\" }\n",
        ),
        (
            "005-e",
            "draft",
            "establishes:\n  - { kind: file, path: \"demo/src-old/lib.rs\", planned: true }\n",
        ),
    ]);
    let root = tmp.path();
    for wide in ["002", "003", "004"] {
        assert_eq!(
            met(&overlap(root, "001", wide))[0],
            pair("demo/src/lib.rs", "same-territory")[0],
            "{wide}"
        );
    }
    assert_eq!(met(&overlap(root, "002", "005")), vec![]);
    assert_eq!(met(&overlap(root, "003", "005")), vec![]);
    assert_eq!(
        met(&overlap(root, "004", "005")),
        pair("demo/src-old/lib.rs", "same-territory")
    );
}

/// 3.2: a `// Spec:` header is a claim; a manifest's floor and `references`
/// are not.
#[test]
fn a_header_counts_and_a_floor_and_a_reference_do_not() {
    let tmp = corpus(&[
        ("001-a", "approved", ""),
        (
            "002-b",
            "approved",
            "establishes:\n  - \"demo/src/other.rs\"\n",
        ),
        (
            "003-c",
            "approved",
            "references:\n  - { unit: \"demo/src/other.rs\", role: context }\n",
        ),
    ]);
    let root = tmp.path();
    let doc = overlap(root, "001", "002");
    assert_eq!(met(&doc), pair("demo/src/other.rs", "same-territory"));
    assert_eq!(doc["overlaps"][0]["claims"][0]["source"], "comment-header");
    for other in ["003", "009"] {
        let out = prose(root, "002", other);
        assert!(
            out.ends_with("\nno declared overlap; every claim was compared\n"),
            "{other}: {out}"
        );
    }
}

/// 3.3, D-4: a planned file has a path and is compared by it. A planned symbol
/// has none, and neither does one that does not resolve: each is matched by
/// name and listed. A misspelt path is compared by its path and still listed.
#[test]
fn a_claim_with_no_location_is_matched_by_name_and_listed() {
    let later = "kind: symbol, id: \"demo::later\"";
    let shared = format!(
        "co_authority:\n  - {{ unit: {{ {later}, planned: true }}, with_specs: [\"001-a\", \"002-b\"] }}\n"
    );
    let typo = "establishes:\n  - { kind: symbol, id: \"demo::typo\" }\n";
    let tmp = corpus(&[
        ("001-a", "draft", &shared),
        ("002-b", "draft", &shared),
        (
            "003-c",
            "draft",
            "establishes:\n  - { kind: file, path: \"demo/src/later.rs\", planned: true }\n",
        ),
        ("004-d", "draft", "establishes:\n  - \"demo/src/\"\n"),
        ("005-e", "draft", "establishes:\n  - \"demo/src/typo.rs\"\n"),
        ("006-f", "draft", typo),
    ]);
    let root = tmp.path();

    let doc = overlap(root, "001", "002");
    assert_eq!(met(&doc), pair("-", "same-territory"));
    let claim = json!({
        "source": "co_authority",
        "unit": { "kind": "symbol", "id": "demo::later", "planned": true },
    });
    assert_eq!(
        doc["notCompared"],
        json!([
            { "specId": "001-a", "claim": claim, "reason": "planned" },
            { "specId": "002-b", "claim": claim, "reason": "planned" },
        ])
    );
    let out = prose(root, "001", "002");
    assert!(
        out.ends_with("\n1 overlapping claim(s); 2 claim(s) could not be compared\n"),
        "{out}"
    );

    let doc = overlap(root, "003", "004");
    assert_eq!(met(&doc), pair("demo/src/later.rs", "same-territory"));
    assert_eq!(doc["notCompared"], json!([]));

    let doc = overlap(root, "004", "005");
    assert_eq!(met(&doc), pair("demo/src/typo.rs", "same-territory"));
    assert_eq!(doc["notCompared"][0]["reason"], "unresolved");
    let out = prose(root, "003", "006");
    assert!(
        out.contains("006-f: establishes symbol:demo::typo: does not resolve"),
        "{out}"
    );
    assert!(
        out.ends_with("\nno declared overlap; 1 claim(s) could not be compared\n"),
        "{out}"
    );
}

/// 3.5: which spec is named first changes nothing.
#[test]
fn the_order_of_the_arguments_changes_no_byte() {
    let tmp = corpus(&[("001-a", "approved", FIRST), ("002-b", "approved", LIB)]);
    let run = |a, b| spine(tmp.path(), &["index", "overlap", a, b, "--json"]).stdout;
    assert_eq!(text(&run("001", "002")), text(&run("002", "001")));
}

/// 3.1: one spec named twice is usage, also through its short form; an unknown
/// id is 1; so is a ledger that no longer matches the corpus.
#[test]
fn what_it_refuses() {
    let tmp = corpus(&[("001-a", "approved", LIB), ("002-b", "approved", LIB)]);
    let root = tmp.path();
    let code = |a, b| spine(root, &["index", "overlap", a, b]).status.code();
    assert_eq!(code("001", "001-a"), Some(3));
    assert_eq!(code("001", "777"), Some(1));
    assert_eq!(code("001", "002"), Some(0));
    let spec = root.join("specs/002-b/spec.md");
    let moved = fs::read_to_string(&spec).unwrap() + "\nmore\n";
    fs::write(&spec, moved).unwrap();
    assert_eq!(code("001", "002"), Some(1));
    // A registry alone out of date is refused too.
    assert!(spine(root, &["index"]).status.success());
    assert_eq!(code("001", "002"), Some(1));
}

/// 3.4: the caveat is said once, and no form calls a pair safe.
#[test]
fn it_never_calls_a_pair_safe() {
    let tmp = corpus(&[("001-a", "approved", LIB), ("002-z", "approved", "")]);
    let root = tmp.path();
    let forms = [
        prose(root, "001-a", "002-z"),
        overlap(root, "001-a", "002-z").to_string(),
    ];
    assert_eq!(
        forms[0].matches("can still share generated files").count(),
        1
    );
    for form in &forms {
        for word in ["safe", "independent", "parallel"] {
            assert!(!form.contains(word), "{word}: {form}");
        }
    }
}

/// 3.5: the facade answers what the verb answers.
#[test]
fn the_facade_agrees_with_the_verb() {
    let tmp = corpus(&[("001-a", "approved", FIRST), ("002-b", "approved", LIB)]);
    let root = tmp.path();
    let cfg = spec_spine_types::Config::default();
    let request = json!({
        "registry": serde_json::to_string(&spec_spine_core::load_committed_registry(&cfg, root).unwrap()).unwrap(),
        "index": serde_json::to_string(&spec_spine_core::load_committed_index(&cfg, root).unwrap()).unwrap(),
        "specs": ["001", "002"],
    });
    let verb = spine(root, &["index", "overlap", "001", "002", "--json"]).stdout;
    assert_eq!(
        spec_spine_core::overlap_json(&request.to_string()).unwrap(),
        text(&verb)
    );
}
