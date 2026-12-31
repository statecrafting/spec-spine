//! Each read document has its own version, and it moves with that document
//! (spec 254 §3.4).
//!
//! `fixtures/read-documents/shapes.json` records, for each document, its version and the
//! JSON type of every member at every depth. A document is emitted here from
//! values in which every optional member is present, built as complete struct
//! literals: a member added to a type does not compile until it is named here,
//! and then the recorded shape differs until the version moves.
//!
//! To record a new version: give the document its new version in `read.rs`,
//! then run this test with `UPDATE_READ_SHAPES=1`. A shape that changed under
//! an unchanged version is never written.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
use spec_spine_core::types::{
    self, CoAuthorityItem, CoalescedSelector, ConflictResolution, ConstrainItem,
    ContentCompleteness, ContentContinuation, ContentDirtyState, ContentItem, ContentOmission,
    ContentOmissionReason, ContentProjection, ContentResolution, ContentResponse, ContentSelector,
    ContentSpan, CoverageReport, ExtendItem, Impact, ImpactNature, Implementation, Intent,
    InterfaceReference, MoveDeclaration, MoveKind, MovePaths, Obligation, ObligationKind, Origin,
    PackageCoverage, Provenance, READ_SCHEMA_VERSION, RefineItem, Relocation, RepoPath, Risk,
    SpecRecord, Status, SupersedeItem, TRACEABILITY_SCHEMA_VERSION, TraceDeclaration,
    TraceabilityReport, Unit, coverage, edges, interface, traceability,
};
use spec_spine_core::{
    Affected, AffectedCommits, AffectedEntry, AffectedRule, AmbiguousCandidate,
    AttributedDiagnostic, BlockedSpec, Blocker, ClaimOverlap, ClosureMember, Conflict,
    ConflictEntry, EvaluatedEntry, Finding, Hop, ImpactEntry, ImpactSet, MoveEntry, MoveLookup,
    MoveTerminal, NotComparedReason, ObligationView, OrphanReport, OverlapKind, OwnerKind,
    OwnerLink, OwnerReport, Plan, ReadDocument, ReadySpec, RelationshipView, ResolvedClosure, Role,
    ScopeComparison, ScopeConflictEntry, ScopeEvaluation, ScopeIdentity, StatusReport,
    StatusReportNonzero, TerritoryClaim, TerritoryOverlap, UncomparedClaim, Versioning,
    affected_document, query, read_document,
};

/// Any string, any list of strings, and any present optional string.
fn s() -> String {
    "s".to_string()
}
fn ss() -> Vec<String> {
    vec![s()]
}
fn os() -> Option<String> {
    Some(s())
}
fn path() -> RepoPath {
    serde_json::from_value(json!("a/b.rs")).unwrap()
}

/// Every kind of unit. One stands for the others where a member holds a single
/// unit, since they are one type.
fn units() -> Vec<Unit> {
    let planned = true;
    vec![
        Unit::File { path: s(), planned },
        Unit::Section {
            file: s(),
            anchor: s(),
            planned,
        },
        Unit::Symbol { id: s(), planned },
        Unit::Directory { path: s(), planned },
        Unit::Crate { id: s(), planned },
        Unit::Module { id: s(), planned },
    ]
}
fn unit() -> Unit {
    units().swap_remove(0)
}

fn selectors() -> Vec<ContentSelector> {
    let projection = Some(ContentProjection::Full);
    let required = true;
    vec![
        ContentSelector::Spec {
            spec: s(),
            projection,
            required,
        },
        ContentSelector::SpecSection {
            spec: s(),
            anchor: s(),
            projection,
            required,
        },
        ContentSelector::Obligation {
            obligation: s(),
            projection,
            required,
        },
        ContentSelector::OwnedUnit {
            spec: s(),
            unit: unit(),
            projection,
            required,
        },
        ContentSelector::File {
            path: path(),
            projection,
            required,
        },
        ContentSelector::DirectoryMember {
            directory: path(),
            member: path(),
            projection,
            required,
        },
        ContentSelector::Symbol {
            id: s(),
            projection,
            required,
        },
        ContentSelector::Module {
            id: s(),
            projection,
            required,
        },
        ContentSelector::Test {
            id: s(),
            projection,
            required,
        },
    ]
}

fn targets() -> Vec<traceability::TraceTarget> {
    use traceability::TraceTarget;
    let mut all = vec![
        TraceTarget::Unit {
            spec: s(),
            unit: unit(),
        },
        TraceTarget::Test { selector: s() },
        TraceTarget::Invariant { obligation: s() },
        TraceTarget::Interface {
            role: traceability::InterfaceRole::Producer,
            spec: s(),
            unit: Some(unit()),
            corpus: os(),
        },
    ];
    all.extend(
        selectors()
            .into_iter()
            .map(|selector| TraceTarget::Documentation { selector }),
    );
    all
}

fn obligation() -> Obligation {
    Obligation {
        id: s(),
        kind: ObligationKind::Requirement,
        text: s(),
        anchor: s(),
        inputs: ss(),
        withdrawn: true,
    }
}

fn record() -> SpecRecord {
    SpecRecord {
        id: s(),
        title: s(),
        status: Status::Approved,
        created: s(),
        summary: s(),
        spec_path: s(),
        authors: ss(),
        owner: os(),
        kind: os(),
        domain: os(),
        risk: Some(Risk::Low),
        implementation: Some(Implementation::Complete),
        depends_on: ss(),
        code_aliases: ss(),
        feature_branch: os(),
        section_headings: ss(),
        establishes: units(),
        extends: vec![ExtendItem {
            spec: s(),
            unit: Some(unit()),
            paths: Some(ss()),
            nature: os(),
        }],
        refines: vec![RefineItem {
            aspect: s(),
            unit: Some(unit()),
            paths: Some(ss()),
            refines_specs: ss(),
        }],
        supersedes: vec![
            SupersedeItem::Full(s()),
            SupersedeItem::Scoped(edges::SupersedeScoped {
                spec: s(),
                scope: edges::SupersedeScope::Partial,
                unit: Some(unit()),
                note: os(),
                rationale: os(),
            }),
        ],
        amends: ss(),
        co_authority: vec![CoAuthorityItem {
            unit: unit(),
            with_specs: ss(),
        }],
        constrains: vec![ConstrainItem {
            unit: Some(unit()),
            flavor: os(),
            kind: os(),
            note: os(),
            target_specs: ss(),
        }],
        references: vec![edges::ReferenceItem {
            unit: Some(unit()),
            provenance: Some(Provenance {
                kind: s(),
                reference: s(),
                derived_at: os(),
            }),
            role: os(),
        }],
        superseded_by: os(),
        retirement_rationale: os(),
        amends_sections: ss(),
        amends_verification: ss(),
        unamendable: ss(),
        amendment_record: os(),
        origin: Some(Origin {
            retroactive: true,
            paths: ss(),
        }),
        obligations: vec![obligation()],
        // `*` is any key: these two are maps, not members.
        section_digests: BTreeMap::from([("*".to_string(), s())]),
        impacts: vec![Impact {
            obligation: s(),
            nature: ImpactNature::Refines,
            successor: os(),
            note: os(),
        }],
        conflicts: vec![types::Conflict {
            obligation: s(),
            reason: s(),
            resolution: ConflictResolution::Pending,
            settled_by: os(),
        }],
        interface_references: vec![InterfaceReference {
            corpus: s(),
            spec: s(),
            digest: s(),
            sections: vec![interface::PinnedSection {
                anchor: s(),
                digest: s(),
            }],
            obtained: s(),
            rationale: os(),
        }],
        intent: Some(Intent {
            goal: s(),
            non_goals: ss(),
        }),
        moves: vec![
            MoveDeclaration {
                from: MovePaths::One(s()),
                to: Some(MovePaths::Many(ss())),
                kind: MoveKind::Split,
                answered_by: os(),
            },
            MoveDeclaration {
                from: MovePaths::Many(ss()),
                to: Some(MovePaths::One(s())),
                kind: MoveKind::Merged,
                answered_by: os(),
            },
            MoveDeclaration {
                from: MovePaths::One(s()),
                to: None,
                kind: MoveKind::Removed,
                answered_by: os(),
            },
        ],
        relocates: vec![Relocation {
            spec: s(),
            from: s(),
            to: os(),
        }],
        traceability: targets()
            .into_iter()
            .map(|target| TraceDeclaration {
                id: s(),
                obligation: s(),
                relation: traceability::TraceRelationKind::TestedBy,
                target,
                withdrawn: true,
            })
            .collect(),
        declares_acceptance: true,
        // The author's own keys and values: any JSON.
        extra_frontmatter: BTreeMap::from([("*".to_string(), json!("any"))]),
    }
}

/// A member the command adds to the core's answer (`contentHash`,
/// `acceptanceFrom`). `each_command_names_its_document` in
/// `spec-spine-cli/tests/cli.rs` holds that the command adds no other.
fn with_member<T: Serialize>(value: T, member: &str) -> Value {
    let mut value = serde_json::to_value(value).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .insert(member.to_string(), json!("s"));
    value
}

fn claim() -> TerritoryClaim {
    TerritoryClaim {
        source: s(),
        unit: unit(),
    }
}

fn scope_id() -> ScopeIdentity {
    ScopeIdentity {
        id: os(),
        own_spec: s(),
    }
}

/// Values that together hold every member the document can carry. One `match`
/// arm for each document, so a new one does not compile without its values.
fn values(document: ReadDocument) -> Vec<Value> {
    fn one<T: Serialize>(value: T) -> Vec<Value> {
        vec![serde_json::to_value(value).unwrap()]
    }
    let ready = || ReadySpec {
        id: s(),
        title: s(),
        status: s(),
    };
    match document {
        ReadDocument::RegistryList => one([with_member(record(), "acceptanceFrom")]),
        ReadDocument::RegistryShow => one(with_member(record(), "contentHash")),
        ReadDocument::RegistryListIds | ReadDocument::OrphansFacade => one(ss()),
        ReadDocument::RegistryStatusReport => one(StatusReport {
            total: 1,
            draft: 1,
            approved: 1,
            superseded: 1,
            retired: 1,
        }),
        ReadDocument::RegistryStatusReportNonzero => one(StatusReportNonzero {
            total: 1,
            draft: Some(1),
            approved: Some(1),
            superseded: Some(1),
            retired: Some(1),
        }),
        ReadDocument::RegistryRelationships => one(RelationshipView {
            id: s(),
            depends_on: ss(),
            supersedes: ss(),
            amends: ss(),
            superseded_by: ss(),
            amended_by: ss(),
            depended_on_by: ss(),
        }),
        ReadDocument::RegistryPlan => one(Plan {
            ready: vec![ready()],
            blocked: vec![BlockedSpec {
                id: s(),
                title: s(),
                blocked_by: vec![Blocker {
                    id: s(),
                    state: s(),
                }],
            }],
            not_schedulable: 1,
            planned: vec![query::PlannedTerritory {
                id: s(),
                title: s(),
                units: ss(),
            }],
            overlaps: vec![query::Overlap {
                specs: [s(), s()],
                units: ss(),
            }],
        }),
        ReadDocument::RegistryPlanNext => {
            vec![json!({ "next": ready() }), json!({ "next": null })]
        }
        ReadDocument::RegistryObligation => {
            let obligation = obligation();
            [Some("s"), None]
                .map(|section_digest| {
                    let view = ObligationView {
                        spec: "s",
                        spec_path: "s",
                        obligation: &obligation,
                        section_digest,
                    };
                    with_member(view, "contentHash")
                })
                .to_vec()
        }
        ReadDocument::RegistryClosure => one(ResolvedClosure {
            digest: s(),
            members: vec![
                ClosureMember::Spec {
                    spec: s(),
                    content_hash: s(),
                },
                ClosureMember::Section {
                    spec: s(),
                    anchor: s(),
                    digest: s(),
                },
                ClosureMember::Obligation {
                    spec: s(),
                    id: s(),
                    obligation_kind: ObligationKind::Requirement,
                    text: s(),
                    anchor: s(),
                    inputs: ss(),
                    withdrawn: true,
                    section_digest: s(),
                },
            ],
            rationale: os(),
        }),
        ReadDocument::RegistryImpacts => one(ImpactSet {
            impacts: vec![ImpactEntry {
                declared_by: s(),
                target: s(),
                nature: ImpactNature::Refines,
                successor: os(),
                note: os(),
                target_withdrawn: true,
            }],
            conflicts: vec![ConflictEntry {
                declared_by: s(),
                target: s(),
                reason: s(),
                resolution: ConflictResolution::Pending,
                settled_by: os(),
                target_withdrawn: true,
            }],
        }),
        ReadDocument::RegistryMovesLookup => [
            MoveLookup::Unmapped { path: s() },
            MoveLookup::Resolved {
                path: s(),
                hops: vec![Hop {
                    from: s(),
                    to: os(),
                    kind: MoveKind::Relocated,
                    declared_by: ss(),
                    answered_by: os(),
                }],
                terminals: vec![MoveTerminal {
                    path: os(),
                    answered_by: os(),
                }],
            },
            MoveLookup::Ambiguous {
                path: s(),
                at: s(),
                candidates: vec![AmbiguousCandidate {
                    declared_by: s(),
                    to: os(),
                    kind: MoveKind::Relocated,
                    answered_by: os(),
                }],
            },
            MoveLookup::Cycle {
                path: s(),
                chain: ss(),
            },
        ]
        .iter()
        .map(|v| serde_json::to_value(v).unwrap())
        .collect(),
        ReadDocument::RegistryMoves => one([MoveEntry {
            from: s(),
            to: os(),
            kind: MoveKind::Relocated,
            declared_by: s(),
            answered_by: os(),
        }]),
        ReadDocument::RegistryTraceability => {
            use traceability::TraceState::*;
            one(TraceabilityReport {
                traceability_version: TRACEABILITY_SCHEMA_VERSION.to_string(),
                relations: targets()
                    .into_iter()
                    .map(|target| traceability::TraceRelation {
                        identity: s(),
                        declared_by: s(),
                        id: s(),
                        obligation: s(),
                        relation: traceability::TraceRelationKind::TestedBy,
                        target,
                        target_identity: s(),
                        withdrawn: true,
                        state: Resolved,
                        detail: os(),
                    })
                    .collect(),
                summary: [
                    Resolved,
                    Unresolved,
                    Ambiguous,
                    Unsupported,
                    Unknown,
                    Withdrawn,
                ]
                .into_iter()
                .map(|state| (state, 1))
                .collect(),
            })
        }
        ReadDocument::IndexOwner => one(OwnerReport {
            path: s(),
            owners: vec![OwnerLink {
                spec_id: s(),
                kind: OwnerKind::Unit,
                claim: s(),
                edge: os(),
            }],
        }),
        ReadDocument::IndexOverlap => one(TerritoryOverlap {
            specs: [s(), s()],
            overlaps: vec![ClaimOverlap {
                claims: [claim(), claim()],
                path: os(),
                kind: OverlapKind::SameFile,
            }],
            not_compared: vec![UncomparedClaim {
                spec_id: s(),
                claim: claim(),
                reason: NotComparedReason::Planned,
            }],
        }),
        ReadDocument::IndexCoverage => one(CoverageReport {
            source_files: 1,
            claimed_files: 1,
            floor_only_files: ss(),
            unclaimed_files: ss(),
            packages: vec![PackageCoverage {
                path: s(),
                floor_spec: os(),
                source_files: 1,
                claimed_files: 1,
                floor_only: 1,
                unclaimed: 1,
            }],
            planned_territory: ss(),
            near_miss_headers: vec![coverage::NearMissHeader {
                path: s(),
                line: 1,
                reason: coverage::NearMissReason::UnknownSpec,
                spec_id: os(),
            }],
            declared_scope_files: Some(ss()),
            enumeration: Some(coverage::Enumeration::Walk),
        }),
        ReadDocument::IndexDiagnostics => one([AttributedDiagnostic {
            spec_id: s(),
            severity: types::registry::Severity::Warning,
            code: s(),
            message: s(),
            path: os(),
        }]),
        ReadDocument::IndexOrphans => one(OrphanReport {
            orphaned: vec!["s"],
            in_flight: vec!["s"],
        }),
        ReadDocument::InterfaceVerify => one(interface::InterfaceReport {
            references: vec![interface::ReferenceResult {
                declared_by: s(),
                corpus: s(),
                spec: s(),
                digest: s(),
                observed_digest: os(),
                outcome: interface::Outcome::Current,
                sections: vec![interface::SectionResult {
                    anchor: s(),
                    digest: s(),
                    observed_digest: os(),
                    outcome: interface::SectionOutcome::Current,
                }],
            }],
            summary: interface::Summary {
                current: 1,
                sections_current: 1,
                stale: 1,
                missing: 1,
                unverified: 1,
            },
        }),
        ReadDocument::ScopeEvaluate => one(ScopeEvaluation {
            id: os(),
            own_spec: s(),
            index_hash: s(),
            entries: vec![EvaluatedEntry {
                path: s(),
                role: Role::Shared,
                owners: ss(),
                planned: ss(),
                with: Some(ss()),
            }],
            findings: vec![Finding {
                code: s(),
                path: s(),
                own_spec: os(),
                owners: ss(),
                with: ss(),
            }],
        }),
        ReadDocument::ScopeCompare => {
            let entry = || ScopeConflictEntry {
                path: s(),
                role: Role::Mutable,
            };
            one(ScopeComparison {
                a: scope_id(),
                b: scope_id(),
                conflicts: vec![Conflict {
                    kind: s(),
                    a: entry(),
                    b: entry(),
                }],
            })
        }
        ReadDocument::ContentSelect => one(ContentResponse {
            repository: s(),
            revision: s(),
            tree: s(),
            dirty_state: ContentDirtyState::CleanExport,
            completeness: ContentCompleteness::Partial,
            items: selectors()
                .into_iter()
                .map(|selector| ContentItem {
                    identity: s(),
                    repository: s(),
                    revision: s(),
                    tree: s(),
                    dirty_state: ContentDirtyState::CleanExport,
                    selector,
                    requested_projection: ContentProjection::Full,
                    path: path(),
                    span: ContentSpan {
                        start_line: 1,
                        end_line: 1,
                    },
                    digest: s(),
                    content: s(),
                    resolution: ContentResolution::Resolved,
                    completeness: ContentCompleteness::Complete,
                    schema_version: s(),
                })
                .collect(),
            omissions: vec![ContentOmission {
                identity: s(),
                requested_projection: ContentProjection::Full,
                required: true,
                reason: ContentOmissionReason::MissingContent,
                message: s(),
            }],
            coalesced_selectors: vec![CoalescedSelector {
                identity: s(),
                requested_projection: ContentProjection::Full,
                positions: vec![1],
            }],
            continuation: Some(ContentContinuation {
                request_digest: s(),
                snapshot_digest: s(),
                next_identity: s(),
                next_ordinal: 1,
            }),
        }),
        // Its document type is private: see `emit`.
        ReadDocument::VerifyAffected => Vec::new(),
    }
}

fn emit(document: ReadDocument) -> Vec<Value> {
    let texts: Vec<String> = if document == ReadDocument::VerifyAffected {
        let affected = Affected {
            changed_paths: ss(),
            corpus_size: 1,
            select_all: true,
            select_all_paths: ss(),
            selected: vec![AffectedEntry {
                id: s(),
                rule: AffectedRule::SelectAll,
                plan: ss(),
            }],
        };
        let commits = AffectedCommits {
            base: s(),
            merge_base: s(),
            head: s(),
        };
        vec![affected_document(&affected, &commits).unwrap()]
    } else {
        values(document)
            .iter()
            .map(|v| read_document(v, Versioning::Stamp(document)).unwrap())
            .collect()
    };
    texts
        .iter()
        .map(|t| serde_json::from_str(t).unwrap())
        .collect()
}

/// `path -> types` for every member below `value`. `a.b` is a member of an
/// object and `a[]` an element of an array.
fn shape(value: &Value, at: &str, into: &mut BTreeMap<String, BTreeSet<&'static str>>) {
    let kind = match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    };
    if !at.is_empty() {
        into.entry(at.to_string()).or_default().insert(kind);
    }
    match value {
        Value::Array(items) => {
            assert!(!items.is_empty(), "{at}: an empty array hides its elements");
            for item in items {
                shape(item, &format!("{at}[]"), into);
            }
        }
        Value::Object(members) => {
            for (name, member) in members {
                let dot = if at.is_empty() { "" } else { "." };
                shape(member, &format!("{at}{dot}{name}"), into);
            }
        }
        _ => {}
    }
}

fn shape_of(document: ReadDocument) -> Value {
    let mut members = BTreeMap::new();
    for value in emit(document) {
        shape(&value, "", &mut members);
    }
    // An author's own value is any JSON.
    for (path, kinds) in &mut members {
        if path.ends_with("extraFrontmatter.*") {
            *kinds = BTreeSet::from(["any"]);
        }
    }
    members
        .into_iter()
        .map(|(path, kinds)| {
            let kinds: Vec<&str> = kinds.into_iter().collect();
            (path, json!(kinds.join("|")))
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

fn repo_file(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Why `document`'s record does not hold, if it does not.
fn problem(recorded: Option<&Value>, version: &str, now: &Value) -> Option<String> {
    let Some(recorded) = recorded else {
        return Some("it has no recorded shape".to_string());
    };
    let was = &recorded["members"];
    let same_version = recorded["documentVersion"] == version;
    if was == now {
        return (!same_version).then(|| {
            format!("its version is {version} and its record is for another: record it again")
        });
    }
    let empty = serde_json::Map::new();
    let (was, now) = (
        was.as_object().unwrap_or(&empty),
        now.as_object().unwrap_or(&empty),
    );
    let changed: Vec<String> = was
        .keys()
        .chain(now.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|k| was.get(*k) != now.get(*k))
        .map(|k| {
            let show = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("absent").to_owned();
            format!("{k}: {} -> {}", show(was.get(k)), show(now.get(k)))
        })
        .collect();
    Some(format!(
        "{}: {}",
        if same_version {
            "its shape changed and its version did not (spec 254 §3.3)"
        } else {
            "its version moved: record the new shape"
        },
        changed.join(", ")
    ))
}

#[test]
fn a_shape_and_its_version_move_together() {
    let file = repo_file("crates/spec-spine-core/tests/fixtures/read-documents/shapes.json");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|_| "{}".to_string());
    let recorded: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let update = std::env::var_os("UPDATE_READ_SHAPES").is_some();

    let mut next = serde_json::Map::new();
    let mut problems = Vec::new();
    for document in ReadDocument::ALL {
        let (name, version, now) = (document.name(), document.version(), shape_of(*document));
        let old = recorded.get(name);
        if let Some(why) = problem(old, version, &now) {
            // A new version, or a new document, may be recorded. The same
            // version with another shape may not.
            let moved = old.is_none_or(|r| r["documentVersion"] != version);
            if !(update && moved) {
                problems.push(format!("{name}: {why}"));
            }
        }
        next.insert(
            name.to_string(),
            json!({ "documentVersion": version, "members": now }),
        );
    }
    problems.extend(
        recorded
            .keys()
            .filter(|name| !next.contains_key(*name))
            .map(|name| format!("{name}: recorded, and no such document")),
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    if update {
        let text = serde_json::to_string_pretty(&next).unwrap() + "\n";
        std::fs::write(&file, text).unwrap();
    }
}

/// The comparison above can fail, in each of the ways it is meant to.
#[test]
fn each_disagreement_is_reported() {
    let shape = json!({ "a": "string" });
    let wider = json!({ "a": "string", "b": "number" });
    let recorded = json!({ "documentVersion": "1.0.0", "members": shape });
    let why = |version: &str, now: &Value| problem(Some(&recorded), version, now);

    assert_eq!(why("1.0.0", &shape), None);
    let changed = why("1.0.0", &wider).unwrap();
    assert!(changed.contains("its version did not"), "{changed}");
    assert!(changed.contains("b: absent -> number"), "{changed}");
    let retyped = why("1.0.0", &json!({ "a": "null|string" })).unwrap();
    assert!(retyped.contains("a: string -> null|string"), "{retyped}");
    assert!(
        why("1.1.0", &shape)
            .unwrap()
            .contains("record is for another")
    );
    assert!(why("1.1.0", &wider).unwrap().contains("record the new"));
    assert!(
        problem(None, "1.0.0", &shape)
            .unwrap()
            .contains("no recorded")
    );
}

#[test]
fn every_document_carries_both_versions() {
    let mut names = BTreeSet::new();
    for document in ReadDocument::ALL {
        assert!(names.insert(document.name()), "{document:?}: a name twice");
        let version = document.version();
        assert!(
            types::version::parse_semver(version).is_some_and(|(major, _, _)| major >= 1),
            "{document:?}: {version}"
        );
        for value in emit(*document) {
            assert_eq!(value["documentVersion"], version, "{document:?}");
            assert_eq!(value["schemaVersion"], READ_SCHEMA_VERSION, "{document:?}");
        }
    }
    assert_eq!(
        ReadDocument::RegistryTraceability.version(),
        TRACEABILITY_SCHEMA_VERSION
    );
}

/// §3.6: the page a consumer reads lists every document at its version.
#[test]
fn the_page_states_each_documents_version() {
    let page = std::fs::read_to_string(repo_file("docs/schema-versioning.md")).unwrap();
    let stated: Vec<&str> = page
        .lines()
        .skip_while(|l| !l.starts_with("| Read document |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .collect();
    let emitted: Vec<String> = ReadDocument::ALL
        .iter()
        .map(|d| format!("| `{}` | `{}` |", d.name(), d.version()))
        .collect();
    assert_eq!(stated, emitted);
}
