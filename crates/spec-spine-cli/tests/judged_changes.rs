// Spec: specs/246-the-gate-judges-what-changed/spec.md
//! What the coupling gate, the index and `verify` read when they judge a change.
//! Every case runs the built binary over a real repository and a real index.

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

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn write(root: &Path, rel: &str, content: impl AsRef<[u8]>) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn spec(root: &Path, id: &str, keys: &str, body: &str) {
    write(
        root,
        &format!("specs/{id}/spec.md"),
        format!(
            "---\nid: \"{id}\"\ntitle: \"t\"\nstatus: approved\ncreated: \"2026-12-25\"\n\
             implementation: complete\nsummary: \"s\"\n{keys}---\n# {id}\n\n## Body\n{body}"
        ),
    );
}

fn refresh(root: &Path) {
    for verb in ["compile", "index"] {
        let out = spine(root, &[verb]);
        assert!(out.status.success(), "{verb}: {}", text(&out));
    }
}

fn commit(root: &Path) {
    refresh(root);
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "c"],
    ] {
        let out = Command::new("git")
            .current_dir(root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", text(&out));
    }
}

/// `couple` over the last commit.
fn couple(root: &Path) -> Output {
    spine(root, &["couple", "--base", "HEAD~1", "--head", "HEAD"])
}

const RULES: &str = "loose:\n\techo l\n\ntop:\n\techo t\n\nbot:\n\techo b\n";

/// A Makefile whose `top` and `bot` targets two specs own, after `edit` changed
/// it and `edited` changed its own `spec.md`.
fn sections(edit: (&str, &str), edited: &str) -> Output {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let claim = |anchor: &str| {
        format!("establishes:\n  - {{ kind: section, file: \"Makefile\", anchor: \"{anchor}\" }}\n")
    };
    write(root, "Makefile", RULES);
    spec(root, "001-top", &claim("top"), "");
    spec(root, "002-bot", &claim("bot"), "");
    commit(root);
    write(root, "Makefile", RULES.replace(edit.0, edit.1));
    let anchor = if edited == "001-top" { "top" } else { "bot" };
    spec(root, edited, &claim(anchor), "Edited.\n");
    commit(root);
    couple(root)
}

/// The spec whose section changed is the one that must be edited.
#[test]
fn a_section_change_needs_that_sections_spec() {
    let wrong = sections(("echo t", "echo T"), "002-bot");
    assert_eq!(wrong.status.code(), Some(1), "{}", text(&wrong));
    assert!(text(&wrong).contains("(001-top)"), "{}", text(&wrong));

    let right = sections(("echo t", "echo T"), "001-top");
    assert_eq!(right.status.code(), Some(0), "{}", text(&right));
}

/// Lines no section claims keep the owners they had: either spec clears them,
/// and with neither edited the change is refused.
#[test]
fn a_change_outside_every_section_still_has_owners() {
    let one = sections(("echo l", "echo L"), "002-bot");
    assert_eq!(one.status.code(), Some(0), "{}", text(&one));

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "Makefile", RULES);
    spec(
        root,
        "001-top",
        "establishes:\n  - { kind: section, file: \"Makefile\", anchor: \"top\" }\n",
        "",
    );
    commit(root);
    write(root, "Makefile", RULES.replace("echo l", "echo L"));
    commit(root);
    let none = couple(root);
    assert_eq!(none.status.code(), Some(1), "{}", text(&none));
}

const WAIVE: &str = "[coupling]\nauto_waive_dependency_only = true\n";

/// Under `--include-uncommitted` the dependency-only waiver reads the working
/// tree, as the diff does.
#[test]
fn an_uncommitted_script_edit_is_not_a_dependency_bump() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let manifest = |script: &str, version: &str| {
        format!(
            "{{\"name\":\"a\",\"version\":\"1.0.0\",\"scripts\":{{\"build\":\"{script}\"}},\
             \"dependencies\":{{\"zod\":\"{version}\"}}}}\n"
        )
    };
    write(root, "spec-spine.toml", WAIVE);
    write(root, "pkg/package.json", manifest("tsc", "3.22.0"));
    spec(
        root,
        "001-a",
        "establishes:\n  - \"pkg/package.json\"\n",
        "",
    );
    commit(root);
    let uncommitted = [
        "couple",
        "--base",
        "HEAD",
        "--head",
        "HEAD",
        "--include-uncommitted",
    ];

    write(root, "pkg/package.json", manifest("vite build", "3.22.0"));
    refresh(root);
    let out = spine(root, &uncommitted);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));

    write(root, "pkg/package.json", manifest("tsc", "3.23.0"));
    refresh(root);
    let out = spine(root, &uncommitted);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("auto-waived"), "{}", text(&out));
}

/// `couple` after `from` became `to` in a claimed Cargo.toml.
fn cargo_edit(from: &str, to: &str) -> Output {
    const MANIFEST: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
        [package.metadata.tool.dependencies]\nsetting = \"on\"\n\n\
        [target.'cfg(unix)'.dependencies]\nlibc = \"0.2.1\"\n";
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "spec-spine.toml", WAIVE);
    write(root, "src/lib.rs", "pub fn a() {}\n");
    write(root, "Cargo.toml", MANIFEST);
    spec(
        root,
        "001-a",
        "establishes:\n  - \"Cargo.toml\"\n  - \"src/lib.rs\"\n",
        "",
    );
    commit(root);
    assert!(MANIFEST.contains(from));
    write(root, "Cargo.toml", MANIFEST.replace(from, to));
    commit(root);
    couple(root)
}

/// A table is a dependency table where cargo reads one, not wherever the name
/// occurs.
#[test]
fn a_tools_own_dependencies_table_is_not_a_version_pin() {
    let setting = cargo_edit("\"on\"", "\"off\"");
    assert_eq!(setting.status.code(), Some(1), "{}", text(&setting));

    let bump = cargo_edit("0.2.1", "0.2.2");
    assert_eq!(bump.status.code(), Some(0), "{}", text(&bump));
    assert!(text(&bump).contains("auto-waived"), "{}", text(&bump));
}

/// A hashed input that is not text is recorded by its bytes, so rewriting it
/// makes the index stale.
#[test]
fn a_binary_input_is_hashed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "spec-spine.toml",
        "[index]\nextra_hashed_inputs = [\"assets/*\"]\n",
    );
    write(root, "assets/x.bin", [0xff, 0xfe, 0x00]);
    spec(root, "001-a", "establishes:\n  - \"assets/x.bin\"\n", "");
    refresh(root);
    let out = spine(root, &["check"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));

    write(root, "assets/x.bin", [0xff, 0xfe, 0x01]);
    let out = spine(root, &["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("STALE"), "{}", text(&out));
}

fn take(from: &str) -> String {
    format!("supersedes:\n  - {{ spec: \"{from}\", scope: partial, unit: \"src/y.rs\" }}\n")
}

/// A unit handed over twice belongs to the last spec alone.
#[test]
fn a_unit_handed_over_twice_has_one_owner() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "src/y.rs", "pub fn y() {}\n");
    spec(root, "001-a", "establishes:\n  - \"src/y.rs\"\n", "");
    spec(root, "002-b", &take("001-a"), "");
    spec(root, "003-c", &take("002-b"), "");
    commit(root);
    let owners = text(&spine(root, &["index", "owner", "src/y.rs"]));
    assert!(owners.contains("003-c"), "{owners}");
    assert!(
        !owners.contains("002-b") && !owners.contains("001-a"),
        "{owners}"
    );

    write(root, "src/y.rs", "pub fn y() { todo!() }\n");
    spec(root, "002-b", &take("001-a"), "Edited.\n");
    commit(root);
    let out = couple(root);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("(003-c)"), "{}", text(&out));
}

/// Two specs that take a unit from each other end at nobody, so neither gives
/// it up and the unit keeps an owner.
#[test]
fn a_hand_over_cycle_leaves_the_unit_owned() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "src/y.rs", "pub fn y() {}\n");
    spec(root, "001-a", &take("002-b"), "");
    spec(root, "002-b", &take("001-a"), "");
    refresh(root);
    let owners = text(&spine(root, &["index", "owner", "src/y.rs"]));
    assert!(
        owners.contains("001-a") && owners.contains("002-b"),
        "{owners}"
    );
}

/// A short id names the amended spec here as it does in `depends_on`.
#[test]
fn a_short_id_replaces_the_acceptance_it_names() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let block = |command: &str| format!("\n## Verification\n\n```verify:cli\n{command}\n```\n");
    spec(root, "001-a", "", &block("echo replaced"));
    spec(
        root,
        "002-b",
        "amends: [\"001\"]\namends_verification: [\"001\"]\n",
        &block("echo current"),
    );
    refresh(root);
    let out = spine(root, &["verify", "001-a"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("echo current"), "{}", text(&out));
    assert!(!text(&out).contains("echo replaced"), "{}", text(&out));

    let shown = text(&spine(root, &["registry", "show", "002-b", "--json"]));
    assert!(shown.contains("\"001-a\""), "{shown}");
}
