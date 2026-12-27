// Spec: specs/243-created-is-a-date/spec.md
//! `L-021`: a spec whose `created` is not a date (spec 243).

use std::fs;

use spec_spine_core::{lint, scaffold_init};
use spec_spine_types::{Config, Severity};

/// The `L-021` diagnostics of a one-spec corpus with this `created` value.
fn l021(created: &str) -> Vec<(Severity, String)> {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("specs/001-a");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("spec.md"),
        format!(
            "---\nid: \"001-a\"\ntitle: \"a\"\nstatus: approved\ncreated: \"{created}\"\n\
             summary: \"s\"\n---\n# a\n"
        ),
    )
    .unwrap();
    found(&Config::default(), tmp.path())
}

fn found(cfg: &Config, root: &std::path::Path) -> Vec<(Severity, String)> {
    lint(cfg, root)
        .unwrap()
        .violations
        .into_iter()
        .filter(|v| v.code == "L-021")
        .map(|v| (v.severity, v.message))
        .collect()
}

/// 3.1: every shape that is not `YYYY-MM-DD` with a real month and day range.
#[test]
fn a_created_that_is_not_a_date_is_a_warning() {
    for bad in [
        "REPLACE-WITH-DATE",
        "YYYY-MM-DD",
        "",
        "25 Dec 2026",
        "2026-12",
        "2026-13-01",
        "2026-00-01",
        "2026-12-32",
        "2026-12-00",
        "2026/12/25",
        "2026-12-25T00:00:00Z",
        " 2026-12-25",
    ] {
        let got = l021(bad);
        assert_eq!(got.len(), 1, "{bad:?}: {got:?}");
        assert_eq!(got[0].0, Severity::Warning, "{bad:?}");
        assert!(got[0].1.contains("001-a"), "{bad:?}: {}", got[0].1);
        assert!(got[0].1.contains("YYYY-MM-DD"), "{bad:?}: {}", got[0].1);
    }
}

#[test]
fn a_date_is_silent() {
    for good in ["2026-12-25", "2026-01-01", "1999-12-31"] {
        assert_eq!(l021(good), [], "{good}");
    }
}

/// 3.2: the starter spec is reported until its date is filled, and not after.
#[test]
fn the_scaffold_placeholder_is_reported_until_it_is_filled() {
    let cfg = Config::default();
    let tmp = tempfile::tempdir().unwrap();
    for f in &scaffold_init(&cfg).unwrap().files {
        let path = tmp.path().join(&f.rel_path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &f.contents).unwrap();
    }
    assert_eq!(found(&cfg, tmp.path()).len(), 1);

    let spec = tmp.path().join("specs/000-bootstrap/spec.md");
    let text = fs::read_to_string(&spec).unwrap();
    fs::write(&spec, text.replace("REPLACE-WITH-DATE", "2026-12-25")).unwrap();
    assert_eq!(found(&cfg, tmp.path()), []);
}
