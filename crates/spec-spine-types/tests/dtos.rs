//! Registry DTO round-trips, version constants, severity/validation logic.

use spec_spine_types::{
    BUILD_META_SCHEMA_VERSION, CONFIG_VERSION, DELTA_SCHEMA_VERSION, DeltaClass, Error,
    INDEX_SCHEMA_VERSION, REGISTRY_SCHEMA_VERSION, Registry, SPEC_ATTESTATION_SCHEMA_VERSION,
    Severity, Status, VERDICT_SCHEMA_VERSION, ValidationReport, Verdict, Violation, parse_semver,
    verdict::verb,
};

const REGISTRY_JSON: &str = r#"{
  "specVersion": "0.1.0",
  "build": {
    "compilerId": "spec-spine",
    "compilerVersion": "0.1.0",
    "inputRoot": ".",
    "contentHash": "0000000000000000000000000000000000000000000000000000000000000000"
  },
  "specs": [
    {
      "id": "000-x",
      "title": "T",
      "status": "approved",
      "created": "2026-06-08",
      "summary": "s",
      "specPath": "specs/000-x/spec.md",
      "coAuthority": [
        { "unit": { "kind": "section", "file": "Cargo.toml", "anchor": "deps" }, "with_specs": ["001-y"] }
      ],
      "origin": { "retroactive": true }
    }
  ],
  "validation": { "passed": true, "violations": [] }
}"#;

#[test]
fn registry_round_trips_camelcase() {
    let reg: Registry = serde_json::from_str(REGISTRY_JSON).unwrap();
    assert_eq!(reg.spec_version, "0.1.0");
    assert_eq!(reg.specs.len(), 1);
    let s = &reg.specs[0];
    assert_eq!(s.spec_path, "specs/000-x/spec.md");
    assert_eq!(s.status, Status::Approved);
    assert_eq!(s.co_authority.len(), 1);
    assert!(reg.validation.passed);

    // Serialize back; top-level keys are camelCase.
    let out = serde_json::to_string(&reg).unwrap();
    assert!(out.contains("\"specPath\""));
    assert!(out.contains("\"coAuthority\""));
    assert!(out.contains("\"contentHash\""));
}

#[test]
fn validation_passed_follows_error_tier() {
    let warn =
        ValidationReport::from_violations(vec![Violation::new("L-001", Severity::Warning, "w")]);
    assert!(warn.passed, "warnings alone do not fail validation");

    let err =
        ValidationReport::from_violations(vec![Violation::new("V-001", Severity::Error, "e")]);
    assert!(!err.passed, "any error-tier violation fails validation");
}

#[test]
fn schema_versions_are_pinned() {
    // 1.0.0: MAJOR, sharded registry (spec 022); 1.1.0: additive MINOR (spec
    // 026), optional `references` provenance `derived_at` timestamp; 1.2.0:
    // additive MINOR (spec 063), optional `planned` on a unit payload; 1.3.0:
    // additive MINOR (spec 082), optional `amendsVerification` naming the
    // amended specs whose `## Verification` block this one replaces; 1.4.0:
    // additive MINOR (spec 106), optional `obligations` and a
    // `sectionDigests` map on every record; 1.5.0: additive MINOR (spec 109),
    // optional `impacts` and `conflicts`, each `obligation` normalized to its
    // full qualified form; 1.6.0: additive MINOR (spec 110), optional
    // `interfaceReferences`, a spec's cross-corpus citations pinned to
    // another repository's content hash; 1.7.0: additive MINOR (spec 114),
    // optional `intent`, a spec's standing goal and non-goals; 1.8.0:
    // additive MINOR (spec 111), optional `moves`, a spec's declared
    // relocation, split, merge or removal of a path. A consumer that knows
    // 1.x keeps working, which is the MINOR rule.
    assert_eq!(REGISTRY_SCHEMA_VERSION, "1.11.0");
    // 1.1.0: additive MINOR (spec 023): unresolved-unit severity tiers (W-001 /
    // W-002 warnings) on top of the spec-024 sharded MAJOR; 1.2.0: additive
    // MINOR (spec 141), the global inputs sidecar; 1.3.0: semantics-only MINOR
    // (spec 163), the measured resolver matrix, moved with the 0.31.0 pin.
    assert_eq!(INDEX_SCHEMA_VERSION, "1.3.0");
    assert_eq!(BUILD_META_SCHEMA_VERSION, "0.1.0");
    assert_eq!(CONFIG_VERSION, "0.1.0");
    // Spec 034: the verdict envelope, versioned from its first release rather
    // than acquiring a version after the first consumer breaks. Spec 043 took
    // it to 0.2.0, spec 049 to 0.3.0 and spec 071 to 0.4.0: a new `verb` token
    // is additive, so a consumer's existing match arms still hold, which is
    // exactly the MINOR rule version.rs states. Spec 100 took it to 0.5.0 by
    // adding `couple`'s `deletions` block, which is omitted when empty and so
    // additive in the same sense. Spec 113 took it to 0.6.0 by adding
    // `couple`'s `waivers` and `unattachedWaiverLines`, omitted when empty.
    // Spec 132 took it to 1.0.0, a MAJOR: the family envelope. Spec 152 took
    // it to 1.1.0: `unresolvedClaims` beside a drift-only index verdict, and an
    // envelope for every `--json` read's failure, under new verb tokens.
    assert_eq!(VERDICT_SCHEMA_VERSION, "1.1.0");
    // Spec 039: the per-spec attestation, independent of the ledger versions so
    // a consumer pins the evidence shape it verifies without pinning the ledger
    // it was derived from.
    assert_eq!(SPEC_ATTESTATION_SCHEMA_VERSION, "0.1.0");
    // Spec 071: the change-classification report, on its own axis for the same
    // reason. 0.2.0: spec 142's `relocation`; 0.3.0: spec 219's `fulfilled`.
    assert_eq!(DELTA_SCHEMA_VERSION, "0.3.0");
}

/// Spec 219 §3.4, §3.5: the delta axis and the read axis each moved one MINOR,
/// and `fulfilled` is a class token that does not call for prior policy.
#[test]
fn spec219_fulfilled_token_and_both_version_moves_are_pinned() {
    assert_eq!(DELTA_SCHEMA_VERSION, "0.3.0");
    assert_eq!(spec_spine_types::READ_SCHEMA_VERSION, "0.13.0");
    assert_eq!(
        serde_json::to_value(DeltaClass::Fulfilled).unwrap(),
        serde_json::json!("fulfilled")
    );
    assert!(!DeltaClass::Fulfilled.requires_prior_policy());
    assert!(DeltaClass::ALL.contains(&DeltaClass::Fulfilled));
    let detail = spec_spine_types::delta::FulfilledDelta {
        planned_by: vec!["002-later".into()],
        units: Vec::new(),
    };
    assert_eq!(
        serde_json::to_value(&detail).unwrap(),
        serde_json::json!({ "plannedBy": ["002-later"] }),
        "an empty member is omitted"
    );
}

/// Spec 071 §3.3 and §3.6: the class tokens and the verb token are the external
/// contract a consumer's policy matches on, so their spelling is pinned here,
/// and so is which classes call for a judgment under the base's policy.
#[test]
fn delta_class_tokens_and_prior_policy_set_are_pinned() {
    assert_eq!(verb::DELTA, "delta");
    let tokens: Vec<String> = DeltaClass::ALL
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        tokens,
        [
            "authority",
            "bypassed",
            "constitutional",
            "derived",
            "fulfilled",
            "implementation",
            "lifecycle",
            "policy",
            "relocation",
            "requirement",
            "unknown",
            "unowned",
            "verification",
        ]
    );
    let mut sorted = tokens.clone();
    sorted.sort();
    assert_eq!(tokens, sorted, "ALL is in token order, and so is Ord");

    let prior: Vec<&str> = DeltaClass::ALL
        .iter()
        .zip(&tokens)
        .filter(|(c, _)| c.requires_prior_policy())
        .map(|(_, t)| t.as_str())
        .collect();
    assert_eq!(
        prior,
        [
            "authority",
            "constitutional",
            "lifecycle",
            "policy",
            "requirement",
            "unknown",
            "verification",
        ]
    );
}

/// Spec 034 3.1: the envelope a consumer parses is one shape across six verbs.
/// Pinned here rather than only in the CLI tests, because the members and their
/// spelling are the external contract, not an implementation detail.
#[test]
fn verdict_envelope_round_trips_with_the_documented_members() {
    let v = Verdict::report(verb::COUPLE, 1, serde_json::json!({ "violations": [] }));
    let json = v.to_canonical_json().unwrap();
    let back: Verdict = serde_json::from_str(&json).unwrap();
    assert_eq!(back, v);

    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["schemaVersion"], VERDICT_SCHEMA_VERSION);
    assert_eq!(value["verb"], "couple");
    assert_eq!(value["outcome"], "finding");
    assert_eq!(value["tool"], "spec-spine");
    assert_eq!(value["summary"], "couple: finding");
    assert!(value.get("ok").is_none(), "spec 132 retired `ok`");
    assert_eq!(value["exitCode"], 1);
    assert!(value.get("report").is_some());
    assert!(value.get("error").is_none());
}

/// Spec 034 3.3: `kind` is a closed set of stable tokens, and the exit code in
/// the envelope is the one the process returns.
#[test]
fn verdict_failure_kinds_are_the_documented_tokens() {
    let v = Verdict::failure(
        verb::INDEX_CHECK,
        &Error::Stale {
            expected: "a".to_string(),
            actual: "b".to_string(),
        },
    );
    let value: serde_json::Value = serde_json::from_str(&v.to_canonical_json().unwrap()).unwrap();
    assert_eq!(value["error"]["kind"], "stale");
    assert_eq!(value["exitCode"], 1);
    assert!(value.get("report").is_none());
}

#[test]
fn parse_semver_works() {
    assert_eq!(parse_semver("0.1.0"), Some((0, 1, 0)));
    assert_eq!(parse_semver("2.13.4"), Some((2, 13, 4)));
    assert_eq!(parse_semver("0.1"), None);
    assert_eq!(parse_semver("0.1.0.0"), None);
    assert_eq!(parse_semver("x.y.z"), None);
}
