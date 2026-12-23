// Spec: specs/057-the-docs-name-what-adopters-derived/spec.md
//! The table in `docs/schema-versioning.md` is what a consumer reads to know
//! which version of each document this build emits. It is written by hand, so it
//! is compared here with the constants (spec 057 D-1).

use std::path::Path;

use spec_spine_types::version::*;
use spec_spine_types::{
    ATTESTATION_SCHEMA_VERSION, SNAPSHOT_SCHEMA_VERSION, TRACEABILITY_SCHEMA_VERSION,
};

/// Each row's opening words, with the constant it states.
macro_rules! rows {
    ($($row:literal => $name:ident),* $(,)?) => { [$(($row, stringify!($name), $name)),*] };
}

fn read(path: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap()
}

#[test]
fn every_row_states_the_version_this_build_emits() {
    let rows = rows![
        "registry shards" => REGISTRY_SCHEMA_VERSION,
        "index shards" => INDEX_SCHEMA_VERSION,
        "corpus attestation" => ATTESTATION_SCHEMA_VERSION,
        "per-spec attestation" => SPEC_ATTESTATION_SCHEMA_VERSION,
        "authority snapshot" => SNAPSHOT_SCHEMA_VERSION,
        "verdict envelope" => VERDICT_SCHEMA_VERSION,
        "change-classification report" => DELTA_SCHEMA_VERSION,
        "read documents" => READ_SCHEMA_VERSION,
        "traceability report" => TRACEABILITY_SCHEMA_VERSION,
        "capabilities document" => CAPABILITIES_SCHEMA_VERSION,
        "capability catalog" => CATALOG_SCHEMA_VERSION,
        "context packet" => CONTEXT_PACKET_SCHEMA_VERSION,
        "context-packet delta" => CONTEXT_PACKET_DELTA_SCHEMA_VERSION,
        "edit plan" => EDIT_PLAN_SCHEMA_VERSION,
        "reference model and check" => REFERENCE_PAGE_SCHEMA_VERSION,
        "read-only tool projection" => TOOL_PROJECTION_SCHEMA_VERSION,
        "documentation manifest and freshness result" => DOCUMENTATION_MANIFEST_SCHEMA_VERSION,
        "`build-meta.json`" => BUILD_META_SCHEMA_VERSION,
        "`spec-spine.toml`" => CONFIG_VERSION,
    ];

    let page = read("docs/schema-versioning.md");
    let table: Vec<Vec<&str>> = page
        .lines()
        .skip_while(|l| !l.starts_with("| Artifact |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        // A cell holds an escaped bar where a command has alternatives,
        // so only a bar between spaces separates cells.
        .map(|l| {
            l.trim_matches('|')
                .split(" | ")
                .map(str::trim)
                .collect::<Vec<_>>()
        })
        .collect();

    for (row, name, version) in rows {
        let found: Vec<_> = table
            .iter()
            .filter(|cells| {
                cells[0]
                    .strip_prefix(row)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("))
            })
            .collect();
        assert_eq!(found.len(), 1, "rows opening with {row:?}");
        assert_eq!(found[0][2], format!("`{version}`"), "{row} ({name})");
    }
    // The verifier fixture set is test data with no constant (spec 103).
    assert_eq!(table.len(), rows.len() + 1, "a row is not compared above");

    let source = read("crates/spec-spine-types/src/version.rs");
    let missing: Vec<&str> = source
        .lines()
        .filter_map(|l| l.strip_prefix("pub const ")?.split(':').next())
        .filter(|name| name.ends_with("_VERSION"))
        .filter(|name| !rows.iter().any(|(_, n, _)| n == name))
        .collect();
    assert!(missing.is_empty(), "no row for {missing:?}");
}
