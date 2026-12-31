//! The read-document emitter's properties (spec 074 §3.8): sorted keys whatever
//! the struct order, array wrapping, the canonical layout, and the three
//! refusals. The per-document assertions live in `spec-spine-cli/tests/cli.rs`,
//! because the defect was a set of call sites, not this function.

use serde::Serialize;
use spec_spine_core::{ReadDocument, Versioning, read_document};
use spec_spine_types::{Error, READ_SCHEMA_VERSION};

/// Declared out of alphabetical order on purpose, nested too.
#[derive(Serialize)]
struct Unsorted {
    zebra: u8,
    mango: Inner,
    apple: u8,
}

#[derive(Serialize)]
struct Inner {
    yak: u8,
    bee: u8,
}

fn top_level_keys(doc: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(doc).expect("the document is JSON");
    v.as_object()
        .expect("the document is an object")
        .keys()
        .cloned()
        .collect()
}

#[test]
fn keys_are_sorted_at_every_depth_whatever_the_struct_order() {
    let doc = read_document(
        &Unsorted {
            zebra: 1,
            mango: Inner { yak: 2, bee: 3 },
            apple: 4,
        },
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap();
    assert_eq!(
        top_level_keys(&doc),
        [
            "apple",
            "documentVersion",
            "mango",
            "schemaVersion",
            "zebra"
        ]
    );
    // serde_json's parser sorts too, so read the bytes for the nested order.
    assert!(
        doc.find("\"bee\"").unwrap() < doc.find("\"yak\"").unwrap(),
        "{doc}"
    );
    assert!(
        doc.find("\"apple\"").unwrap() < doc.find("\"zebra\"").unwrap(),
        "{doc}"
    );
}

#[test]
fn a_stamped_document_carries_the_read_axis_version() {
    let doc = read_document(
        &Inner { yak: 1, bee: 2 },
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["schemaVersion"], READ_SCHEMA_VERSION);
    // The axis started at 0.1.0 (§3.4) and has moved nine times, additively:
    // spec 102 added `status` to a `plan` ready entry, spec 106 added the
    // `obligation` document, spec 107 the resolved closure, spec 109 the
    // impact set, spec 110 the interface report, spec 108 the scope
    // evaluation and scope comparison, and spec 111 the move lookup and the
    // flattened move list, spec 155 the selected-content response, spec 158
    // the affected-acceptance selection, spec 169 the traceability report, and
    // spec 163 the `indeterminate-selector` omission and resolving `test`
    // selectors, and spec 219 the `planned` member of a scope evaluation entry,
    // and spec 244 the comparison of two specs' territory, and spec 254 each
    // document's own version, and spec 255 the edge of an owner record.
    // Pinned, so the next move is a decision someone writes down rather than a
    // constant that drifts.
    assert_eq!(
        READ_SCHEMA_VERSION, "0.16.0",
        "0.1.0 at spec 074, 0.2.0 at spec 102, 0.3.0 at spec 106, 0.4.0 at spec 107, \
         0.5.0 at spec 109, 0.6.0 at spec 110, 0.7.0 at spec 108, 0.8.0 at spec 111, \
         0.9.0 at spec 155, 0.10.0 at spec 158, 0.11.0 at spec 169, \
         0.12.0 at spec 163, 0.13.0 at spec 219, 0.14.0 at spec 244, \
         0.15.0 at spec 254, 0.16.0 at spec 255"
    );
}

#[test]
fn an_array_is_wrapped_under_items_in_order() {
    let doc = read_document(
        &["c", "a", "b"],
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["items"], serde_json::json!(["c", "a", "b"]), "order kept");
    assert_eq!(
        top_level_keys(&doc),
        ["documentVersion", "items", "schemaVersion"]
    );
    // An empty array is still a document, not a refusal.
    let empty: Vec<String> = Vec::new();
    let doc = read_document(&empty, Versioning::Stamp(ReadDocument::IndexOwner)).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&doc).unwrap()["items"],
        serde_json::json!([])
    );
}

#[test]
fn the_layout_is_canonical() {
    let doc = read_document(
        &Inner { yak: 1, bee: 2 },
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap();
    assert!(
        doc.ends_with("}\n") && !doc.ends_with("\n\n"),
        "one trailing newline"
    );
    assert!(!doc.contains('\r'), "LF only");
    assert!(doc.contains("\n  \"bee\": 2"), "two-space indent: {doc}");
}

#[test]
fn a_bare_null_is_refused_because_the_caller_names_an_absent_answer() {
    let err = read_document(
        &serde_json::Value::Null,
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap_err();
    assert!(matches!(err, Error::Schema(_)), "{err:?}");
    assert!(err.to_string().contains("null"), "{err}");
    // The caller's shape for the same answer is accepted.
    let doc = read_document(
        &serde_json::json!({ "next": null }),
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&doc).unwrap()["next"],
        serde_json::Value::Null
    );
}

#[test]
fn a_scalar_is_refused() {
    for scalar in [
        serde_json::json!(1),
        serde_json::json!("x"),
        serde_json::json!(true),
    ] {
        let err = read_document(&scalar, Versioning::Stamp(ReadDocument::IndexOwner)).unwrap_err();
        assert!(matches!(err, Error::Schema(_)), "{scalar}: {err:?}");
    }
}

#[test]
fn a_preexisting_version_is_kept_and_nothing_is_stamped() {
    let doc = read_document(
        &serde_json::json!({ "zeta": 1, "config_version": "0.1.0" }),
        Versioning::Preexisting("config_version"),
    )
    .unwrap();
    // Neither version is added: one member, one answer (spec 254 §3.2).
    assert_eq!(top_level_keys(&doc), ["config_version", "zeta"]);
}

#[test]
fn a_preexisting_mode_without_its_member_is_refused() {
    // The exemption cannot be claimed by a document with nothing to exempt, and
    // the mode is never inferred from a member that merely looks like a version.
    let err = read_document(
        &serde_json::json!({ "version": "1" }),
        Versioning::Preexisting("config_version"),
    )
    .unwrap_err();
    assert!(matches!(err, Error::Schema(_)), "{err:?}");
    assert!(err.to_string().contains("config_version"), "{err}");
}

#[test]
fn a_member_named_like_a_version_does_not_exempt_a_stamped_document() {
    let doc = read_document(
        &serde_json::json!({ "version": "9" }),
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["schemaVersion"], READ_SCHEMA_VERSION, "{doc}");
    assert_eq!(v["version"], "9");
}

#[test]
fn stamping_a_document_that_already_names_schema_version_is_refused() {
    // Overwriting would silently replace a version another contract put there.
    let err = read_document(
        &serde_json::json!({ "schemaVersion": "9.9.9" }),
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap_err();
    assert!(matches!(err, Error::Schema(_)), "{err:?}");
    assert!(err.to_string().contains("schemaVersion"), "{err}");
    assert!(
        err.to_string()
            .contains("already carries `schemaVersion`; stamping"),
        "the message reads as one sentence: {err}"
    );
    assert!(err.to_string().contains("(spec 074 §3.2)"), "{err}");
}

#[test]
fn stamping_a_document_that_already_names_its_own_version_is_refused() {
    // Spec 254 §3.1: the same rule for the second member.
    let err = read_document(
        &serde_json::json!({ "documentVersion": "9.9.9" }),
        Versioning::Stamp(ReadDocument::IndexOwner),
    )
    .unwrap_err();
    assert!(matches!(err, Error::Schema(_)), "{err:?}");
    assert!(
        err.to_string()
            .contains("already carries `documentVersion`; stamping"),
        "{err}"
    );
    assert!(err.to_string().contains("(spec 254 §3.1)"), "{err}");
}
