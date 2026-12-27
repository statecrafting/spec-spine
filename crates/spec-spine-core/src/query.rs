//! The query capability (spec 002): typed, read-only access over a loaded
//! registry. Because `Registry` is defined in `spec-spine-types`, these are free
//! functions rather than inherent methods (the orphan rule), but the surface is
//! the same: list / show / status_report / relationships / plan, plus
//! `load_registry`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use spec_spine_types::{
    CodebaseIndex, Config, Error, INDEX_SCHEMA_VERSION, Implementation, REGISTRY_SCHEMA_VERSION,
    Registry, RegistrySpecShard, Severity, SpecRecord, Status, Violation, parse_semver,
};

/// Parse `registry.json` bytes into a typed [`Registry`], rejecting an unknown
/// MAJOR schema version (the versioning policy: a build understands its own
/// MAJOR line only).
pub fn load_registry(bytes: &[u8]) -> Result<Registry, Error> {
    let registry: Registry = serde_json::from_slice(bytes)
        .map_err(|e| Error::Schema(format!("invalid registry.json: {e}")))?;
    reject_unknown_major("registry", &registry.spec_version, REGISTRY_SCHEMA_VERSION)?;
    Ok(registry)
}

/// The content hash the committed registry shard records for one spec (spec
/// 048 §3.3): SHA-256 over that spec's `spec.md` under the corpus's
/// normalization, which is the registry's only hashed input.
///
/// **Read, never recomputed.** `registry` is the read-side view of what was
/// committed, and a `show` that hashed `spec.md` afresh would report a value
/// the ledger does not hold, silently repairing a staleness that
/// `compile --check` exists to reveal.
///
/// `None` when no shard exists for the id, so a caller that already resolved
/// the record can report the rest of it rather than failing.
///
/// It is deliberately **not** the index's per-spec shard hash, which
/// additionally folds span-backing source files and the global-inputs scalar. A
/// consumer pinning "has this spec's text changed" wants this one; a consumer
/// asking "has anything this spec depends on changed" wants the other and a
/// different question.
pub fn shard_content_hash(
    cfg: &Config,
    repo_root: &Path,
    spec_id: &str,
) -> Result<Option<String>, Error> {
    let path = crate::compile::registry_dir(cfg, repo_root)
        .join("by-spec")
        .join(format!("{spec_id}.json"));
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io(format!("read {}: {e}", path.display()))),
    };
    let shard: RegistrySpecShard = serde_json::from_slice(&bytes)
        .map_err(|e| Error::Schema(format!("invalid registry shard {spec_id}: {e}")))?;
    Ok(Some(shard.shard_hash))
}

/// Parse `index.json` bytes into a typed [`CodebaseIndex`], rejecting an unknown
/// MAJOR schema version. The index-side overlay seam.
pub fn load_index(bytes: &[u8]) -> Result<CodebaseIndex, Error> {
    let index: CodebaseIndex = serde_json::from_slice(bytes)
        .map_err(|e| Error::Schema(format!("invalid index.json: {e}")))?;
    reject_unknown_major("index", &index.schema_version, INDEX_SCHEMA_VERSION)?;
    Ok(index)
}

fn reject_unknown_major(what: &str, found: &str, ours: &str) -> Result<(), Error> {
    let (want_major, ..) = parse_semver(ours).expect("our own version constant is semver");
    let (got_major, ..) = parse_semver(found)
        .ok_or_else(|| Error::Schema(format!("{what} schemaVersion '{found}' is not semver")))?;
    if got_major != want_major {
        return Err(Error::Schema(format!(
            "{what} schema MAJOR {got_major} is unsupported (this build understands {want_major}.x)"
        )));
    }
    Ok(())
}

/// Filter for [`list`]. Extend additively as needs grow. Every set member
/// narrows the result, so the filters intersect (spec 207 §3.4).
#[derive(Debug, Default, Clone)]
pub struct ListFilter {
    pub status: Option<Status>,
    /// Spec 207 §3.1: keep the specs whose frontmatter `implementation`
    /// equals this value. A spec with no value matches no state.
    pub implementation: Option<Implementation>,
    /// Spec 207 §3.2: keep the specs for which `verify <id>` would run at
    /// least one command, resolved through `amendsVerification`.
    pub has_acceptance: bool,
}

/// Specs matching `filter`, in registry (id) order.
pub fn list<'a>(registry: &'a Registry, filter: &ListFilter) -> Vec<&'a SpecRecord> {
    let sources = filter.has_acceptance.then(|| acceptance_sources(registry));
    let declares: BTreeMap<&str, bool> = registry
        .specs
        .iter()
        .map(|s| (s.id.as_str(), s.declares_acceptance))
        .collect();
    registry
        .specs
        .iter()
        .filter(|s| filter.status.is_none_or(|st| s.status == st))
        .filter(|s| {
            filter
                .implementation
                .is_none_or(|want| s.implementation == Some(want))
        })
        .filter(|s| {
            let Some(sources) = &sources else {
                return true;
            };
            let from = sources.get(&s.id).map_or(s.id.as_str(), String::as_str);
            declares.get(from).copied().unwrap_or(false)
        })
        .collect()
}

/// Spec 207 §3.2: for each spec whose `## Verification` block another spec
/// replaces, the id of the spec whose block `verify <id>` runs. A spec absent
/// from the map answers from its own block.
///
/// The chain is the one `verify` follows (spec 082 3.2, transitively as spec
/// 153 3.2 does), by the same code: the holder rule and the chain walk live in
/// [`crate::verify`], and this reads their inputs from the compiled records
/// instead of from spec text, so the answer comes from the committed ledger
/// (207 D-1). Pure.
pub fn acceptance_sources(registry: &Registry) -> BTreeMap<String, String> {
    let mut records: Vec<&SpecRecord> = registry.specs.iter().collect();
    records.sort_by(|a, b| a.id.cmp(&b.id));
    let holders = crate::verify::holders_from(
        records
            .iter()
            .map(|r| (r.id.as_str(), r.status, r.amends_verification.as_slice())),
    );
    records
        .iter()
        .filter_map(|r| {
            crate::verify::follow_holders(&holders, &r.id).map(|from| (r.id.clone(), from))
        })
        .collect()
}

/// The `--ids-only` projection of [`list`] (spec 009 §3.1): the same filter and
/// order, reduced to bare spec ids.
pub fn list_ids<'a>(registry: &'a Registry, filter: &ListFilter) -> Vec<&'a str> {
    list(registry, filter)
        .iter()
        .map(|s| s.id.as_str())
        .collect()
}

/// One spec by id, or [`Error::NotFound`].
pub fn show<'a>(registry: &'a Registry, id: &str) -> Result<&'a SpecRecord, Error> {
    // Spec 067 3.1: the short form resolves here as it does at every other
    // argument, against the set this verb already reads. The registry answers
    // from the ledger and `query_json` is handed registry text and nothing
    // else, so no other set is available to it (067 3.2, D-3).
    let resolved = crate::spec_id::resolve_spec_id(id, registry.specs.iter().map(|s| &s.id))?;
    registry
        .specs
        .iter()
        .find(|s| s.id == resolved)
        .ok_or_else(|| crate::spec_id::no_match(id))
}

/// One resolved obligation (spec 106 §3.6): the spec it belongs to, the
/// obligation as compiled, and the digest of the section its anchor names.
///
/// No `contentHash` here: this is computed from registry text alone, which
/// does not carry one. The CLI adds it from the committed shard, as `show`
/// does (spec 048 §3.3).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObligationView<'a> {
    pub spec: &'a str,
    pub spec_path: &'a str,
    pub obligation: &'a spec_spine_types::Obligation,
    pub section_digest: Option<&'a str>,
}

/// Resolve a qualified `<spec-id>#<obligation-id>` reference (spec 106 §3.6).
///
/// An unqualified reference is refused as a usage error (exit 3) and is
/// never resolved against any spec. The spec half follows the one spec-id
/// policy (spec 084); an unknown spec or obligation is [`Error::NotFound`].
pub fn obligation<'a>(
    registry: &'a Registry,
    reference: &str,
) -> Result<ObligationView<'a>, Error> {
    let (spec_part, ob_id) =
        spec_spine_types::split_obligation_ref(reference).ok_or_else(|| {
            Error::Usage(format!(
                "'{reference}' is not a qualified obligation reference: a qualified form \
             <spec-id>#<obligation-id> is required, and an unqualified id is never \
             resolved against a spec"
            ))
        })?;
    let spec = show(registry, spec_part)?;
    let ob = spec
        .obligations
        .iter()
        .find(|o| o.id == ob_id)
        .ok_or_else(|| {
            Error::NotFound(format!(
                "spec '{}' declares no obligation '{ob_id}'",
                spec.id
            ))
        })?;
    Ok(ObligationView {
        spec: &spec.id,
        spec_path: &spec.spec_path,
        obligation: ob,
        section_digest: spec.section_digests.get(&ob.anchor).map(String::as_str),
    })
}

/// Counts of specs by status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusReport {
    pub total: usize,
    pub draft: usize,
    pub approved: usize,
    pub superseded: usize,
    pub retired: usize,
}

/// The `--nonzero-only` projection of a [`StatusReport`] (spec 009 §3.2):
/// zero-count statuses are omitted from serialization; `total` always
/// serializes and still reflects the whole corpus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusReportNonzero {
    pub total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approved: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired: Option<usize>,
}

impl StatusReport {
    /// Project to the `--nonzero-only` form.
    pub fn nonzero_only(&self) -> StatusReportNonzero {
        let keep = |n: usize| (n > 0).then_some(n);
        StatusReportNonzero {
            total: self.total,
            draft: keep(self.draft),
            approved: keep(self.approved),
            superseded: keep(self.superseded),
            retired: keep(self.retired),
        }
    }
}

/// Tally specs by status.
pub fn status_report(registry: &Registry) -> StatusReport {
    let mut r = StatusReport {
        total: registry.specs.len(),
        draft: 0,
        approved: 0,
        superseded: 0,
        retired: 0,
    };
    for spec in &registry.specs {
        match spec.status {
            Status::Draft => r.draft += 1,
            Status::Approved => r.approved += 1,
            Status::Superseded => r.superseded += 1,
            Status::Retired => r.retired += 1,
        }
    }
    r
}

/// The relationship neighborhood of a spec: its outgoing id-edges and the
/// incoming edges that target it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipView {
    pub id: String,
    // outgoing
    pub depends_on: Vec<String>,
    pub supersedes: Vec<String>,
    pub amends: Vec<String>,
    // incoming (computed by scanning the corpus)
    pub superseded_by: Vec<String>,
    pub amended_by: Vec<String>,
    pub depended_on_by: Vec<String>,
}

/// Build the relationship view for `id`, or [`Error::NotFound`].
pub fn relationships(registry: &Registry, id: &str) -> Result<RelationshipView, Error> {
    let spec = show(registry, id)?;
    // Spec 067 3.3: every value derived from the id after resolution comes from
    // the **resolved** id. `show` already resolved; comparing the raw argument
    // here is the partial fix 067 1.3 describes, which prints a spec's outgoing
    // edges and an empty `depended_on_by` at exit 0. A wrong answer at exit 0
    // is worse than the refusal it replaced.
    let id = spec.id.as_str();
    let incoming = |pick: fn(&SpecRecord) -> &Vec<String>| -> Vec<String> {
        registry
            .specs
            .iter()
            .filter(|other| pick(other).iter().any(|t| t == id))
            .map(|other| other.id.clone())
            .collect()
    };
    // `supersedes` carries structured items (spec 018); the relationship view
    // is id-only, so project each item to its predecessor id.
    let superseded_by: Vec<String> = registry
        .specs
        .iter()
        .filter(|other| other.supersedes.iter().any(|x| x.spec() == id))
        .map(|other| other.id.clone())
        .collect();
    Ok(RelationshipView {
        id: spec.id.clone(),
        depends_on: spec.depends_on.clone(),
        supersedes: spec
            .supersedes
            .iter()
            .map(|x| x.spec().to_string())
            .collect(),
        amends: spec.amends.clone(),
        superseded_by,
        amended_by: incoming(|s| &s.amends),
        depended_on_by: incoming(|s| &s.depends_on),
    })
}

// ===== spec 035: `registry plan` =====

/// One unfinished dependency, with the state that makes it a blocker.
///
/// `state` is the blocker's `implementation` value, or the literal `unresolved`
/// for a `depends_on` target absent from the registry. It is not decoration: a
/// `deferred` blocker appears in neither output set while still blocking, so
/// without its state that entry would name a spec the reader can find nowhere
/// else in the document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocker {
    pub id: String,
    pub state: String,
}

/// A spec that cannot be scheduled yet, and every reason why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedSpec {
    pub id: String,
    /// The spec's title, joined from the same registry the plan was computed
    /// from (spec 053 §3.1). Additive on this object; a consumer that ignored
    /// it before still parses.
    pub title: String,
    pub blocked_by: Vec<Blocker>,
}

/// A schedulable spec on the ready set (spec 053 §3.3).
///
/// Ready entries were bare id strings, so this is a **breaking** shape change,
/// and the right one: a parallel `readyTitles` array to be zipped by position
/// is exactly the shape that generates the join code this spec exists to
/// delete, and the asymmetry with `blocked` (objects on one side, strings on
/// the other) is already something consumers work around.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadySpec {
    pub id: String,
    pub title: String,
    /// The spec's `status` as the registry records it, verbatim (spec 102).
    /// Reported, never consulted: membership and order are decided before it
    /// is read, and a consumer's approval rule stays the consumer's (spec 101).
    pub status: String,
}

/// The scheduling projection: what can be worked on now, and what cannot.
///
/// **Both sets are ordered, and both orderings are part of the contract.**
/// `ready` is topological over `depends_on` with ties by ascending id;
/// `blocked` is ascending id, and each entry's `blocked_by` follows that spec's
/// own authored `depends_on` order. Spec 035 3.2 requires the report to be a
/// pure function of the corpus rather than of a hash-map iteration order, and
/// that covers the whole document: a `--json` consumer diffing `blocked` across
/// runs is relying on a stated guarantee, not on the `BTreeMap` that happens to
/// produce it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub ready: Vec<ReadySpec>,
    pub blocked: Vec<BlockedSpec>,
    /// Specs in neither set: the corpus has moved past them (`superseded`,
    /// `retired`) or someone already answered "should this be scheduled" with
    /// no (`complete`, `n-a`, `deferred`).
    ///
    /// Reported because otherwise the two counts do not add up to the corpus
    /// and a reader cannot tell whether the missing specs were excluded or
    /// lost (spec 053 §3.1).
    pub not_schedulable: usize,
    /// Territory specs have declared they intend to own and have not written
    /// yet (spec 063 §3.6).
    ///
    /// Reported as a **declared state** rather than derived from a suppressed
    /// diagnostic: §3.2 removes the `W-001` a planned unit used to produce, so
    /// a consumer that read the diagnostics band would now see nothing at all.
    /// This is the read the flag exists to unblind: before it, `plan` could
    /// only see the past.
    ///
    /// Omitted when empty, so a corpus using no planned units emits exactly
    /// what it did before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planned: Vec<PlannedTerritory>,
    /// Pairs on the ready set that claim the same territory (spec 072 §3.3).
    ///
    /// Readiness is computed from `depends_on` alone, so two specs with no edge
    /// between them are both offered even when they land in the same files.
    /// A consumer fanning `ready` out needs this field to know which of those
    /// dispatches collide.
    ///
    /// Ordered by first id then second, each pair ascending, units sorted
    /// (§3.5). Omitted when empty, so a corpus with no overlapping ready pair
    /// emits what it did before (§3.6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlaps: Vec<Overlap>,
}

/// Two ready specs that claim the same territory (spec 072).
///
/// A **report, never a clearance**. The pair is evidence that two specs land in
/// the same place; an absent pair is not evidence that they do not. Disjoint
/// frontmatter still shares a lockfile, a regenerated shard tree and any API
/// one of them consumes, and none of those is declared anywhere (072 §1.3).
/// There is deliberately no `safe` field, because there is nothing to put in
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    /// The two ids, ascending. A pair, not a direction: neither spec is the
    /// subject and the report suggests no order between them.
    pub specs: [String; 2],
    /// Every unit identity string taking part in the collision, from either
    /// side, sorted (072 §3.3, §3.5). A subtree claim and the file it covers
    /// intersect without being the same string, so both appear.
    pub units: Vec<String>,
}

/// One spec's planned territory: what it has said it will own (spec 063).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedTerritory {
    pub id: String,
    pub title: String,
    /// The planned units, as the identity strings a reader recognizes
    /// (`file:src/a.rs`), in the spec's own declaration order.
    pub units: Vec<String>,
}

impl Plan {
    /// The single pick: the first element of `ready` (spec 053 §3.2).
    ///
    /// A projection, never a second selection. The first element of the
    /// topological order is already the defined pick; this names it so callers
    /// stop re-deriving what "first" means, and if the ordering contract ever
    /// changes it changes in one place and this follows.
    pub fn next(&self) -> Option<&ReadySpec> {
        self.ready.first()
    }
}

/// A status spelled exactly as the registry serializes it (spec 102), so the
/// plan document and a registry shard can never disagree about the word. The
/// match is exhaustive on purpose: a new `Status` variant fails to compile here
/// rather than reaching a consumer as an empty string, and
/// `status_str_matches_the_registry_spelling` pins each arm to serde's.
fn status_str(status: Status) -> &'static str {
    match status {
        Status::Draft => "draft",
        Status::Approved => "approved",
        Status::Superseded => "superseded",
        Status::Retired => "retired",
    }
}

/// Partition the corpus into the ready set and the blocked set (spec 035).
///
/// **This answers what is *claimed*, never what is done.** `implementation` is
/// self-declared and no gate verifies that a spec marked `complete` has any
/// implemented code, so `plan` is the correct input to scheduling and the wrong
/// input to acceptance. A scheduler that reads a claim and an adjudicator that
/// verifies one must stay different mechanisms, or the claim becomes its own
/// proof.
///
/// A spec is **excluded** from both sets when the corpus has moved past it
/// (`status` `superseded` or `retired`) or when someone has already answered
/// "should this be scheduled" with no (`implementation` `complete`, `n-a` or
/// `deferred`). An absent `implementation` takes its answer from `status`
/// (spec 042): on a `draft` it reads as `pending`, because an unstated
/// intention is the same input to a scheduler as a stated intention to start;
/// on anything ratified it reads as settled, which is what the gate already
/// concludes about the same key (038 3.1, 041 3.1) and what keeps a bootstrap
/// spec that owns no code from being offered as ready forever.
///
/// Returns [`Error::Validation`] naming the path if `depends_on` contains a
/// cycle. Spec 030 refuses one at compile time, so a registry that exists is
/// acyclic; this guards a hand-edited shard or one written by another tool
/// version, and it terminates rather than looping or truncating.
///
/// That unreachability holds only while both walks cover the same specs.
/// `compile` passes every record to its detector with no `status` filter, and
/// this walks every entry in the registry, so the two agree today; nothing in
/// either function enforces the pairing, which is why
/// `plan_and_compile_agree_on_a_cycle_among_retired_specs` asserts it. If
/// `compile`'s check were ever scoped to active specs, `plan` would begin
/// refusing corpora `compile` accepts, and that test is what would catch it.
pub fn plan(registry: &Registry) -> Result<Plan, Error> {
    let by_id: BTreeMap<&str, &SpecRecord> =
        registry.specs.iter().map(|s| (s.id.as_str(), s)).collect();

    if let Some(cycle) = find_cycle(&by_id) {
        return Err(Error::Validation(vec![Violation::new(
            "V-014",
            Severity::Error,
            format!(
                "depends_on cycle refuses scheduling: {}",
                cycle.join(" -> ")
            ),
        )]));
    }

    let mut ready: Vec<&str> = Vec::new();
    let mut blocked: Vec<BlockedSpec> = Vec::new();
    let mut not_schedulable = 0usize;

    // `by_id` is a BTreeMap, so this walks ids in ascending order and both
    // output vectors are built deterministically without a later sort.
    for (id, spec) in &by_id {
        if !schedulable(spec) {
            not_schedulable += 1;
            continue;
        }
        let blocked_by: Vec<Blocker> = spec
            .depends_on
            .iter()
            .filter_map(|dep| {
                blocker_state(&by_id, dep).map(|state| Blocker {
                    id: dep.clone(),
                    state,
                })
            })
            .collect();
        if blocked_by.is_empty() {
            ready.push(id);
        } else {
            blocked.push(BlockedSpec {
                id: (*id).to_string(),
                title: spec.title.clone(),
                blocked_by,
            });
        }
    }

    Ok(Plan {
        // Titles joined from the same registry the plan was computed from: no
        // second load and no second call, which is the forty lines of Python
        // adopters kept writing.
        ready: topological(&ready, &by_id)
            .into_iter()
            .map(|id| {
                let spec = by_id.get(id.as_str());
                ReadySpec {
                    title: spec.map(|s| s.title.clone()).unwrap_or_default(),
                    status: spec
                        .map(|s| status_str(s.status).to_string())
                        .unwrap_or_default(),
                    id,
                }
            })
            .collect(),
        blocked,
        not_schedulable,
        // Spec 063 §3.6, over every spec rather than the ready set alone: a
        // blocked spec's planned territory is exactly what a reader wants when
        // deciding what unblocking it would cost.
        planned: registry
            .specs
            .iter()
            .filter_map(|spec| {
                let units: Vec<String> = planned_units(spec);
                (!units.is_empty()).then(|| PlannedTerritory {
                    id: spec.id.clone(),
                    title: spec.title.clone(),
                    units,
                })
            })
            .collect(),
        // Spec 072 §3.4: over the ready set only. A blocked spec is not a
        // fan-out candidate, so a collision with one is not a fact about this
        // dispatch.
        overlaps: ready_overlaps(&ready, &by_id),
    })
}

/// Every pair on the ready set that claims the same territory (spec 072).
///
/// Quadratic in the ready set, which is the right complexity for a set whose
/// whole purpose is to be small enough for a person to read.
fn ready_overlaps(ready: &[&str], by_id: &BTreeMap<&str, &SpecRecord>) -> Vec<Overlap> {
    // `ready` arrives in topological order; the report's order is its own
    // (§3.5), so sort the ids before pairing rather than inheriting a schedule.
    let mut ids: Vec<&str> = ready.to_vec();
    ids.sort_unstable();

    let mut out = Vec::new();
    for (i, a) in ids.iter().enumerate() {
        for b in ids.iter().skip(i + 1) {
            let (Some(sa), Some(sb)) = (by_id.get(a), by_id.get(b)) else {
                continue;
            };
            let ua = owned_units(sa);
            let ub = owned_units(sb);
            let mut shared: Vec<String> = Vec::new();
            for x in &ua {
                for y in &ub {
                    if units_intersect(x, y) {
                        // The identity of the *claim* on each side. Both are
                        // recorded because a subtree claim and the file inside
                        // it are different declarations, and a reader chasing
                        // the collision needs to see which one each spec made.
                        shared.push(unit_identity(x));
                        shared.push(unit_identity(y));
                    }
                }
            }
            if shared.is_empty() {
                continue;
            }
            shared.sort();
            shared.dedup();
            out.push(Overlap {
                specs: [(*a).to_string(), (*b).to_string()],
                units: shared,
            });
        }
    }
    out
}

/// Every unit a spec claims, over the ownership-bearing edges (spec 072 §3.1).
///
/// `references` is absent by construction: spec 031 made it non-owning, the
/// coupling gate ignores it, and an overlap computed from it would report a
/// collision between two specs that merely read the same document.
///
/// A `planned` unit (spec 063) counts. A spec that has declared territory it
/// has not written yet is exactly the one most likely to collide with a spec
/// that has.
pub(crate) fn owned_units(spec: &SpecRecord) -> Vec<&spec_spine_types::Unit> {
    let mut out: Vec<&spec_spine_types::Unit> = Vec::new();
    out.extend(spec.establishes.iter());
    out.extend(spec.extends.iter().filter_map(|i| i.unit.as_ref()));
    out.extend(spec.refines.iter().filter_map(|i| i.unit.as_ref()));
    out.extend(spec.supersedes.iter().filter_map(|i| match i {
        spec_spine_types::SupersedeItem::Scoped(sc) => sc.unit.as_ref(),
        _ => None,
    }));
    out.extend(spec.co_authority.iter().map(|i| &i.unit));
    out.extend(spec.constrains.iter().filter_map(|i| i.unit.as_ref()));
    out
}

/// The path a unit denotes, when it denotes one (spec 072 §3.2).
///
/// A `section` answers with its file: two anchors in one file are not the same
/// bytes, but they are the same file, and this report is a lower bound on
/// collision rather than a diff.
pub(crate) fn unit_path(unit: &spec_spine_types::Unit) -> Option<&str> {
    use spec_spine_types::Unit;
    match unit {
        Unit::File { path, .. } | Unit::Directory { path, .. } => Some(path),
        Unit::Section { file, .. } => Some(file),
        Unit::Symbol { .. } | Unit::Crate { .. } | Unit::Module { .. } => None,
    }
}

/// The id a unit denotes, when it denotes one rather than a path.
fn unit_ident(unit: &spec_spine_types::Unit) -> Option<&str> {
    use spec_spine_types::Unit;
    match unit {
        Unit::Symbol { id, .. } | Unit::Crate { id, .. } | Unit::Module { id, .. } => Some(id),
        _ => None,
    }
}

/// Whether two paths name territory that intersects (spec 072 §3.2).
///
/// Equal, or one denotes a subtree containing the other. A trailing `/` is the
/// subtree marker the `file` shorthand already uses, and a `directory` unit is
/// always a subtree whether or not its path carries one.
fn paths_intersect(a: &str, b: &str, a_subtree: bool, b_subtree: bool) -> bool {
    if a == b {
        return true;
    }
    let covers = |dir: &str, other: &str| {
        let prefix = if dir.ends_with('/') {
            dir.to_string()
        } else {
            format!("{dir}/")
        };
        other.starts_with(&prefix)
    };
    (a_subtree && covers(a, b)) || (b_subtree && covers(b, a))
}

/// Whether two units claim intersecting territory (spec 072 §3.2).
///
/// Path-bearing units compare by path; identity-bearing units compare by exact
/// id. **Across the two groups there is no comparison**: deciding whether a
/// symbol lies in a file needs the index's resolution, which `plan` does not
/// read, and guessing would put a claim in the report that the corpus cannot
/// support.
fn units_intersect(a: &spec_spine_types::Unit, b: &spec_spine_types::Unit) -> bool {
    use spec_spine_types::Unit;
    let subtree = |u: &Unit| match u {
        Unit::Directory { .. } => true,
        Unit::File { path, .. } => path.ends_with('/'),
        _ => false,
    };
    match (unit_path(a), unit_path(b)) {
        (Some(pa), Some(pb)) => paths_intersect(pa, pb, subtree(a), subtree(b)),
        (None, None) => match (unit_ident(a), unit_ident(b)) {
            (Some(ia), Some(ib)) => ia == ib,
            _ => false,
        },
        _ => false,
    }
}

/// Every spec's planned territory as `<spec id>: <unit identity>` lines,
/// sorted (spec 063 §3.6).
///
/// Shared by `registry plan` and `index coverage` so the two reads cannot
/// disagree about what the corpus has declared.
pub fn planned_territory(registry: &Registry) -> Vec<String> {
    let mut out: Vec<String> = registry
        .specs
        .iter()
        .flat_map(|spec| {
            planned_units(spec)
                .into_iter()
                .map(move |u| format!("{}: {u}", spec.id))
        })
        .collect();
    out.sort();
    out
}

/// The identity strings of every unit a spec has marked planned, in its own
/// declaration order across the ownership-bearing edges.
fn planned_units(spec: &SpecRecord) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |u: &spec_spine_types::Unit| {
        if u.is_planned() {
            out.push(unit_identity(u));
        }
    };
    for u in &spec.establishes {
        push(u);
    }
    for i in &spec.extends {
        if let Some(u) = &i.unit {
            push(u);
        }
    }
    for i in &spec.refines {
        if let Some(u) = &i.unit {
            push(u);
        }
    }
    for i in &spec.supersedes {
        if let spec_spine_types::SupersedeItem::Scoped(sc) = i
            && let Some(u) = &sc.unit
        {
            push(u);
        }
    }
    for i in &spec.co_authority {
        push(&i.unit);
    }
    for i in &spec.constrains {
        if let Some(u) = &i.unit {
            push(u);
        }
    }
    out
}

/// A unit as the identity string a reader recognizes.
pub fn unit_identity(unit: &spec_spine_types::Unit) -> String {
    use spec_spine_types::Unit;
    match unit {
        Unit::File { path, .. } => format!("file:{path}"),
        Unit::Section { file, anchor, .. } => format!("section:{file}#{anchor}"),
        Unit::Symbol { id, .. } => format!("symbol:{id}"),
        Unit::Directory { path, .. } => format!("directory:{path}"),
        Unit::Crate { id, .. } => format!("crate:{id}"),
        Unit::Module { id, .. } => format!("module:{id}"),
    }
}

/// Whether this spec should be offered to a scheduler at all.
///
/// `deferred` sits beside `complete` here, and the two carry opposite
/// information about whether work remains, so the reason is worth stating.
/// `plan` does not ask "is this finished", it asks "should this be scheduled",
/// and to both the answer is no. `deferred` is the one value in the enum that is
/// a **decision** rather than a report: someone looked at the spec and took it
/// off the schedule. Offering it anyway would overrule that, and quietly
/// returning it to `ready` when a dependency landed would make deferral expire
/// on its own, which is not what deferring something means.
///
/// An absent key is not a fifth value with its own row. It defers to `status`
/// (spec 042): `draft` + absent is schedulable, exactly as `draft` + `pending`
/// is; anything else + absent is settled and is not offered. The alternative,
/// reading absence as `pending` regardless of `status`, made `plan` disagree
/// with `index` about the same spec and offered every `init`-scaffolded
/// bootstrap spec as the one ready item in an otherwise finished corpus.
fn schedulable(spec: &SpecRecord) -> bool {
    if matches!(spec.status, Status::Superseded | Status::Retired) {
        return false;
    }
    match spec.implementation {
        Some(Implementation::Complete | Implementation::Na | Implementation::Deferred) => false,
        Some(Implementation::Pending | Implementation::InProgress) => true,
        None => spec.status == Status::Draft,
    }
}

/// The state of `dep` if it blocks, or `None` if it is finished.
///
/// A dependency is finished only when its `implementation` is `complete` or
/// `n-a`, or when the key is absent on a spec that is not a `draft` (spec 042:
/// an absent key defers to `status`, and a ratified spec with nothing to say
/// about its implementation is settled, the same reading `index` gives it). A
/// target absent from the registry blocks as `unresolved`: a dangling
/// dependency is a corpus defect, and reading "the blocker does not exist" as
/// "the blocker is satisfied" would hand out work in an order the corpus does
/// not sanction.
fn blocker_state(by_id: &BTreeMap<&str, &SpecRecord>, dep: &str) -> Option<String> {
    let Some(spec) = by_id.get(dep) else {
        return Some("unresolved".to_string());
    };
    match spec.implementation {
        Some(Implementation::Complete | Implementation::Na) => None,
        Some(Implementation::InProgress) => Some("in-progress".to_string()),
        Some(Implementation::Deferred) => Some("deferred".to_string()),
        Some(Implementation::Pending) => Some("pending".to_string()),
        None if spec.status == Status::Draft => Some("pending".to_string()),
        None => None,
    }
}

/// The ready set in topological order over `depends_on`, ties by ascending id.
///
/// Kahn's algorithm with an id-ordered frontier, which is what makes the output
/// a pure function of the corpus rather than of a hash-map iteration order.
///
/// Under the current partition this is **equivalent to sorting by id**, and the
/// walk provides no ordering guarantee a `sort()` would not: the ready set
/// contains no edges among its own members, because a spec depending on an
/// unfinished spec is blocked rather than ready and a finished one is excluded,
/// so every member's restricted dependency set is empty and all of them enter
/// the frontier at once. `plan_ready_set_has_no_internal_edges` pins that.
///
/// It is kept rather than replaced by the sort because the degeneracy is a
/// property of `schedulable` and `blocker_state`, not of this function: a later
/// change to either could introduce an intra-set edge, and the walk is what
/// keeps that from silently emitting a dependent before its dependency.
fn topological(ready: &[&str], by_id: &BTreeMap<&str, &SpecRecord>) -> Vec<String> {
    let members: BTreeSet<&str> = ready.iter().copied().collect();
    let mut remaining: BTreeMap<&str, BTreeSet<&str>> = members
        .iter()
        .map(|id| {
            let deps = by_id[id]
                .depends_on
                .iter()
                .map(String::as_str)
                .filter(|d| members.contains(d))
                .collect();
            (*id, deps)
        })
        .collect();

    let mut out: Vec<String> = Vec::with_capacity(members.len());
    while !remaining.is_empty() {
        // Ascending id among everything currently unblocked: the tiebreak.
        let Some(next) = remaining
            .iter()
            .find(|(_, deps)| deps.is_empty())
            .map(|(id, _)| *id)
        else {
            // Unreachable: `plan` refused a cycle before calling this, and the
            // restriction to `members` cannot create one. Emitting the rest in
            // id order beats looping if the invariant is ever broken elsewhere.
            debug_assert!(false, "topological: no unblocked spec but work remains");
            out.extend(remaining.keys().map(|id| (*id).to_string()));
            break;
        };
        remaining.remove(next);
        for deps in remaining.values_mut() {
            deps.remove(next);
        }
        out.push(next.to_string());
    }
    out
}

/// The first `depends_on` cycle reachable in the graph, as the path that closes
/// it, or `None` when the graph is acyclic.
///
/// Colouring DFS over ids in ascending order, so the cycle reported for a given
/// registry is always the same one. Unvisited is absence from `colour` rather
/// than a third variant, so the map holds only what the walk has reached.
///
/// The walk carries its own stack rather than recursing. This runs only on
/// input `compile` refuses to emit, which is precisely the input that may be
/// arbitrarily malformed: a recursive walk over a hand-edited shard with a long
/// enough chain overflows the stack and aborts the process, which is a worse
/// outcome than the looping this guard exists to prevent, and one outside the
/// documented exit-code contract entirely.
fn find_cycle(by_id: &BTreeMap<&str, &SpecRecord>) -> Option<Vec<String>> {
    #[derive(Clone, Copy, PartialEq)]
    enum Colour {
        Grey,
        Black,
    }
    // One frame per spec being explored: the spec, and how far through its
    // `depends_on` list the walk has got.
    struct Frame<'a> {
        id: &'a str,
        next_dep: usize,
    }

    let mut colour: BTreeMap<&str, Colour> = BTreeMap::new();

    for root in by_id.keys() {
        if colour.contains_key(root) {
            continue;
        }
        let mut stack: Vec<Frame<'_>> = vec![Frame {
            id: root,
            next_dep: 0,
        }];
        colour.insert(root, Colour::Grey);

        while let Some(frame) = stack.last_mut() {
            let deps = &by_id[frame.id].depends_on;
            let Some(dep) = deps.get(frame.next_dep) else {
                // Every dependency explored: this spec is off the current path.
                colour.insert(frame.id, Colour::Black);
                stack.pop();
                continue;
            };
            frame.next_dep += 1;

            // A dangling dependency is not a cycle; `blocker_state` reports it.
            let Some((dep_id, _)) = by_id.get_key_value(dep.as_str()) else {
                continue;
            };
            match colour.get(dep_id) {
                // Re-entering a spec still on the path closes a cycle.
                Some(Colour::Grey) => {
                    // Grey means "on the current path", so the frame is always
                    // found. Asserted rather than trusted: the fallback would
                    // otherwise report a path starting at the wrong frame, and
                    // any cycle test still passes under that misattribution
                    // because the whole stack contains the cycle's ids.
                    let from = stack.iter().position(|f| f.id == *dep_id);
                    debug_assert!(from.is_some(), "grey node absent from the walk stack");
                    let from = from.unwrap_or(0);
                    let mut cycle: Vec<String> =
                        stack[from..].iter().map(|f| f.id.to_string()).collect();
                    cycle.push((*dep_id).to_string());
                    return Some(cycle);
                }
                Some(Colour::Black) => {}
                None => {
                    colour.insert(dep_id, Colour::Grey);
                    stack.push(Frame {
                        id: dep_id,
                        next_dep: 0,
                    });
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod status_spelling {
    use super::*;

    #[test]
    fn status_str_matches_the_registry_spelling() {
        for status in [
            Status::Draft,
            Status::Approved,
            Status::Superseded,
            Status::Retired,
        ] {
            assert_eq!(
                serde_json::to_value(status).unwrap(),
                serde_json::Value::String(status_str(status).to_string())
            );
        }
    }
}
