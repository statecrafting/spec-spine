//! The index capability (spec 004): code-as-source view + staleness + authorities.
//!
//! Pure function of `(config, file contents)`. Discovers packages, links code to
//! specs three ways, resolves the unit grammar (file / section / symbol /
//! directory / crate / module) to physical locations, and emits a deterministic
//! `index.json`. All discovery is
//! path-sorted before hashing and emission (watch-item 1).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use spec_spine_types::{
    CodebaseIndex, Config, Diagnostic, Diagnostics, Error, INDEX_SCHEMA_VERSION, Implementation,
    ImplementingPath, IndexBuild, IndexInputs, IndexPackageShard, IndexSpecShard, InputDigest,
    LayoutConfig, PackageKind, PackageRecord, Registry, ResolvedLocation, ResolvedUnit,
    SourceField, TraceMapping, TraceSource, Traceability, Unit, parse_frontmatter_with,
};

use crate::coverage::SOURCE_EXTS;
use crate::manifest;
use crate::pathutil::{is_excluded, rel_posix};
use crate::sections;
use crate::shard;
use crate::symbols::{Lookup, Namespace, Resolver};
use crate::{canonical_json, hash};

/// Resolver hard-error codes (`I-003`..`I-009`) that fail `index check`.
const BLOCKING_CODES: &[&str] = &[
    "I-003", "I-004", "I-005", "I-006", "I-007", "I-008", "I-009",
];

/// The result of an index run.
///
/// `index` + `json` are the aggregate in-memory view (the universal currency:
/// consumed by `attest`, the JSON facade, and the conformance test). `shards` is
/// the per-unit committed projection the CLI writes to disk (spec 022); it is a
/// pure reshaping of the same data, so the two never disagree.
pub struct IndexOutcome {
    pub index: CodebaseIndex,
    pub json: String,
    pub shards: IndexShardSet,
    /// The specs whose frontmatter declares `implementation: complete`.
    ///
    /// Spec 079 §3.4: a blocking resolution diagnostic against a spec that
    /// records the work as done is a contradiction worth naming, and the
    /// implementation axis is not on [`TraceMapping`] (only `spec_status` is),
    /// so it is carried out of the one place that already read the frontmatter
    /// rather than re-read from the corpus at the reporting layer.
    pub complete_specs: BTreeSet<String>,
}

/// The committed-form projection of an index: one shard per spec and one per
/// package (spec 022). Sorted (specs by id, packages by path) for determinism.
pub struct IndexShardSet {
    pub spec_shards: Vec<IndexSpecShard>,
    pub package_shards: Vec<IndexPackageShard>,
    /// The governance-inputs sidecar (spec 141), written as
    /// `codebase-index/inputs.json` beside the two shard directories.
    pub inputs: IndexInputs,
}

/// Index freshness relative to current inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    Fresh,
    Stale { expected: String, actual: String },
}

/// One error-tier resolution diagnostic, as data (spec 079 §3.2).
///
/// Every field a report needs is carried here rather than recovered from the
/// rendered line: the code, the spec that declared the claim, and the unit that
/// did not resolve. `unit` is `None` for the codes whose subject has no path
/// (`I-003` crate, `I-005` symbol, `I-008` module); `message` names it in all
/// seven cases, which is why it travels alongside instead of being reformatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockingClaim {
    /// The spec that declared the claim.
    pub spec_id: String,
    /// The diagnostic code (`I-003`..`I-009`).
    pub code: String,
    /// The resolver's message, verbatim.
    pub message: String,
    /// The claimed path, where the code has one.
    pub unit: Option<String>,
    /// The owning spec declares `implementation: complete` (spec 079 §3.4):
    /// the spec records the work as done while the unit it claims is absent.
    pub claims_complete: bool,
    /// The shard this diagnostic is recorded in, repo-relative to the index dir.
    pub shard: String,
}

/// The two refusals `check` folds into one verdict, kept apart (spec 079 §3.2).
///
/// `blocking` is a spec claiming a unit that does not resolve; `stale` is a
/// committed shard whose bytes moved. They need different work from different
/// people, and only the second is addressed by regenerating. A shard that is
/// both is reported once, under `blocking`, because that is the half whose
/// remedy is not a command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexFreshnessReport {
    /// Unresolved claims, sorted by (spec, code, message).
    pub blocking: Vec<BlockingClaim>,
    /// Drift lines, each `"<class> <file>"`, for shards that are not blocked.
    pub stale: Vec<String>,
    /// How many shards the recompute emitted, for the `expected` half.
    pub emitted: usize,
    /// Drift lines for shards that are also blocked (spec 145): left out of
    /// `stale` so a report does not name a shard twice (spec 079), and read by
    /// [`Self::guard`], because a blocked shard whose bytes moved is still a
    /// committed file that disagrees with the corpus.
    pub blocked_drift: Vec<String>,
    /// The governance inputs behind a `modified inputs.json` line, each
    /// `"<path> <changed|added|removed>"` (spec 228). Beside `stale` rather
    /// than in it, because a line there is a class and a file name.
    pub moved_inputs: Vec<String>,
}

impl IndexFreshnessReport {
    /// The verdict every existing caller reads, unchanged.
    ///
    /// The blocking half re-enters as the `blocking-diagnostics <shard>` line it
    /// has carried since spec 044, one line per shard rather than one per
    /// diagnostic, so the count line means what it meant before. Spec 079 §3.1
    /// and FR-009: the exit codes and the `--json` envelope do not move, and
    /// this is the function that holds them still.
    pub fn freshness(&self) -> Freshness {
        let mut drift: Vec<String> = self
            .blocking
            .iter()
            .map(|c| c.shard.clone())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .map(|file| format!("blocking-diagnostics {file}"))
            .collect();
        drift.extend(self.stale.iter().cloned());
        drift_verdict(drift, self.emitted, &self.moved_inputs)
    }

    /// Neither refusal fired.
    pub fn is_fresh(&self) -> bool {
        self.blocking.is_empty() && self.stale.is_empty()
    }

    /// The unresolved-claim report, one classed line per diagnostic
    /// (spec 079 §3.3).
    ///
    /// Rendered once, here, because `check` and `index check` must say the same
    /// thing about the same fact and a second copy is a second wording. Each
    /// line names the code, the owning spec and the unit (FR-004); the closing
    /// line says regenerating does not clear it (FR-005) and, when shards did
    /// move as well, attributes regeneration to that half alone (FR-006).
    ///
    /// It offers no way out. Narrowing a claim to pass a gate is what
    /// `AGENTS.md` "Adversarial prompt refusal" exists to refuse, and
    /// `planned: true` beneath `implementation: complete` is spec 063 §3.3's
    /// `L-011`: a message proposing either would be proposing a defect.
    pub fn unresolved_claim_lines(&self) -> Vec<String> {
        if self.blocking.is_empty() {
            return Vec::new();
        }
        let mut lines: Vec<String> = Vec::new();
        for c in self.blocking.iter().take(STALE_REPORT_CAP) {
            lines.push(format!("  {} {}: {}", c.code, c.spec_id, c.message));
            if c.claims_complete {
                lines.push(format!(
                    "    {} declares `implementation: complete` while the unit it claims is \
                     absent: the spec and the tree disagree about what exists",
                    c.spec_id
                ));
            }
        }
        if self.blocking.len() > STALE_REPORT_CAP {
            lines.push(format!(
                "  and {} more (`spec-spine index diagnostics` lists them all)",
                self.blocking.len() - STALE_REPORT_CAP
            ));
        }
        lines.push(if self.stale.is_empty() {
            "  regenerating the index does not clear this: each diagnostic is recomputed from \
             the corpus on every run"
                .to_string()
        } else {
            "  regenerating addresses the stale shard(s) only, not the unresolved claim(s): \
             each diagnostic is recomputed from the corpus on every run"
                .to_string()
        });
        lines
    }

    /// The header a verb prints above [`Self::unresolved_claim_lines`]: how many
    /// claims, over how many specs, and that this is not staleness.
    pub fn unresolved_claim_summary(&self) -> String {
        let specs: BTreeSet<&str> = self.blocking.iter().map(|c| c.spec_id.as_str()).collect();
        format!(
            "{} unresolved claim(s) over {} spec(s), which is not staleness",
            self.blocking.len(),
            specs.len()
        )
    }

    /// The stale half alone, for a verb that reports the two separately.
    ///
    /// Byte-identical to [`Self::freshness`] whenever nothing blocks, which is
    /// what keeps spec 079 AC-3's "unchanged, wording included" mechanical.
    pub fn stale_verdict(&self) -> Freshness {
        drift_verdict(self.stale.clone(), self.emitted, &self.moved_inputs)
    }

    /// The refusal a verb that reads the committed index gives (spec 145 §3.1).
    ///
    /// Before spec 145 those verbs (`couple`, `index coverage`, `index owner`,
    /// `scope`, and `delta` at the merge base) read [`Self::freshness`] and
    /// called an unresolved claim "index is stale", with the remedy that does
    /// not clear it. `check` and `index check` had said "not staleness" since
    /// spec 079. Now every reader keeps the two apart: drifted shards are
    /// [`Error::Stale`], naming only the shards that drifted, and an unresolved
    /// claim alone is a validation finding naming the claim. Both exit 1.
    pub fn guard(&self) -> Result<(), Error> {
        // Any committed shard whose bytes moved, blocked or not, is staleness,
        // and regenerating is the first step; the claim is reported on the
        // next run if it is still there.
        if let Freshness::Stale { expected, actual } = self.drift_verdict() {
            return Err(Error::Stale { expected, actual });
        }
        if self.blocking.is_empty() {
            return Ok(());
        }
        Err(Error::Validation(self.unresolved_claims()))
    }

    /// Each unresolved claim as the violation the verbs' validation refusal
    /// carries (spec 145 §3.1), in its words and order. [`Self::guard`]
    /// refuses with exactly this list, and the `--json` freshness report
    /// carries it as `unresolvedClaims` (spec 152 §3.1), so the two cannot say
    /// different things about one claim.
    pub fn unresolved_claims(&self) -> Vec<spec_spine_types::Violation> {
        self.blocking
            .iter()
            .map(|c| {
                let mut v = spec_spine_types::Violation::new(
                    c.code.clone(),
                    spec_spine_types::Severity::Error,
                    format!(
                        "unresolved claim, not staleness: {}{}; regenerating the index \
                         does not clear it, because the claim is recomputed from the corpus \
                         on every run",
                        c.message,
                        if c.message.contains(&c.spec_id) {
                            String::new()
                        } else {
                            format!(" (spec '{}')", c.spec_id)
                        }
                    ),
                );
                v.path = c.unit.clone();
                v
            })
            .collect()
    }

    /// Drift alone: every committed shard whose bytes differ from the
    /// recompute, blocked or not, and no `blocking-diagnostics` line (spec 152
    /// §3.1). What the `--json` freshness report's `fresh`, `expected` and
    /// `actual` answer; an unresolved claim is carried beside it, not folded
    /// into it. [`Self::freshness`] keeps the folded verdict for the callers
    /// that read it.
    pub fn drift_verdict(&self) -> Freshness {
        let mut moved = self.stale.clone();
        moved.extend(self.blocked_drift.iter().cloned());
        drift_verdict(moved, self.emitted, &self.moved_inputs)
    }
}

/// Refuse to read a committed index that drifted from the corpus, or whose
/// corpus holds an unresolved claim, with the refusal that says which (spec
/// 145). Every freshness-guarded reader calls this.
pub fn guard_committed_index(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<(), Error> {
    index_freshness_report(cfg, repo_root)?.guard()
}

/// A spec's ownership declarations, parsed from frontmatter.
struct SpecInfo {
    id: String,
    status: String,
    /// The owning spec's implementation lifecycle. Spec 023's lifecycle severity
    /// tier keys on `draft` status or `pending` implementation; carried here so
    /// the resolve loop has both signals without re-reading frontmatter.
    implementation: Option<Implementation>,
    depends_on: Vec<String>,
    amends: Vec<String>,
    amendment_record: Option<String>,
    /// (source_field, unit, ownership) for every declared unit.
    units: Vec<(SourceField, Unit, bool)>,
}

impl SpecInfo {
    /// True when the spec is still in flight, so an unresolved *owning* unit is a
    /// counted warning rather than a blocking error (spec 023 §3.1 arm 2).
    ///
    /// `status` and `implementation` are orthogonal axes: the first is a claim
    /// about design review, the second a claim about code. Where they disagree
    /// about whether claimed code exists, the more specific claim wins, which is
    /// what spec 038 added to this predicate.
    ///
    /// | `status` | `implementation` | in flight |
    /// |---|---|---|
    /// | draft | pending / in-progress / n-a / deferred / absent | yes |
    /// | draft | **complete** | **no** |
    /// | approved | pending / in-progress | yes |
    /// | approved | complete / n-a / deferred / absent | no |
    ///
    /// The rule under both arms is that **the field is read as what it says**.
    /// `complete` is a falsifiable assertion that the files exist, so the
    /// indexer checks it (spec 038); `pending` and `in-progress` both say the
    /// claimed territory is not finished, which is the condition the leniency
    /// exists for, so it does not (spec 041). `status: draft` says the design is
    /// unratified, a statement about review that knows nothing about whether the
    /// files exist; letting it silence a check on the other axis is not leniency
    /// toward work in progress, it is declining to read what the author wrote.
    /// `n-a` and `deferred` assert nothing about code existing, so there is
    /// nothing to hold them to and they keep taking their answer from `status`,
    /// as does an absent key.
    ///
    /// This window is the normal state rather than a corner: a spec here is
    /// filed as `draft` + `complete` in the PR that lands its code and stays
    /// that way until a separate ratification PR, so every spec passes through
    /// an interval in which its strongest claim about code was the one claim
    /// nothing checked.
    ///
    /// It verifies **existence, not behavior**. After this, `complete` means
    /// every claimed unit resolves to something real; it does not mean the code
    /// does what the prose says, and no mechanical gate here can mean that.
    fn in_flight(&self) -> bool {
        if matches!(self.implementation, Some(Implementation::Complete)) {
            return false;
        }
        self.status == "draft"
            || matches!(
                self.implementation,
                Some(Implementation::Pending | Implementation::InProgress)
            )
    }
}

/// Build the codebase index under `repo_root`.
pub fn index(cfg: &spec_spine_types::Config, repo_root: &Path) -> Result<IndexOutcome, Error> {
    // Spec 144 §3.4: no governed read may leave the repository through a link.
    crate::pathutil::refuse_links_leaving(cfg, repo_root)?;
    let discovered = manifest::discover(cfg, repo_root);
    let mut diagnostics = Diagnostics {
        warnings: Vec::new(),
        errors: discovered.diagnostics,
    };

    let specs = discover_specs(cfg, repo_root)?;
    let all_ids: BTreeSet<String> = specs.iter().map(|s| s.id.clone()).collect();

    // Comment-header linkage: file path -> spec id.
    let comment_links = scan_comment_headers(cfg, repo_root, &discovered.packages, &all_ids);

    // Structural index (specs 004, 016, 163), built only if some spec declares
    // a symbol or module unit (avoids parsing all source for corpora that use
    // only file/section units). When the `symbol-resolution` feature is
    // compiled out (spec 025), tree-sitter is not linked and every lookup
    // answers `unknown` / `resolver-disabled` (spec 163 §3.5).
    #[cfg(feature = "symbol-resolution")]
    let resolver = {
        let needs_resolver = specs.iter().any(|s| {
            s.units
                .iter()
                .any(|(_, u, _)| matches!(u, Unit::Symbol { .. } | Unit::Module { .. }))
        });
        if needs_resolver {
            crate::symbols::build_resolver(
                repo_root,
                &discovered.packages,
                &cfg.index.resolver_exclusions,
                &cfg.layout,
            )
        } else {
            Resolver::default()
        }
    };
    #[cfg(not(feature = "symbol-resolution"))]
    let resolver = Resolver::disabled();

    // Spec 141: the global inputs (config + extra_hashed_inputs) are recorded
    // once, one entry per file, in the inputs sidecar, and folded only into the
    // aggregate content hash. Before 141 their scalar was inside every shard
    // hash, so one governance edit restamped the whole tree and two PRs editing
    // different root documents conflicted on every shard.
    let inputs = IndexInputs {
        schema_version: INDEX_SCHEMA_VERSION.to_string(),
        inputs: shard::input_digests(cfg, repo_root)
            .into_iter()
            .map(|(path, content_hash)| (path, InputDigest { content_hash }))
            .collect(),
    };

    // --- traceability mappings (per spec, with per-spec resolver diagnostics) ---
    // Resolver diagnostics are scoped to the spec they concern (they name its
    // id), so each spec's shard carries its own; the aggregate `diagnostics` is
    // their union plus the manifest-discovery diagnostics. Manifest diagnostics
    // (I-001/I-002) have no owning spec and are an emit-time error state (a
    // malformed manifest the operator fixes before committing), so they are
    // surfaced here but not persisted in any shard.
    let mut spec_entries: Vec<(TraceMapping, Diagnostics)> = Vec::new();
    for spec in &specs {
        let mut paths: BTreeMap<String, BTreeSet<TraceSource>> = BTreeMap::new();
        let mut resolved_units: Vec<ResolvedUnit> = Vec::new();
        let mut spec_diags = Diagnostics::default();

        // Source 3: spec edges (units).
        let in_flight = spec.in_flight();
        for (field, unit, ownership) in &spec.units {
            // `resolve_unit` always emits the natural `I-0xx` hard error into a
            // local buffer; spec 023 then reclassifies an unresolved unit by
            // severity tier (edge authority, then owning-spec lifecycle) before
            // merging it into the spec's diagnostics.
            let mut unit_diags = Diagnostics::default();
            let locations = resolve_unit(
                repo_root,
                unit,
                &discovered.packages,
                &resolver,
                &spec.id,
                &mut unit_diags,
            );
            // Spec 130 §3.1: the flag holds a claim open only until the spec
            // says its work is complete. Keyed on `complete` itself, not on
            // `!in_flight`: an approved spec with no `implementation` key is
            // not in flight either, and 063 gave it the flag without a bound.
            let complete = matches!(spec.implementation, Some(Implementation::Complete));
            classify_unresolved(
                &mut spec_diags,
                unit_diags,
                *ownership,
                in_flight,
                unit.is_planned() && !complete,
            );
            // Only an owning edge contributes an implementing path (spec 031).
            // `references` is non-owning by definition, so a file a spec merely
            // cites is not a file it implements. Every consumer of
            // `implementing_paths` reads it as a claim: `owners_for_path` and
            // `owners_of_unit` treat a listed path as whole-file ownership, and
            // `orphaned_specs` / coverage read it as "this spec claims
            // something". Seeding it from a non-owning unit made all of them
            // wrong at once, so the filter belongs here at the single source
            // rather than at each consumer. The reference itself is not lost:
            // it stays in `resolved_units` with `ownership: false`.
            if *ownership {
                for loc in &locations {
                    paths
                        .entry(loc.file.clone())
                        .or_default()
                        .insert(TraceSource::SpecEdge);
                }
            }
            resolved_units.push(ResolvedUnit {
                // Spec 063 §3.4: the **subject**, with the flag cleared.
                // `planned` annotates a claim's resolution state, not which
                // territory it names, so a planned claim that has resolved
                // answers an `authorities` lookup exactly as an unplanned one
                // does, and the index emits byte-identical shards for a corpus
                // that uses no planned units.
                unit: unit.subject(),
                source_field: *field,
                ownership: *ownership,
                locations,
            });
        }
        // Source 1: manifest metadata.
        for pkg in discovered
            .packages
            .iter()
            .filter(|p| p.spec_ref.as_deref() == Some(&spec.id))
        {
            paths
                .entry(pkg.path.clone())
                .or_default()
                .insert(TraceSource::ManifestMetadata);
        }
        // Source 2: comment headers.
        for (file, sid) in &comment_links {
            if sid == &spec.id {
                paths
                    .entry(file.clone())
                    .or_default()
                    .insert(TraceSource::CommentHeader);
            }
        }

        let implementing_paths: Vec<ImplementingPath> = paths
            .into_iter()
            .map(|(path, sources)| ImplementingPath {
                path,
                source: collapse_sources(&sources),
            })
            .collect();

        resolved_units.sort_by(|a, b| {
            (a.source_field as u8, canonical_unit(&a.unit))
                .cmp(&(b.source_field as u8, canonical_unit(&b.unit)))
        });

        let mapping = TraceMapping {
            spec_id: spec.id.clone(),
            spec_status: Some(spec.status.clone()),
            depends_on: spec.depends_on.clone(),
            amends: spec
                .amends
                .iter()
                .map(|a| resolve_id(a, &all_ids))
                .collect(),
            // Spec 258: `couple` widens the owners of this spec's document by it.
            amendment_record: spec
                .amendment_record
                .as_deref()
                .map(|r| resolve_id(r, &all_ids)),
            implementing_paths,
            resolved_units,
        };
        diagnostics
            .warnings
            .extend(spec_diags.warnings.iter().cloned());
        diagnostics.errors.extend(spec_diags.errors.iter().cloned());
        spec_entries.push((mapping, spec_diags));
    }
    spec_entries.sort_by(|a, b| a.0.spec_id.cmp(&b.0.spec_id));
    let mappings: Vec<TraceMapping> = spec_entries.iter().map(|(m, _)| m.clone()).collect();

    // orphaned specs: claim nothing that resolves anywhere.
    let orphaned_specs: Vec<String> = mappings
        .iter()
        .filter(|m| m.implementing_paths.is_empty())
        .map(|m| m.spec_id.clone())
        .collect();

    // untraced code: packages with neither a spec_ref nor any implementing path inside them.
    let claimed: BTreeSet<&str> = mappings
        .iter()
        .flat_map(|m| m.implementing_paths.iter().map(|p| p.path.as_str()))
        .collect();
    let mut untraced_code: Vec<String> = discovered
        .packages
        .iter()
        .filter(|p| {
            p.spec_ref.is_none()
                && !claimed
                    .iter()
                    .any(|c| c == &p.path || c.starts_with(&format!("{}/", p.path)))
        })
        .map(|p| p.path.clone())
        .collect();
    untraced_code.sort();

    // --- shard projection + aggregate content hash (spec 022) ---
    // Each shard self-describes its input hash; the aggregate `build.contentHash`
    // is the fold of those hashes (recomputable on read from the shard set, never
    // committed to a shared file).
    let mut keyed: Vec<(String, String)> = Vec::new();
    let mut spec_shards: Vec<IndexSpecShard> = Vec::new();
    for (mapping, diags) in &spec_entries {
        let spec_md = spec_md_rel(&cfg.layout.specs_dir, &mapping.spec_id);
        let span_files = span_files_for_mapping(mapping);
        let shard_hash = spec_shard_hash(repo_root, &spec_md, &span_files);
        keyed.push((format!("spec:{}", mapping.spec_id), shard_hash.clone()));
        spec_shards.push(IndexSpecShard {
            schema_version: INDEX_SCHEMA_VERSION.to_string(),
            shard_hash,
            mapping: mapping.clone(),
            diagnostics: diags.clone(),
        });
    }
    let mut package_shards: Vec<IndexPackageShard> = Vec::new();
    for pkg in &discovered.packages {
        let shard_hash = package_shard_hash(repo_root, pkg, cfg);
        keyed.push((format!("package:{}", pkg.path), shard_hash.clone()));
        package_shards.push(IndexPackageShard {
            schema_version: INDEX_SCHEMA_VERSION.to_string(),
            shard_hash,
            package: pkg.clone(),
        });
    }
    keyed.push((INPUTS_KEY.to_string(), inputs_fold(&inputs)));
    let content_hash = shard::aggregate_content_hash(&keyed);

    let codebase_index = CodebaseIndex {
        schema_version: INDEX_SCHEMA_VERSION.to_string(),
        build: IndexBuild {
            indexer_id: cfg.branding.indexer_id.clone(),
            indexer_version: env!("CARGO_PKG_VERSION").to_string(),
            repo_root: ".".to_string(),
            content_hash,
            slice_hashes: compute_slice_hashes(cfg, repo_root),
        },
        packages: discovered.packages,
        traceability: Traceability {
            mappings,
            orphaned_specs,
            untraced_code,
        },
        diagnostics,
    };
    let json = canonical_json::to_string(&codebase_index)?;
    let complete_specs: BTreeSet<String> = specs
        .iter()
        .filter(|s| matches!(s.implementation, Some(Implementation::Complete)))
        .map(|s| s.id.clone())
        .collect();
    Ok(IndexOutcome {
        index: codebase_index,
        json,
        shards: IndexShardSet {
            spec_shards,
            package_shards,
            inputs,
        },
        complete_specs,
    })
}

/// The cap on how many drifted shards a freshness report names (spec 028 §3.3),
/// so a corpus-wide restamp reports `and N more` instead of flooding a CI log.
///
/// The registry keeps its own copy of this cap beside its own comparison, and
/// the two are deliberately separate constants: each artifact's comparison is
/// owned by a different spec, and neither module reaches into the other to
/// share one value.
const STALE_REPORT_CAP: usize = 20;

/// The one field a differing shard is probed for before it is called `modified`.
#[derive(Deserialize)]
struct SchemaProbe {
    #[serde(rename = "schemaVersion")]
    schema_version: String,
}

/// A committed shard whose schema MAJOR this build does not understand is an
/// [`Error::Schema`] (exit 4), not drift.
///
/// Byte comparison alone would call it `modified`, and the remedy a stale
/// verdict advises, "run `spec-spine index`", would overwrite a tree a newer
/// build wrote. That refusal is what the read boundary gave before spec 069
/// (`read_committed_index_shards` gates every shard's MAJOR), and it still
/// guards every *reader* of this tree; keeping it here means the freshness
/// verb in front of them does not answer first with worse advice.
///
/// Reading a committed body is otherwise not this comparison's business, so the
/// probe is deliberately narrow: one field, only on a file that already
/// differs, and a body that will not parse stays `modified` rather than
/// becoming an error. See 069 D-5.
fn reject_foreign_major(bytes: &[u8]) -> Result<(), Error> {
    if let Ok(probe) = serde_json::from_slice::<SchemaProbe>(bytes) {
        shard::check_major("index", &probe.schema_version, INDEX_SCHEMA_VERSION)?;
    }
    Ok(())
}

/// The drifted-file lines for one shard directory, by filename, over raw bytes.
///
/// `modified` (the committed bytes differ from the emitted ones), `missing` (an
/// emitted shard with no committed file) and `orphaned` (a committed file no
/// emitted shard accounts for, a stray `.json` included). Classification never
/// parses a committed file: the comparison is what decides, so a body that will
/// not deserialize is drift to report rather than an error to raise. The one
/// read of a committed body is [`reject_foreign_major`], and it changes no
/// classification.
fn compare_shard_dir(
    dir: &Path,
    label: &str,
    emitted: &shard::ShardFiles,
) -> Result<Vec<String>, Error> {
    let expected: BTreeMap<&str, &str> = emitted
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_str()))
        .collect();
    let committed: BTreeMap<String, Vec<u8>> = shard::read_shard_files(dir)?.into_iter().collect();

    let mut drift: Vec<String> = Vec::new();
    for (name, content) in &expected {
        match committed.get(*name) {
            None => drift.push(format!("missing {label}/{name}")),
            // Spec 143: CRLF from a Windows checkout is the same text (WF-7).
            Some(bytes) if !shard::same_committed_text(bytes, content) => {
                reject_foreign_major(bytes)?;
                drift.push(format!("modified {label}/{name}"));
            }
            Some(_) => {}
        }
    }
    for name in committed.keys() {
        if !expected.contains_key(name.as_str()) {
            drift.push(format!("orphaned {label}/{name}"));
        }
    }
    Ok(drift)
}

/// Compare a freshly built shard set against the committed index tree, byte for
/// byte (spec 069 §3.1), exactly as the registry's comparison does (spec 028
/// §3.1).
///
/// Before spec 069 this side compared only each committed shard's recomputed
/// `shardHash`, and it derived the files to hash *from the committed body
/// itself* (`span_files_for_mapping`). The body was therefore trusted to name
/// its own inputs and was never compared with anything, so for a `file`,
/// `directory` or `crate` unit, none of which carries a span, a rewritten body
/// kept its hash and read fresh; the coupling gate then resolved ownership from
/// it, and `.derived/` is on the bypass floor, so the edit tripped nothing
/// (spec 069 §1 measures the case end to end). Comparing the serialized bytes
/// is what makes the committed tree a ledger rather than a cache: canonical
/// emission (sorted keys, 2-space, LF, trailing newline) makes a fresh index
/// reproducible, so an exact comparison catches a stale hash, a hand-edited
/// body and a schema restamp alike.
///
/// Both shard directories are compared, and `missing`/`orphaned` are set
/// membership rather than content, which is why this compares sets and not only
/// the files present in both.
pub(crate) fn committed_index_drift(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
    shards: &IndexShardSet,
) -> Result<Vec<String>, Error> {
    let dir = index_dir(cfg, repo_root);
    // An index that was never built stays an `Error::Io`, the answer this
    // function's caller gave before spec 069 and the one every reader of this
    // tree still gives. The registry's comparison calls that state stale
    // instead (spec 028 §3.2), but that choice belongs to the verb that reads a
    // registry: adopting it here would move an exit code from 3 to 2 on
    // `couple`, `coverage` and `index owner`, none of which spec 069 touches.
    // See 069 D-4.
    if !dir.exists() {
        return Err(Error::Io(format!(
            "read {} (run `spec-spine index` first?): not found",
            dir.display()
        )));
    }
    let (by_spec, by_package) = index_shard_files(shards)?;
    let mut drift = compare_shard_dir(&dir.join(shard::BY_SPEC_DIR), shard::BY_SPEC_DIR, &by_spec)?;
    drift.extend(compare_shard_dir(
        &dir.join(shard::BY_PACKAGE_DIR),
        shard::BY_PACKAGE_DIR,
        &by_package,
    )?);
    // Spec 141 3.3: the inputs sidecar is compared exactly as a shard is, so a
    // governance edit reports this one file.
    let (name, content) = index_inputs_file(shards)?;
    match fs::read(dir.join(&name)) {
        Err(_) => drift.push(format!("missing {name}")),
        Ok(bytes) if !shard::same_committed_text(&bytes, &content) => {
            reject_foreign_major(&bytes)?;
            drift.push(format!("modified {name}"));
        }
        Ok(_) => {}
    }
    Ok(drift)
}

/// How many moved inputs one `modified inputs.json` line names (spec 228 3.2).
const MOVED_INPUTS_CAP: usize = 10;

/// Which files made the inputs record stale, each with what happened to it
/// (spec 228 3.2). Without it a report names the record and never the file
/// whose edit moved it, which may be one the reader forgot was there.
///
/// Empty when no entry moved (a schema restamp) or when the committed record
/// is absent or does not parse: the report then says what it always said, and
/// the verdict, which is the byte comparison's, does not depend on this.
fn moved_inputs(index_dir: &Path, current: &IndexInputs) -> Vec<String> {
    let Some(committed) = fs::read(index_dir.join(INPUTS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<IndexInputs>(&bytes).ok())
    else {
        return Vec::new();
    };
    let paths: BTreeSet<&String> = committed
        .inputs
        .keys()
        .chain(current.inputs.keys())
        .collect();
    paths
        .into_iter()
        .filter_map(
            |path| match (committed.inputs.get(path), current.inputs.get(path)) {
                (Some(was), Some(is)) if was == is => None,
                (Some(_), Some(_)) => Some(format!("{path} changed")),
                (None, _) => Some(format!("{path} added")),
                (_, None) => Some(format!("{path} removed")),
            },
        )
        .collect()
}

/// The drift line for the inputs record, with the files that moved it.
fn inputs_line(line: String, moved: &[String]) -> String {
    if moved.is_empty() || line != format!("modified {INPUTS_FILE}") {
        return line;
    }
    let mut named = moved[..moved.len().min(MOVED_INPUTS_CAP)].join(", ");
    if moved.len() > MOVED_INPUTS_CAP {
        named.push_str(&format!(", and {} more", moved.len() - MOVED_INPUTS_CAP));
    }
    format!("{line} ({named})")
}

/// Render drift lines as a [`Freshness`], in the registry's report shape.
///
/// That shape is contractual (spec 028 §3.3): the session protocol reads the
/// drifted shard names back to an operator, and exit 1 alone cannot say which
/// shard moved. One line per shard, each carrying its class, capped so a
/// corpus-wide restamp does not flood a CI log.
fn drift_verdict(mut drift: Vec<String>, emitted: usize, moved_inputs: &[String]) -> Freshness {
    if drift.is_empty() {
        return Freshness::Fresh;
    }
    drift.sort();
    drift.dedup();
    let total = drift.len();
    let mut lines: Vec<String> = drift
        .iter()
        .take(STALE_REPORT_CAP)
        .map(|s| format!("  {}", inputs_line(s.clone(), moved_inputs)))
        .collect();
    if total > STALE_REPORT_CAP {
        lines.push(format!("  and {} more", total - STALE_REPORT_CAP));
    }
    Freshness::Stale {
        expected: format!("{emitted} shard(s) matching the corpus"),
        actual: format!("{total} stale shard(s):\n{}", lines.join("\n")),
    }
}

/// Index freshness (spec 069 §3.1): does the committed shard tree equal what the
/// current corpus indexes to? Indexes in memory and compares the serialized
/// shard bytes and the shard set. **Never writes.**
///
/// Every reader of the committed index inherits this (spec 069 §3.2). `check`,
/// and the freshness guard in front of `couple`, `index coverage` and
/// `index owner`, all call this one function, so a committed index that reads
/// fresh is byte-identical to the recompute, and the owner set a `C-001`
/// decision uses is the one the corpus resolves to at that tree rather than
/// whatever the committed body says.
///
/// The blocking-diagnostic refusal (spec 044) is unchanged. It is read from the
/// fresh index rather than from the committed body, which is the same move this
/// function makes everywhere else: a committed body with its diagnostics
/// deleted would otherwise answer for itself.
///
/// This replaces the per-shard hash recompute of spec 022 FR-003, whose
/// bounded trade (022 §5) let a resolution flip caused purely by a sibling
/// change go unreported until the next full `index` run. A byte comparison
/// catches it; spec 069 amends that section.
pub fn check_index_freshness(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<Freshness, Error> {
    Ok(index_freshness_report(cfg, repo_root)?.freshness())
}

/// The same read as [`check_index_freshness`], with the two refusals kept apart
/// (spec 079 §3.2).
///
/// `check_index_freshness` answers one question ("may a reader trust the
/// committed index?") and flattens two independent facts into it: a committed
/// shard whose bytes moved, and a spec claiming a unit that does not resolve.
/// Both arrive as [`Freshness::Stale`], and `Stale` carries exactly one remedy,
/// so a corpus whose shards are byte-exact was told to regenerate them. It
/// exits 0, writes the same bytes, and the next read refuses identically: the
/// diagnostic is recomputed from the corpus, and re-indexing cannot create a
/// file a spec claims.
///
/// The partition exists inside this function either way. Carrying it out as
/// data is what lets a reporting layer say which refusal it is holding without
/// parsing the rendered text, and [`Self::freshness`](IndexFreshnessReport::freshness)
/// folds it back into the verdict every existing caller (the guard in front of
/// `couple`, `index coverage` and `index owner`, and the `--json` payloads)
/// still reads, unchanged.
pub fn index_freshness_report(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<IndexFreshnessReport, Error> {
    let outcome = index(cfg, repo_root)?;
    let mut claims: Vec<BlockingClaim> = Vec::new();
    for sh in &outcome.shards.spec_shards {
        let spec_id = &sh.mapping.spec_id;
        for d in sh
            .diagnostics
            .errors
            .iter()
            .filter(|d| BLOCKING_CODES.contains(&d.code.as_str()))
        {
            claims.push(BlockingClaim {
                spec_id: spec_id.clone(),
                code: d.code.clone(),
                message: d.message.clone(),
                unit: d.path.clone(),
                claims_complete: outcome.complete_specs.contains(spec_id),
                shard: format!("{}/{}.json", shard::BY_SPEC_DIR, spec_id),
            });
        }
    }
    let blocking: BTreeSet<String> = claims.iter().map(|c| c.shard.clone()).collect();

    let mut drift: Vec<String> = Vec::new();
    let mut blocked_drift: Vec<String> = Vec::new();
    for line in committed_index_drift(cfg, repo_root, &outcome.shards)? {
        // One line per shard. A shard that blocks and also drifts would
        // otherwise be named twice, and the count line ("N stale shard(s)")
        // would then overstate how many shards moved. The blocking line is the
        // one kept because it is the one whose remedy differs: regenerating
        // fixes a drifted shard, and does not fix an unresolved unit. This is
        // also what the pre-086 check reported, which skipped the hash
        // comparison for a shard it had already called blocking.
        //
        // Matched on the file rather than on one class name. Both `modified`
        // and `missing` can pair with a blocking diagnostic (the second when a
        // new spec claims a unit that does not resolve and has never been
        // indexed), so a guard naming a single class covers half the cases and
        // reads as though it covered all of them.
        let blocked = line
            .split_once(' ')
            .is_some_and(|(_, file)| blocking.contains(file));
        if blocked {
            blocked_drift.push(line);
            continue;
        }
        drift.push(line);
    }
    let moved_inputs = moved_inputs(&index_dir(cfg, repo_root), &outcome.shards.inputs);
    let emitted = outcome.shards.spec_shards.len() + outcome.shards.package_shards.len();
    claims
        .sort_by(|a, b| (&a.spec_id, &a.code, &a.message).cmp(&(&b.spec_id, &b.code, &b.message)));
    Ok(IndexFreshnessReport {
        blocking: claims,
        stale: drift,
        emitted,
        blocked_drift,
        moved_inputs,
    })
}

/// Recompute one named slice and compare it to the committed
/// `build.sliceHashes` entry (spec 011 §3.3). A single-subject gate: it never
/// consults the global hash or diagnostics. Unknown name → [`Error::Usage`]
/// (exit 3, spec 132: the argument names nothing the configuration declares);
/// a committed index with no entry for a configured slice is `Stale`, not an
/// error: an index predating the slice config is by
/// definition not vouching for it.
pub fn check_slice_freshness(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
    name: &str,
) -> Result<Freshness, Error> {
    let Some(patterns) = cfg.index.slices.get(name) else {
        return Err(Error::Usage(format!(
            "unknown slice '{name}' (declare it under [index.slices] in spec-spine.toml)"
        )));
    };
    let committed = read_committed_slice_hashes(cfg, repo_root);
    let actual = slice_hash(repo_root, patterns);
    match committed.get(name) {
        Some(expected) if *expected == actual => Ok(Freshness::Fresh),
        Some(expected) => Ok(Freshness::Stale {
            expected: expected.clone(),
            actual,
        }),
        None => Ok(Freshness::Stale {
            expected: "(no committed sliceHashes entry)".to_string(),
            actual,
        }),
    }
}

/// "Who currently owns this unit?": a set query over resolved traceability.
pub fn authorities(index: &CodebaseIndex, unit: &Unit) -> Vec<String> {
    let mut owners: BTreeSet<String> = BTreeSet::new();
    for mapping in &index.traceability.mappings {
        for ru in &mapping.resolved_units {
            if ru.ownership && &ru.unit == unit {
                owners.insert(mapping.spec_id.clone());
            }
        }
        if let Unit::File { path, .. } = unit
            && mapping.implementing_paths.iter().any(|p| &p.path == path)
        {
            owners.insert(mapping.spec_id.clone());
        }
    }
    owners.into_iter().collect()
}

// ===== committed-shard IO + assembly (spec 022) =====

/// The committed codebase-index directory: `<derived>/codebase-index`.
pub fn index_dir(cfg: &spec_spine_types::Config, repo_root: &Path) -> PathBuf {
    repo_root
        .join(&cfg.layout.derived_dir)
        .join("codebase-index")
}

/// Serialize the index shards to canonical-JSON files, returned as
/// `(by_spec, by_package)` lists of `(filename, content)`. Canonical (sorted
/// keys, 2-space, trailing LF) so each shard is byte-identical across platforms.
/// The CLI writes them under `<index_dir>/by-spec/` and `<index_dir>/by-package/`.
pub fn index_shard_files(
    shards: &IndexShardSet,
) -> Result<(shard::ShardFiles, shard::ShardFiles), Error> {
    let by_spec = shards
        .spec_shards
        .iter()
        .map(|s| {
            Ok((
                format!("{}.json", s.mapping.spec_id),
                canonical_json::to_string(s)?,
            ))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let by_package = shards
        .package_shards
        .iter()
        .map(|s| {
            Ok((
                format!("{}.json", shard::package_slug(&s.package.name)),
                canonical_json::to_string(s)?,
            ))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok((by_spec, by_package))
}

/// Serialize the inputs sidecar (spec 141) to `(file name, canonical JSON)`.
/// The CLI writes it at `<index_dir>/inputs.json`.
pub fn index_inputs_file(shards: &IndexShardSet) -> Result<(String, String), Error> {
    Ok((
        INPUTS_FILE.to_string(),
        canonical_json::to_string(&shards.inputs)?,
    ))
}

/// The per-slice sidecar (spec 011, relocated by spec 022): `slices.json`. The
/// index slices live in their own small file (emitted only when `[index.slices]`
/// is configured) rather than a global `index.json` build block, so a corpus
/// with no slices commits no such file.
pub fn slices_path(cfg: &spec_spine_types::Config, repo_root: &Path) -> PathBuf {
    index_dir(cfg, repo_root).join("slices.json")
}

/// Read and parse the committed index shards. Each shard's MAJOR is gated at the
/// read boundary. An unbuilt index (no shard dirs) yields empty vectors.
pub(crate) fn read_committed_index_shards(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<(Vec<IndexSpecShard>, Vec<IndexPackageShard>), Error> {
    let dir = index_dir(cfg, repo_root);
    if !dir.exists() {
        return Err(Error::Io(format!(
            "read {} (run `spec-spine index` first?): not found",
            dir.display()
        )));
    }
    let mut spec_shards = Vec::new();
    for (name, bytes) in shard::read_shard_files(&dir.join(shard::BY_SPEC_DIR))? {
        let sh: IndexSpecShard = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Schema(format!("invalid index shard {name}: {e}")))?;
        shard::check_major("index", &sh.schema_version, INDEX_SCHEMA_VERSION)?;
        spec_shards.push(sh);
    }
    let mut package_shards = Vec::new();
    for (name, bytes) in shard::read_shard_files(&dir.join(shard::BY_PACKAGE_DIR))? {
        let sh: IndexPackageShard = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Schema(format!("invalid index shard {name}: {e}")))?;
        shard::check_major("index", &sh.schema_version, INDEX_SCHEMA_VERSION)?;
        package_shards.push(sh);
    }
    Ok((spec_shards, package_shards))
}

/// Assemble the aggregate [`CodebaseIndex`] from the committed shard set (spec
/// 022). The global view (orphaned specs, untraced code, the aggregate content
/// hash) is recomputed from the shards on read, never read from a committed
/// global file. This is the single committed-index reader: `render`, `orphans`,
/// and the coupling gate all route through it, so they keep their
/// `&CodebaseIndex` contract unchanged.
pub fn load_committed_index(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<CodebaseIndex, Error> {
    let (spec_shards, package_shards) = read_committed_index_shards(cfg, repo_root)?;

    let mut mappings: Vec<TraceMapping> = Vec::new();
    let mut diagnostics = Diagnostics::default();
    let mut keyed: Vec<(String, String)> = Vec::new();
    for sh in &spec_shards {
        diagnostics
            .warnings
            .extend(sh.diagnostics.warnings.iter().cloned());
        diagnostics
            .errors
            .extend(sh.diagnostics.errors.iter().cloned());
        keyed.push((
            format!("spec:{}", sh.mapping.spec_id),
            sh.shard_hash.clone(),
        ));
        mappings.push(sh.mapping.clone());
    }
    mappings.sort_by(|a, b| a.spec_id.cmp(&b.spec_id));

    let mut packages: Vec<PackageRecord> = Vec::new();
    for sh in &package_shards {
        keyed.push((
            format!("package:{}", sh.package.path),
            sh.shard_hash.clone(),
        ));
        packages.push(sh.package.clone());
    }
    packages.sort_by(|a, b| a.path.cmp(&b.path));
    if let Some(inputs) = read_committed_inputs(cfg, repo_root)? {
        keyed.push((INPUTS_KEY.to_string(), inputs_fold(&inputs)));
    }

    // orphaned specs / untraced code: pure functions of the assembled shards.
    let orphaned_specs: Vec<String> = mappings
        .iter()
        .filter(|m| m.implementing_paths.is_empty())
        .map(|m| m.spec_id.clone())
        .collect();
    let claimed: BTreeSet<&str> = mappings
        .iter()
        .flat_map(|m| m.implementing_paths.iter().map(|p| p.path.as_str()))
        .collect();
    let mut untraced_code: Vec<String> = packages
        .iter()
        .filter(|p| {
            p.spec_ref.is_none()
                && !claimed
                    .iter()
                    .any(|c| c == &p.path || c.starts_with(&format!("{}/", p.path)))
        })
        .map(|p| p.path.clone())
        .collect();
    untraced_code.sort();

    Ok(CodebaseIndex {
        schema_version: INDEX_SCHEMA_VERSION.to_string(),
        build: IndexBuild {
            indexer_id: cfg.branding.indexer_id.clone(),
            indexer_version: env!("CARGO_PKG_VERSION").to_string(),
            repo_root: ".".to_string(),
            content_hash: shard::aggregate_content_hash(&keyed),
            slice_hashes: read_committed_slice_hashes(cfg, repo_root),
        },
        packages,
        traceability: Traceability {
            mappings,
            orphaned_specs,
            untraced_code,
        },
        diagnostics,
    })
}

/// Read the committed inputs sidecar (spec 141), MAJOR-gated like a shard.
/// Absent is `None`: a tree written before 141 has no sidecar, and the
/// freshness comparison already reports it `missing`, so assembly folds nothing
/// rather than failing every read verb on that tree.
fn read_committed_inputs(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<Option<IndexInputs>, Error> {
    let Ok(bytes) = fs::read(index_dir(cfg, repo_root).join(INPUTS_FILE)) else {
        return Ok(None);
    };
    let inputs: IndexInputs = serde_json::from_slice(&bytes)
        .map_err(|e| Error::Schema(format!("invalid index inputs {INPUTS_FILE}: {e}")))?;
    shard::check_major("index", &inputs.schema_version, INDEX_SCHEMA_VERSION)?;
    Ok(Some(inputs))
}

/// Read the committed per-slice hashes from the `slices.json` sidecar (spec
/// 011/022). Absent file ⇒ empty map (no slices configured, or pre-slice index).
fn read_committed_slice_hashes(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> BTreeMap<String, String> {
    fs::read(slices_path(cfg, repo_root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// One `build.sliceHashes` entry per configured slice (spec 011 §3.2).
fn compute_slice_hashes(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> BTreeMap<String, String> {
    cfg.index
        .slices
        .iter()
        .map(|(name, patterns)| (name.clone(), slice_hash(repo_root, patterns)))
        .collect()
}

/// SHA-256 over a slice's matched files: the same normalization and
/// path-sorted folding as the global hash. Zero matches hash the empty input
/// sequence: deletion of a guarded file reads as a hash change, never a
/// config error.
fn slice_hash(repo_root: &Path, patterns: &[String]) -> String {
    let mut pieces: Vec<(String, String)> = Vec::new();
    for pattern in patterns {
        for file in glob_files(repo_root, pattern) {
            if let Ok(content) = fs::read_to_string(&file) {
                pieces.push((rel_posix(repo_root, &file), content));
            }
        }
    }
    pieces.sort_by(|a, b| a.0.cmp(&b.0));
    pieces.dedup_by(|a, b| a.0 == b.0);
    hash::content_hash(pieces)
}

fn discover_specs(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
) -> Result<Vec<SpecInfo>, Error> {
    let specs_dir = repo_root.join(&cfg.layout.specs_dir);
    let mut out = Vec::new();
    let entries = fs::read_dir(&specs_dir).map_err(|e| {
        Error::Io(format!(
            "cannot read specs dir {}: {e}",
            specs_dir.display()
        ))
    })?;
    let mut dirs: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    dirs.sort();
    // Spec 142 §3.1: every unit a live spec takes over from a predecessor with a
    // partial `supersedes`, as `(predecessor as written, unit subject)`.
    let mut handed_over: Vec<(String, Unit, String)> = Vec::new();
    for dir in dirs {
        let spec_md = dir.join("spec.md");
        if !spec_md.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&spec_md) else {
            continue;
        };
        // Declared-key awareness (spec 012): a nested value under a declared
        // extra key must not knock the spec out of the index.
        let Ok(fm) = parse_frontmatter_with(&raw, &cfg.frontmatter.extra_known_keys) else {
            continue; // compile reports the V-002/V-013; the index skips it
        };
        let mut units: Vec<(SourceField, Unit, bool)> = Vec::new();
        for u in &fm.establishes {
            units.push((SourceField::Establishes, u.clone(), true));
        }
        for e in &fm.extends {
            if let Some(u) = &e.unit {
                units.push((SourceField::Extends, u.clone(), true));
            }
        }
        for r in &fm.refines {
            if let Some(u) = &r.unit {
                units.push((SourceField::Refines, u.clone(), true));
            }
        }
        for c in &fm.co_authority {
            units.push((SourceField::CoAuthority, c.unit.clone(), true));
        }
        for c in &fm.constrains {
            // A spec-scoped constraint (`target_specs`, no unit) claims no code
            // path; only a path-scoped constraint contributes a resolved unit
            // (spec 017).
            if let Some(u) = &c.unit {
                units.push((SourceField::Constrains, u.clone(), true));
            }
        }
        for r in &fm.references {
            if let Some(u) = &r.unit {
                units.push((SourceField::References, u.clone(), false));
            }
        }
        // A partial supersession transfers authority over a single unit to this
        // (superseding) spec, modeled as an owned resolved unit so the gate
        // treats the superseder as an owner of that unit's paths (spec 018). A
        // full or unit-less supersedes contributes no resolved unit here.
        for s in &fm.supersedes {
            if let Some(u) = s.partial_unit() {
                units.push((SourceField::Supersedes, u.clone(), true));
                // Spec 142 §3.1: only a live successor takes the unit away; a
                // superseded or retired one no longer holds anything.
                if !matches!(
                    fm.status,
                    spec_spine_types::Status::Superseded | spec_spine_types::Status::Retired
                ) {
                    handed_over.push((s.spec().to_string(), u.subject(), fm.id.clone()));
                }
            }
        }
        out.push(SpecInfo {
            id: fm.id,
            status: status_str(fm.status),
            implementation: fm.implementation,
            depends_on: fm.depends_on,
            amends: fm.amends,
            amendment_record: fm.amendment_record,
            units,
        });
    }
    // Spec 142 §3.1, amending spec 018 §4.3: the hand-off is exclusive. The
    // predecessor's own claim on a unit a live successor partially supersedes
    // stops owning it: it stays in the predecessor's mapping as a resolved unit
    // with `ownership: false`, so the history is visible, and it seeds no
    // implementing path, so the gate, `index owner` and coverage all name the
    // successor alone. A predecessor named by a short id matches by ordinal,
    // as compile resolves it (spec 015).
    if !handed_over.is_empty() {
        let ids: BTreeSet<String> = out.iter().map(|s| s.id.clone()).collect();
        for (pred, _, _) in &mut handed_over {
            *pred = crate::spec_id::resolve_spec_ref(pred, &ids);
        }
        for spec in &mut out {
            for (field, unit, ownership) in &mut spec.units {
                if !*ownership || matches!(field, SourceField::References) {
                    continue;
                }
                let subject = unit.subject();
                // A claim that itself came by hand-over is given up only when
                // the chain ends at a spec that keeps the unit. A cycle has no
                // such spec, and must not leave the unit with no owner.
                let given_up = if matches!(field, SourceField::Supersedes) {
                    hand_over_ends(&handed_over, &spec.id, &subject)
                } else {
                    handed_over
                        .iter()
                        .any(|(pred, u, _)| *u == subject && *pred == spec.id)
                };
                if given_up {
                    *ownership = false;
                }
            }
        }
    }
    Ok(out)
}

/// True when `from` hands `unit` on and some chain of hand-overs from it ends at
/// a spec that hands it to no one.
fn hand_over_ends(handed_over: &[(String, Unit, String)], from: &str, unit: &Unit) -> bool {
    let next = |id: &str| -> Vec<&str> {
        handed_over
            .iter()
            .filter(|(pred, u, succ)| pred == id && u == unit && succ != id)
            .map(|(_, _, succ)| succ.as_str())
            .collect()
    };
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut stack = next(from);
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let after = next(id);
        if after.is_empty() {
            return true;
        }
        stack.extend(after);
    }
    false
}

/// Route an unresolved unit's diagnostic by severity tier (spec 023 §3.1).
/// `resolve_unit` always produces the natural `I-0xx` hard error; this
/// reclassifies it, by first-match precedence, before it reaches the spec's
/// diagnostics:
///   1. non-owning edge (`references`)        -> `W-002` warning (any lifecycle)
///   2. owning edge on a draft / pending spec -> `W-001` warning
///   3. owning edge on a settled spec         -> the `I-0xx` error, unchanged
///
/// The downgrade never drops the unit: it always lands in exactly one tier and
/// is counted (FR-004). `W-001` / `W-002` are deliberately absent from
/// [`BLOCKING_CODES`], so a warned shard is not flagged stale by `index check`.
/// The original message (unit kind, path/id, reason) is preserved verbatim; only
/// the code changes, so the distinct, countable class carries the same evidence
/// as the error it replaces.
fn classify_unresolved(
    dst: &mut Diagnostics,
    produced: Diagnostics,
    owning: bool,
    in_flight: bool,
    planned: bool,
) {
    for d in produced.errors {
        // Spec 063 §3.2: an unresolved unit marked `planned` is not an
        // unresolved claim; it is a claim whose subject is openly not yet
        // written, so it produces no diagnostic at all rather than a
        // suppressed one. The caller passes `planned` false once the spec is
        // `complete` (spec 130 §3.1, amending 063 §3.2), so a finished spec's
        // absent unit classifies like any other claim on a settled spec. Everything else classifies exactly as spec 023
        // requires, so a path that is simply wrong is still caught and still
        // refused by `--fail-on-unresolved`. That asymmetry is the whole
        // safety argument: nobody marks a typo planned.
        if planned {
            continue;
        }
        if !owning {
            dst.warnings.push(Diagnostic {
                code: "W-002".to_string(),
                ..d
            });
        } else if in_flight {
            dst.warnings.push(Diagnostic {
                code: "W-001".to_string(),
                ..d
            });
        } else {
            dst.errors.push(d);
        }
    }
    // `resolve_unit` emits no warnings today; forward any for forward-compat.
    dst.warnings.extend(produced.warnings);
}

fn resolve_unit(
    repo_root: &Path,
    unit: &Unit,
    packages: &[spec_spine_types::PackageRecord],
    resolver: &Resolver,
    spec_id: &str,
    diagnostics: &mut Diagnostics,
) -> Vec<ResolvedLocation> {
    match unit {
        Unit::File { path, .. } => {
            let abs = repo_root.join(path);
            if abs.exists() {
                vec![ResolvedLocation {
                    file: path.clone(),
                    span: None,
                }]
            } else {
                diagnostics.errors.push(Diagnostic {
                    code: "I-004".to_string(),
                    message: format!("spec '{spec_id}' file unit '{path}' does not exist"),
                    path: Some(path.clone()),
                });
                Vec::new()
            }
        }
        // A directory subtree: resolve to the directory path itself (the gate
        // prefix-matches it against changed paths), requiring the directory to
        // exist (spec 016; I-007 mirrors OAP's missing-directory hard error).
        Unit::Directory { path, .. } => {
            if repo_root.join(path).is_dir() {
                vec![ResolvedLocation {
                    file: path.clone(),
                    span: None,
                }]
            } else {
                diagnostics.errors.push(Diagnostic {
                    code: "I-007".to_string(),
                    message: format!("spec '{spec_id}' directory unit '{path}' is not a directory"),
                    path: Some(path.clone()),
                });
                Vec::new()
            }
        }
        // A compilation unit by manifest name: resolve to the discovered
        // package's directory subtree (spec 016; I-003 = unknown crate). Hyphen
        // and underscore are interchangeable in the name (Rust crate convention).
        Unit::Crate { id, .. } => {
            let norm = id.replace('-', "_");
            match packages
                .iter()
                .find(|p| p.name == *id || p.name.replace('-', "_") == norm)
            {
                Some(pkg) => vec![ResolvedLocation {
                    file: pkg.path.clone(),
                    span: None,
                }],
                None => {
                    diagnostics.errors.push(Diagnostic {
                        code: "I-003".to_string(),
                        message: format!(
                            "spec '{spec_id}' crate unit '{id}' does not match any discovered package"
                        ),
                        path: None,
                    });
                    Vec::new()
                }
            }
        }
        // A Rust module by `::`-qualified path (spec 016; I-008 = unresolved,
        // distinct from the symbol band's I-005).
        Unit::Module { id, .. } => {
            let lookup = resolver.lookup(Namespace::Module, id);
            if !matches!(lookup, Lookup::Resolved(_)) {
                diagnostics.errors.push(Diagnostic {
                    code: "I-008".to_string(),
                    message: format!(
                        "spec '{spec_id}' module unit '{id}' did not resolve{}",
                        lookup.diagnostic_suffix()
                    ),
                    path: None,
                });
            }
            lookup.locations()
        }
        Unit::Section { file, anchor, .. } => {
            let abs = repo_root.join(file);
            let span = fs::read_to_string(&abs)
                .ok()
                .and_then(|content| sections::resolve_section(&content, file, anchor));
            match span {
                Some(span) => vec![ResolvedLocation {
                    file: file.clone(),
                    span: Some(span),
                }],
                None => {
                    diagnostics.errors.push(Diagnostic {
                        code: "I-006".to_string(),
                        message: format!(
                            "spec '{spec_id}' section unit '{anchor}' not found in {file}"
                        ),
                        path: Some(file.clone()),
                    });
                    Vec::new()
                }
            }
        }
        Unit::Symbol { id, .. } => {
            let lookup = resolver.lookup(Namespace::Symbol, id);
            if !matches!(lookup, Lookup::Resolved(_)) {
                diagnostics.errors.push(Diagnostic {
                    code: "I-005".to_string(),
                    message: format!(
                        "spec '{spec_id}' symbol unit '{id}' did not resolve{}",
                        lookup.diagnostic_suffix()
                    ),
                    path: None,
                });
            }
            lookup.locations()
        }
    }
}

/// How many opening lines of a file a `// Spec:` comment header may claim from
/// (spec 075 §3.1). The value shipped with spec 029 and is declared, not chosen:
/// changing it would move ownership in every adopter corpus at once.
pub const COMMENT_HEADER_CLAIM_WINDOW: usize = 16;

/// The last line the near-miss scan reads for a header below the claim window
/// (spec 075 §3.6). Measured on this repository's tree at the time: the
/// scanner's own recognizer found no resolving header in lines 17 to 64, and
/// past 64 found only embedded file content, in the generated module spec 092
/// §3.4 has since removed. That was not a misplaced header either, which is the
/// reason the window stops here.
pub const COMMENT_HEADER_REPORT_WINDOW: usize = 64;

/// Scan package source files for a `// Spec: <specs_dir>/NNN-slug/spec.md` header.
fn scan_comment_headers(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
    packages: &[spec_spine_types::PackageRecord],
    all_ids: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let mut links: Vec<(String, String)> = Vec::new();
    // The extension list is shared with the coverage universe (spec 029) so
    // the spec-binding scan and the coverage denominator agree on what a
    // source file is.
    for (file, content) in header_scan_files(cfg, repo_root, packages) {
        if let Some(id) = claim_in_window(&content, all_ids) {
            links.push((file, id));
        }
    }
    links.sort();
    links.dedup();
    links
}

/// Every file the header scans read, as `(repo-relative path, content)`:
/// `SOURCE_EXTS` inside a discovered package, `resolver_exclusions` pruned. One
/// enumeration for the claim scan and the near-miss scan (spec 075 §3.3), so
/// the two cannot disagree about which files were asked. A file that is not
/// UTF-8 is skipped by both, as the claim scan always has.
fn header_scan_files(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
    packages: &[spec_spine_types::PackageRecord],
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pkg in packages {
        let pkg_dir = repo_root.join(&pkg.path);
        for file in walk_source(
            &pkg_dir,
            SOURCE_EXTS,
            repo_root,
            &cfg.index.resolver_exclusions,
            &cfg.layout,
        ) {
            if let Ok(content) = fs::read_to_string(&file) {
                out.push((rel_posix(repo_root, &file), content));
            }
        }
    }
    out
}

/// §3.2 steps 1 to 3 (spec 075): the reference a line offers, when the line is
/// a claim attempt. Leading whitespace is trimmed, **at most one** `//` or `#`
/// marker is stripped (the marker is optional), and the rest must begin with
/// `Spec:`. Declared as it shipped, looser than the documented form on purpose:
/// narrowing it would withdraw claims that resolve today.
fn header_attempt(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let body = t
        .strip_prefix("//")
        .or_else(|| t.strip_prefix('#'))
        .unwrap_or(t);
    body.trim_start().strip_prefix("Spec:").map(str::trim)
}

/// The spec a file claims through its header: the first claim attempt inside
/// the window decides, resolving or not (spec 075 §3.2). An unresolvable
/// attempt therefore shadows a valid header below it.
fn claim_in_window(content: &str, all_ids: &BTreeSet<String>) -> Option<String> {
    content
        .lines()
        .take(COMMENT_HEADER_CLAIM_WINDOW)
        .find_map(header_attempt)
        .and_then(|reference| spec_id_from_path(reference, all_ids))
}

/// The near misses in one file's content (spec 075 §3.3), in line order.
///
/// Inside the claim window, up to and including the first claim attempt: a
/// `//! Spec:` line is a `doc-comment-marker` (it is not an attempt, so it does
/// not stop the scan), and an attempt that does not resolve is `unknown-spec`.
/// When nothing inside the window claimed, a resolving header on lines after
/// the claim window through [`COMMENT_HEADER_REPORT_WINDOW`] is
/// `outside-window`. A file that claims inside the window reports no
/// `outside-window` miss, because nothing was missed.
pub fn near_miss_headers_in(
    path: &str,
    content: &str,
    all_ids: &BTreeSet<String>,
) -> Vec<spec_spine_types::NearMissHeader> {
    use spec_spine_types::{NearMissHeader, NearMissReason};
    let miss = |line: usize, reason: NearMissReason, spec_id: Option<String>| NearMissHeader {
        path: path.to_string(),
        line,
        reason,
        spec_id,
    };
    let mut out = Vec::new();
    let mut claimed = false;
    for (i, line) in content
        .lines()
        .take(COMMENT_HEADER_CLAIM_WINDOW)
        .enumerate()
    {
        if let Some(rest) = line.trim_start().strip_prefix("//!")
            && let Some(reference) = rest.trim_start().strip_prefix("Spec:")
        {
            let id = spec_id_from_path(reference.trim(), all_ids);
            out.push(miss(i + 1, NearMissReason::DocCommentMarker, id));
            continue;
        }
        if let Some(reference) = header_attempt(line) {
            match spec_id_from_path(reference, all_ids) {
                Some(_) => claimed = true,
                None => out.push(miss(i + 1, NearMissReason::UnknownSpec, None)),
            }
            break;
        }
    }
    if !claimed {
        let below = content
            .lines()
            .enumerate()
            .take(COMMENT_HEADER_REPORT_WINDOW)
            .skip(COMMENT_HEADER_CLAIM_WINDOW);
        for (i, line) in below {
            if let Some(id) = header_attempt(line).and_then(|r| spec_id_from_path(r, all_ids)) {
                out.push(miss(i + 1, NearMissReason::OutsideWindow, Some(id)));
            }
        }
    }
    out
}

/// Every near miss across the header scan's file universe, sorted by path then
/// line (spec 075 §3.3). Computed on read for the coverage report; no index
/// shard records it (§2, D-2).
///
/// The spec ids are discovered from the corpus exactly as [`index`] discovers
/// them, so "resolves" means what it means to the claim scan.
pub(crate) fn near_miss_headers(
    cfg: &spec_spine_types::Config,
    repo_root: &Path,
    packages: &[spec_spine_types::PackageRecord],
) -> Result<Vec<spec_spine_types::NearMissHeader>, Error> {
    let all_ids: BTreeSet<String> = discover_specs(cfg, repo_root)?
        .into_iter()
        .map(|s| s.id)
        .collect();
    let mut out: Vec<_> = header_scan_files(cfg, repo_root, packages)
        .into_iter()
        .flat_map(|(path, content)| near_miss_headers_in(&path, &content, &all_ids))
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path).then(a.line.cmp(&b.line)));
    out.dedup();
    Ok(out)
}

/// Extract the spec id from a `<specs_dir>/NNN-slug/spec.md` reference: every
/// trailing `/spec.md` is trimmed and the final segment must be a corpus id
/// (spec 075 §3.2 step 4). Not a path check, as shipped.
fn spec_id_from_path(reference: &str, all_ids: &BTreeSet<String>) -> Option<String> {
    let trimmed = reference.trim_end_matches("/spec.md");
    let candidate = trimmed.rsplit('/').next().unwrap_or(trimmed);
    all_ids.contains(candidate).then(|| candidate.to_string())
}

/// The aggregate content hash's key for the inputs sidecar (spec 141 3.4).
/// The other keys are `spec:<id>` and `package:<path>`, so a bare word cannot
/// collide with one.
const INPUTS_KEY: &str = "inputs";

/// The inputs sidecar's file name under `codebase-index/` (spec 141 3.2).
pub const INPUTS_FILE: &str = "inputs.json";

/// The aggregate's value for the sidecar: [`shard::inputs_fold`] over its
/// `(path, contentHash)` pairs.
fn inputs_fold(inputs: &IndexInputs) -> String {
    shard::inputs_fold(inputs.inputs.iter().map(|(p, d)| (p, &d.content_hash)))
}

/// Repo-relative POSIX path of a spec's `spec.md` (the dir name equals the id,
/// enforced by compile's V-001), e.g. `specs/022-index-sharding/spec.md`.
///
/// `pub(crate)` since spec 033: the coupling gate parses this same shape back
/// into an id, and a builder and a parser that disagree about it is exactly the
/// defect 036 fixes. A trailing slash on the configured `specs_dir` is trimmed,
/// so `specs` and `specs/` name one file instead of the second producing
/// `specs//<id>/spec.md`.
pub(crate) fn spec_md_rel(specs_dir: &str, id: &str) -> String {
    format!("{}/{id}/spec.md", specs_dir.trim_end_matches('/'))
}

/// The source files backing this mapping's resolved `symbol`/`section`/`module`
/// spans (spec 004 §3.5). They are folded into the spec shard hash so a
/// source-line shift that moves a committed span stales exactly that spec's
/// shard. `file`/`directory`/`crate` units carry no span and contribute nothing.
fn span_files_for_mapping(m: &TraceMapping) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for ru in &m.resolved_units {
        if matches!(
            ru.unit,
            Unit::Section { .. } | Unit::Symbol { .. } | Unit::Module { .. }
        ) {
            for loc in &ru.locations {
                if loc.span.is_some() {
                    out.insert(loc.file.clone());
                }
            }
        }
    }
    out
}

/// The hash a per-spec index shard self-describes: its `spec.md` and its span-
/// backing source files. Nothing global: since spec 141 the config and the
/// extra hashed inputs are recorded in the inputs sidecar instead, so an edit
/// to one of them stales that one file rather than every shard.
fn spec_shard_hash(repo_root: &Path, spec_md_rel: &str, span_files: &BTreeSet<String>) -> String {
    let mut pieces: Vec<(String, String)> = Vec::new();
    if let Ok(content) = fs::read_to_string(repo_root.join(spec_md_rel)) {
        pieces.push((spec_md_rel.to_string(), content));
    }
    for rel in span_files {
        if let Ok(content) = fs::read_to_string(repo_root.join(rel)) {
            pieces.push((rel.clone(), content));
        }
    }
    hash::content_hash(pieces)
}

/// The manifest path for a discovered package (`<path>/Cargo.toml` for Rust,
/// `<path>/package.json` for npm), repo-relative POSIX.
fn package_manifest_rel(package: &PackageRecord) -> String {
    let file = match package.kind {
        PackageKind::RustLib | PackageKind::RustBin | PackageKind::RustLibBin => "Cargo.toml",
        PackageKind::NpmPackage | PackageKind::NpmWorkspace => "package.json",
    };
    if package.path == "." || package.path.is_empty() {
        file.to_string()
    } else {
        format!("{}/{file}", package.path)
    }
}

/// The hash a per-package index shard self-describes: its manifest, and
/// nothing global (spec 141). npm and cargo manifests fold as their governance
/// projection (spec 004 §3.5; cargo added by spec 027): a dependabot-class
/// dependency bump leaves the shard fresh, while a change to a field the
/// indexer reads (name / version / workspaces / spec-metadata / package kind)
/// stales it.
fn package_shard_hash(
    repo_root: &Path,
    package: &PackageRecord,
    cfg: &spec_spine_types::Config,
) -> String {
    let manifest_rel = package_manifest_rel(package);
    let mut pieces: Vec<(String, String)> = Vec::new();
    if let Ok(content) = fs::read_to_string(repo_root.join(&manifest_rel)) {
        let piece = if manifest_rel.ends_with("package.json") {
            crate::manifest::npm_hash_projection(&content, &cfg.manifest.metadata_namespace)
                .unwrap_or(content)
        } else if manifest_rel.ends_with("Cargo.toml") {
            crate::manifest::cargo_hash_projection(&content).unwrap_or(content)
        } else {
            content
        };
        pieces.push((manifest_rel, piece));
    }
    hash::content_hash(pieces)
}

fn glob_files(repo_root: &Path, pattern: &str) -> Vec<PathBuf> {
    let joined = repo_root.join(pattern);
    let mut out: Vec<PathBuf> = match glob::glob(&joined.to_string_lossy()) {
        Ok(paths) => paths
            .filter_map(std::result::Result::ok)
            .filter(|p| p.is_file())
            .collect(),
        Err(_) => Vec::new(),
    };
    out.sort();
    out.dedup();
    out
}

/// Sorted source files under `dir` (by extension), pruning
/// `index.resolver_exclusions` and the declared `layout.state_dir`. Shared with
/// the coverage universe (spec 029).
///
/// `layout` is passed whole rather than as an exclusion entry because spec 036
/// 3.5 makes the state root its own decision: no `resolver_exclusions` entry
/// can express it (that list matches directory *names*, not path prefixes) and
/// none may cancel it.
pub(crate) fn walk_source(
    dir: &Path,
    exts: &[&str],
    repo_root: &Path,
    exclusions: &[String],
    layout: &LayoutConfig,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(dir, exts, repo_root, exclusions, layout, &mut out);
    out.sort();
    out
}

fn walk(
    dir: &Path,
    exts: &[&str],
    repo_root: &Path,
    exclusions: &[String],
    layout: &LayoutConfig,
    out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if territory_pruned(repo_root, &path, exclusions, layout) {
            continue;
        }
        if path.is_dir() {
            walk(&path, exts, repo_root, exclusions, layout, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| exts.contains(&e))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

/// One entry beneath a claimed directory (spec 066 3.2).
///
/// A symlink is carried as its own target text rather than as the thing it
/// points at, which is what keeps the walk from following it.
pub(crate) enum TerritoryEntry {
    /// A regular file. The caller reads its bytes.
    File(PathBuf),
    /// A symlink, never followed: `target` is the link text as stored.
    Symlink { path: PathBuf, target: String },
}

/// Everything beneath `dir`, at any depth, for hashing a claimed subtree
/// (spec 066 3.2). Sorted by path.
///
/// Three differences from [`walk_source`], each required rather than incidental:
///
/// - **No extension filter.** A unit that claims a directory claims what is in
///   it, not the subset that happens to compile; `SOURCE_EXTS` would find zero
///   files under a markdown-only subtree and hash nothing at all (spec 066 D-3).
/// - **Symlinks are not followed.** Recursion is decided by `symlink_metadata`
///   (an `lstat`), never `is_dir`, which follows links: a cycle inside a claimed
///   subtree would otherwise make this walk diverge, and a link out of the tree
///   would pull in content the repository does not own (spec 066 D-4).
/// - **It returns entries, not paths**, so the caller can tell a file it must
///   read from a link it must not.
///
/// The pruning is deliberately identical to `walk_source`'s and lives here for
/// that reason: `index.resolver_exclusions` plus the declared `layout.state_dir`
/// (spec 036 3.5), which no exclusions entry can express or cancel. Spec 066 3.2
/// makes the single-sourcing normative, because two walkers that drifted would
/// silently change what an attestation covers and nothing would fail.
pub(crate) fn walk_territory(
    dir: &Path,
    repo_root: &Path,
    exclusions: &[String],
    layout: &LayoutConfig,
) -> Vec<TerritoryEntry> {
    let mut out = Vec::new();
    walk_territory_inner(dir, repo_root, exclusions, layout, &mut out);
    out.sort_by(|a, b| territory_path(a).cmp(territory_path(b)));
    out
}

fn territory_path(entry: &TerritoryEntry) -> &Path {
    match entry {
        TerritoryEntry::File(path) => path,
        TerritoryEntry::Symlink { path, .. } => path,
    }
}

fn walk_territory_inner(
    dir: &Path,
    repo_root: &Path,
    exclusions: &[String],
    layout: &LayoutConfig,
    out: &mut Vec<TerritoryEntry>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if is_excluded(repo_root, &path, exclusions)
            || layout.is_state_path(&rel_posix(repo_root, &path))
        {
            continue;
        }
        // `symlink_metadata` does not follow the link, which is the whole point:
        // `is_dir` would, and a cycle would then recurse without bound.
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            // An unreadable link still contributes its path, with empty target
            // text: dropping it would hide a claimed entry from the hash.
            let target = fs::read_link(&path)
                .map(|t| t.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(TerritoryEntry::Symlink { path, target });
        } else if meta.is_dir() {
            walk_territory_inner(&path, repo_root, exclusions, layout, out);
        } else {
            out.push(TerritoryEntry::File(path));
        }
    }
}

/// Whether the territory walk skips `path` (spec 066 3.2): a resolver exclusion
/// or the declared state root. One predicate, so [`walk_territory`] and
/// [`empty_territory_dirs`] cannot disagree about what a subtree contains.
fn territory_pruned(
    repo_root: &Path,
    path: &Path,
    exclusions: &[String],
    layout: &LayoutConfig,
) -> bool {
    if is_excluded(repo_root, path, exclusions) {
        return true;
    }
    let rel = rel_posix(repo_root, path);
    // Spec 036 §3.5: the declared state root, which no `resolver_exclusions`
    // entry can express or cancel. Spec 092 §3.8: the configured derived root,
    // for the same reason and with the same force. `resolver_exclusions`
    // matches path COMPONENTS, so the default `.derived` was reachable as one
    // and a nested `.statecraft/derived` is not: expressing it there would take
    // the form `derived`, which excludes every directory of that name anywhere
    // in the tree. Compiler output is compiler output wherever it is
    // configured to sit, and the walks should not need a configuration key to
    // know what the tool itself wrote.
    layout.is_state_path(&rel) || layout.is_derived_path(&rel)
}

/// The directories at or beneath `dir` that the territory walk reaches and that
/// hold nothing it does not prune: the empty and wholly pruned directories a
/// snapshot records as `d` pieces (spec 070 §3.3.1). Sorted by path.
///
/// Leaves only. A directory whose sole children are empty directories is not
/// itself empty, so the pieces sit at the directories that are. `dir` is
/// included when it is such a leaf. Symlinks count as children and are never
/// followed, exactly as in [`walk_territory`].
pub(crate) fn empty_territory_dirs(
    dir: &Path,
    repo_root: &Path,
    exclusions: &[String],
    layout: &LayoutConfig,
) -> Vec<PathBuf> {
    fn visit(
        dir: &Path,
        repo_root: &Path,
        exclusions: &[String],
        layout: &LayoutConfig,
        out: &mut Vec<PathBuf>,
    ) {
        // A directory that cannot be read is not known to be empty, and
        // `walk_territory` yields nothing for it either. Emitting a `d` piece
        // here would make the snapshot's piece set disagree with the file set
        // `attest --spec` hashes, which spec 070 §3.3.1 requires them not to do.
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut children = 0usize;
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        for path in paths {
            if territory_pruned(repo_root, &path, exclusions, layout) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            children += 1;
            if meta.is_dir() && !meta.file_type().is_symlink() {
                visit(&path, repo_root, exclusions, layout, out);
            }
        }
        if children == 0 {
            out.push(dir.to_path_buf());
        }
    }
    let mut out = Vec::new();
    visit(dir, repo_root, exclusions, layout, &mut out);
    out.sort();
    out
}

fn collapse_sources(sources: &BTreeSet<TraceSource>) -> TraceSource {
    if sources.len() > 1 {
        TraceSource::Multiple
    } else {
        *sources.iter().next().unwrap_or(&TraceSource::SpecEdge)
    }
}

/// A short id (`001`) resolves to the full id (`001-slug`) by unique prefix.
fn resolve_id(short: &str, all_ids: &BTreeSet<String>) -> String {
    crate::spec_id::resolve_spec_ref(short, all_ids)
}

/// A stable canonical string for a unit, for deterministic sorting.
fn canonical_unit(unit: &Unit) -> String {
    match unit {
        Unit::File { path, .. } => format!("file:{path}"),
        Unit::Section { file, anchor, .. } => format!("section:{file}#{anchor}"),
        Unit::Symbol { id, .. } => format!("symbol:{id}"),
        Unit::Directory { path, .. } => format!("directory:{path}"),
        Unit::Crate { id, .. } => format!("crate:{id}"),
        Unit::Module { id, .. } => format!("module:{id}"),
    }
}

fn status_str(status: spec_spine_types::Status) -> String {
    use spec_spine_types::Status::*;
    match status {
        Draft => "draft",
        Approved => "approved",
        Superseded => "superseded",
        Retired => "retired",
    }
    .to_string()
}

// ===== spec 050: which paths any content hash witnesses =====

/// Every repo-relative path that contributes to some content hash the index
/// computes (spec 050 §3.1).
///
/// Derived from the same code that builds the hashes rather than restated
/// beside it: a second list of what is hashed would be wrong the first time the
/// first list changed, and this whole spec exists because a reader's model of
/// the hash inputs was wrong. The four contributors, in the order the hashers
/// consume them:
///
/// - each spec's `spec.md` ([`spec_shard_hash`]),
/// - each mapping's span-backing files ([`span_files_for_mapping`]): a `file`,
///   `directory` or `crate` unit carries no span and contributes nothing, which
///   is precisely the gap this spec names,
/// - each discovered package's manifest ([`package_shard_hash`]),
/// - `spec-spine.toml` and every `[index] extra_hashed_inputs` match
///   ([`crate::shard::global_inputs_hash`]).
///
/// A path under `layout.state_dir` never appears: spec 036 excludes state from
/// every content hash, and `global_inputs_hash` filters it out by the same rule.
pub fn witnessed_paths(cfg: &Config, repo_root: &Path, index: &CodebaseIndex) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    for m in &index.traceability.mappings {
        out.insert(spec_md_rel(&cfg.layout.specs_dir, &m.spec_id));
        out.extend(span_files_for_mapping(m));
    }
    for p in &index.packages {
        out.insert(package_manifest_rel(p));
    }
    let cfg_path = repo_root.join("spec-spine.toml");
    if cfg_path.is_file() {
        out.insert(rel_posix(repo_root, &cfg_path));
    }
    for pattern in &cfg.index.extra_hashed_inputs {
        for file in glob_files(repo_root, pattern) {
            let rel = rel_posix(repo_root, &file);
            if cfg.layout.is_state_path(&rel) {
                continue;
            }
            out.insert(rel);
        }
    }
    out
}

/// A claimed path that exists on disk and that no content hash covers
/// (spec 050 §3.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnwitnessedClaim {
    pub spec_id: String,
    pub path: String,
    /// Covered by a `[lint] unwitnessed_allowed` pattern: this corpus has
    /// decided the gap is deliberate. Still counted and still reported by
    /// `index check`; only `L-008` is suppressed (spec 050).
    pub allowed: bool,
}

/// True when a `[lint] unwitnessed_allowed` pattern covers the path.
fn is_allowed_unwitnessed(cfg: &Config, path: &str) -> bool {
    cfg.lint
        .unwitnessed_allowed
        .iter()
        .any(|pat| glob::Pattern::new(pat).is_ok_and(|p| p.matches(path)))
}

/// Every ownership-bearing claimed path that exists and is unwitnessed, sorted.
///
/// A path that does **not** exist is excluded: it is already diagnosed as an
/// unresolved unit (`W-001` / `W-002`, spec 023), and telling a specify-first
/// corpus that a file it has not written yet is also not hashed would put a
/// second warning on every pending claim.
pub fn unwitnessed_claims(
    cfg: &Config,
    repo_root: &Path,
    index: &CodebaseIndex,
) -> Vec<UnwitnessedClaim> {
    let witnessed = witnessed_paths(cfg, repo_root, index);
    let mut out: BTreeSet<UnwitnessedClaim> = BTreeSet::new();
    for m in &index.traceability.mappings {
        for ru in m.resolved_units.iter().filter(|ru| ru.ownership) {
            for loc in &ru.locations {
                // A directory-form claim is a prefix, not a file: it witnesses
                // nothing itself, and the files under it are judged on their
                // own. Reporting the prefix would name a path that cannot be
                // hashed rather than one that is not.
                if loc.file.ends_with('/') {
                    continue;
                }
                if witnessed.contains(&loc.file) {
                    continue;
                }
                // Spec 036 / `L-006`: a claim inside the ungoverned state root
                // is already an error-tier diagnosis, and "and it is not
                // hashed" is noise on a path that has to move regardless.
                if cfg.layout.is_state_path(&loc.file) {
                    continue;
                }
                if !repo_root.join(&loc.file).is_file() {
                    continue;
                }
                out.insert(UnwitnessedClaim {
                    spec_id: m.spec_id.clone(),
                    path: loc.file.clone(),
                    allowed: is_allowed_unwitnessed(cfg, &loc.file),
                });
            }
        }
    }
    out.into_iter().collect()
}

// ===== spec 048: who owns this path =====

/// How a spec comes to own a path.
///
/// The kinds are separate because a consumer's next decision depends on which
/// one it is: a `Unit` owner claimed the path deliberately, a `Floor` owner has
/// it only through a package manifest (which counts for `C-001` and counts as
/// debt for coverage, spec 029), and a `Header` owner is named by the file
/// itself. Collapsing them into a flat list of spec ids would reproduce exactly
/// the ambiguity spec 029 was written to remove.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OwnerKind {
    /// An ownership-bearing resolved unit claim covers the path.
    Unit,
    /// Only a package's `[package.metadata.<ns>].spec` covers it.
    Floor,
    /// A `// Spec:` comment header in the file names this spec.
    Header,
    /// The gate counts this spec an owner without a direct claim: it supersedes
    /// one that has a claim, or it amends the spec whose `spec.md` this is.
    Inherited,
}

/// One spec's link to a path, with the claim that produced it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerLink {
    pub spec_id: String,
    pub kind: OwnerKind,
    /// The claim itself: the unit's location, the package directory, the file,
    /// or, for `Inherited`, the relation that conferred the authority.
    pub claim: String,
    /// The front matter's name for the edge behind the claim (spec 255 §3.1).
    /// A floor and a header claim the file outright, so theirs is
    /// `establishes`. Absent when there is no relation to name, which is not
    /// any particular edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<String>,
}

/// Who owns one path (spec 048 §3.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerReport {
    pub path: String,
    /// Sorted by spec id, then by kind. Empty when nothing owns the path, which
    /// is a true and common answer rather than an error.
    pub owners: Vec<OwnerLink>,
}

/// Freshness-guarded owner query: refuses a stale committed index (exit 1).
///
/// An owner answer read off a stale ledger is the one kind of wrong answer this
/// verb must never give, because its caller is deciding what to edit.
pub fn owner(cfg: &Config, repo_root: &Path, path: &str) -> Result<OwnerReport, Error> {
    guard_committed_index(cfg, repo_root)?;
    let registry = crate::compile::load_committed_registry(cfg, repo_root)?;
    let index = load_committed_index(cfg, repo_root)?;
    Ok(owner_with(cfg, &registry, &index, path))
}

/// Pure owner query over already-loaded artifacts.
///
/// The id set is [`crate::couple::owners_for_path`]'s, verbatim, so this verb
/// and a `C-001` decision cannot disagree. Only the attribution is computed
/// here, and it is computed with the predicates [`crate::coverage::classify`]
/// already uses, so the report and the ratchet cannot disagree either.
pub fn owner_with(
    cfg: &Config,
    registry: &Registry,
    index: &CodebaseIndex,
    path: &str,
) -> OwnerReport {
    let specs_dir = cfg.layout.specs_dir.as_str();
    let superseders = crate::couple::build_superseders(registry);
    // Empty hunks: the whole-file interpretation the gate already defines. With
    // no diff there are no hunks, and every owner whose span is in the file is
    // the right answer to "who owns this file".
    let ids = crate::couple::owners_for_path(specs_dir, path, &[], index, &superseders);

    let mut owners: Vec<OwnerLink> = Vec::new();
    let mut inherited: Vec<&String> = Vec::new();
    for id in &ids {
        let before = owners.len();
        for m in index
            .traceability
            .mappings
            .iter()
            .filter(|m| &m.spec_id == id)
        {
            for ru in m.resolved_units.iter().filter(|ru| ru.ownership) {
                for loc in ru.locations.iter().filter(|l| claim_covers(&l.file, path)) {
                    owners.push(OwnerLink {
                        spec_id: id.clone(),
                        kind: OwnerKind::Unit,
                        claim: format!("{} ({})", loc.file, source_field_name(ru.source_field)),
                        edge: Some(source_field_name(ru.source_field).to_string()),
                    });
                }
            }
            // A header claims exactly the file it sits in, never a subtree.
            // `Multiple` on a file path means a header agreed with another
            // source, which is how `classify` reads it too.
            for ip in m.implementing_paths.iter().filter(|ip| ip.path == path) {
                if matches!(
                    ip.source,
                    TraceSource::CommentHeader | TraceSource::Multiple
                ) {
                    owners.push(OwnerLink {
                        spec_id: id.clone(),
                        kind: OwnerKind::Header,
                        claim: format!("{path} (// Spec: header)"),
                        edge: Some("establishes".to_string()),
                    });
                }
            }
        }
        for p in index
            .packages
            .iter()
            .filter(|p| p.spec_ref.as_deref() == Some(id.as_str()))
            .filter(|p| package_covers(&p.path, path))
        {
            owners.push(OwnerLink {
                spec_id: id.clone(),
                kind: OwnerKind::Floor,
                claim: format!("{} (package manifest)", p.path),
                edge: Some("establishes".to_string()),
            });
        }
        if owners.len() == before {
            inherited.push(id);
        }
    }
    // In the gate's set with no direct claim: supersession transfer, or the
    // amends widening on a `spec.md` path. Both are rules the gate applies and
    // this verb reports rather than hides. The successors are those of the
    // specs that do have a claim, since only a claim is transferred.
    let successors: BTreeSet<String> = owners
        .iter()
        .flat_map(|o| crate::couple::transitive_superseders(&o.spec_id, &superseders))
        .collect();
    for id in inherited {
        let (claim, edge) = inherited_reason(
            specs_dir,
            path,
            id,
            index,
            &superseders,
            successors.contains(id),
        );
        owners.push(OwnerLink {
            spec_id: id.clone(),
            kind: OwnerKind::Inherited,
            claim,
            edge: edge.map(str::to_string),
        });
    }
    owners.sort_by(|a, b| (&a.spec_id, a.kind, &a.claim).cmp(&(&b.spec_id, b.kind, &b.claim)));
    owners.dedup();
    OwnerReport {
        path: path.to_string(),
        owners,
    }
}

/// Why a spec holds authority it never claimed directly, and the edge that
/// says so. `is_successor` is whether a claim on this path was transferred to
/// it: a spec can supersede one that has nothing to do with the path.
fn inherited_reason(
    specs_dir: &str,
    path: &str,
    id: &str,
    index: &CodebaseIndex,
    superseders: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    is_successor: bool,
) -> (String, Option<&'static str>) {
    if is_successor {
        let predecessors: Vec<&str> = superseders
            .iter()
            .filter(|(_, succs)| succs.contains(id))
            .map(|(pred, _)| pred.as_str())
            .collect();
        let claim = format!("supersedes {}", predecessors.join(", "));
        return (claim, Some("supersedes"));
    }
    if let Some(amended) = crate::couple::spec_id_for_spec_md_path(specs_dir, path) {
        let mappings = &index.traceability.mappings;
        if mappings
            .iter()
            .any(|m| m.spec_id == id && m.amends.iter().any(|a| a == amended))
        {
            return (format!("amends {amended}"), Some("amends"));
        }
        if mappings
            .iter()
            .any(|m| m.spec_id == amended && m.amendment_record.as_deref() == Some(id))
        {
            return (format!("amendment record of {amended}"), Some("amends"));
        }
    }
    ("inherited".to_string(), None)
}

/// Exact match, or a directory-prefix match for a subtree claim: the same
/// reading [`crate::couple`] applies, spelled here so the report cannot drift
/// from it in the trailing-slash case.
fn claim_covers(claim: &str, path: &str) -> bool {
    claim == path
        || (claim.ends_with('/') && path.starts_with(claim))
        || path.starts_with(&format!("{claim}/"))
}

/// A package directory contains the path (`.` is the whole repository).
fn package_covers(pkg: &str, path: &str) -> bool {
    pkg == "." || pkg.is_empty() || path.starts_with(&format!("{}/", pkg.trim_end_matches('/')))
}

fn source_field_name(f: SourceField) -> &'static str {
    match f {
        SourceField::Establishes => "establishes",
        SourceField::Extends => "extends",
        SourceField::Refines => "refines",
        SourceField::Supersedes => "supersedes",
        SourceField::Amends => "amends",
        SourceField::CoAuthority => "co_authority",
        SourceField::Constrains => "constrains",
        SourceField::References => "references",
    }
}

// ===== spec 244: do two specs claim the same territory =====

/// One claim of a spec, as the spec declares it (spec 244 §3.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerritoryClaim {
    /// The edge that makes the claim (`establishes`, `extends`, ...), or
    /// `comment-header` for a `// Spec:` header.
    pub source: String,
    pub unit: Unit,
}

/// How closely two claims meet (spec 244 §3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverlapKind {
    SameTerritory,
    /// Both claims have recorded lines in one file, and the lines are apart.
    SameFile,
}

/// Two claims, one from each spec, that meet (spec 244 §3.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimOverlap {
    /// In the order of [`TerritoryOverlap::specs`].
    pub claims: [TerritoryClaim; 2],
    /// The path both cover. Absent when the claims were matched by identity
    /// and the index gives neither a location.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub kind: OverlapKind,
}

/// Why the index gives a claim no location (spec 244 §3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotComparedReason {
    Planned,
    Unresolved,
}

/// A claim that was matched by what it names and not by where it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UncomparedClaim {
    pub spec_id: String,
    pub claim: TerritoryClaim,
    pub reason: NotComparedReason,
}

/// What two specs both claim (spec 244). An answer about declarations and never
/// a clearance: specs that share nothing here can share a lockfile or an API.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerritoryOverlap {
    /// Ascending, whichever was named first (D-3).
    pub specs: [String; 2],
    pub overlaps: Vec<ClaimOverlap>,
    /// Empty when every claim was compared by where it is.
    pub not_compared: Vec<UncomparedClaim>,
}

/// A claim with the locations it is compared at.
struct LocatedClaim {
    claim: TerritoryClaim,
    locations: Vec<ResolvedLocation>,
    not_compared: Option<NotComparedReason>,
}

/// Compare two specs' claims through the committed ledger, refusing a stale one.
pub fn overlap(
    cfg: &Config,
    repo_root: &Path,
    a: &str,
    b: &str,
) -> Result<TerritoryOverlap, Error> {
    let registry = crate::traceability::fresh_committed_registry(cfg, repo_root)?;
    guard_committed_index(cfg, repo_root)?;
    let index = load_committed_index(cfg, repo_root)?;
    overlap_with(&registry, &index, a, b)
}

/// [`overlap`] over already-loaded artifacts.
pub fn overlap_with(
    registry: &Registry,
    index: &CodebaseIndex,
    a: &str,
    b: &str,
) -> Result<TerritoryOverlap, Error> {
    let mut specs = [
        crate::query::show(registry, a)?,
        crate::query::show(registry, b)?,
    ];
    if specs[0].id == specs[1].id {
        return Err(Error::Usage(format!(
            "'{a}' and '{b}' name one spec, {}: name two to compare",
            specs[0].id
        )));
    }
    specs.sort_by(|x, y| x.id.cmp(&y.id));
    let [left, right] = [
        located_claims(specs[0], index)?,
        located_claims(specs[1], index)?,
    ];

    let mut overlaps = Vec::new();
    for x in &left {
        for y in &right {
            for (path, kind) in claims_meet(x, y) {
                overlaps.push(ClaimOverlap {
                    claims: [x.claim.clone(), y.claim.clone()],
                    path,
                    kind,
                });
            }
        }
    }
    overlaps.sort_by_cached_key(|o| {
        (
            o.path.clone(),
            o.kind,
            claim_key(&o.claims[0]),
            claim_key(&o.claims[1]),
        )
    });
    let mut not_compared = Vec::new();
    for (spec, claims) in specs.iter().zip([&left, &right]) {
        for c in claims {
            if let Some(reason) = c.not_compared {
                not_compared.push(UncomparedClaim {
                    spec_id: spec.id.clone(),
                    claim: c.claim.clone(),
                    reason,
                });
            }
        }
    }
    Ok(TerritoryOverlap {
        specs: specs.map(|s| s.id.clone()),
        overlaps,
        not_compared,
    })
}

fn claim_key(claim: &TerritoryClaim) -> (String, String) {
    (
        claim.source.clone(),
        crate::query::unit_identity(&claim.unit),
    )
}

/// Every claim of one spec, sorted: its owning units as the index resolved
/// them, and the files whose header names it.
fn located_claims(
    spec: &spec_spine_types::SpecRecord,
    index: &CodebaseIndex,
) -> Result<Vec<LocatedClaim>, Error> {
    let mapping = index
        .traceability
        .mappings
        .iter()
        .find(|m| m.spec_id == spec.id)
        .ok_or_else(|| Error::NotFound(format!("the index has no entry for '{}'", spec.id)))?;
    // The index stores a unit without its `planned` flag; the registry has the
    // unit as declared.
    let declared = crate::query::owned_units(spec);
    let mut out = Vec::new();
    for ru in mapping
        .resolved_units
        .iter()
        .filter(|ru| ru.ownership && ru.source_field.is_ownership())
    {
        let unit = declared
            .iter()
            .find(|u| u.is_planned() && u.subject() == ru.unit)
            .map_or_else(|| ru.unit.clone(), |u| (*u).clone());
        let planned = unit.is_planned();
        let mut locations = ru.locations.clone();
        let mut not_compared = None;
        if locations.is_empty() {
            // A path is known before the file is written (D-4); a symbol,
            // crate or module is nowhere until the index finds it.
            let path = crate::query::unit_path(&unit);
            if path.is_none() || !planned {
                not_compared = Some(if planned {
                    NotComparedReason::Planned
                } else {
                    NotComparedReason::Unresolved
                });
            }
            locations.extend(path.map(|p| ResolvedLocation {
                file: p.to_string(),
                span: None,
            }));
        }
        out.push(LocatedClaim {
            claim: TerritoryClaim {
                source: source_field_name(ru.source_field).to_string(),
                unit,
            },
            locations,
            not_compared,
        });
    }
    for ip in &mapping.implementing_paths {
        // `Multiple` on a file means its header agrees with a unit; on a
        // package directory it can only be the manifest floor.
        let header = match ip.source {
            TraceSource::CommentHeader => true,
            TraceSource::Multiple => !index.packages.iter().any(|p| p.path == ip.path),
            TraceSource::SpecEdge | TraceSource::ManifestMetadata => false,
        };
        if header {
            out.push(LocatedClaim {
                claim: TerritoryClaim {
                    source: "comment-header".to_string(),
                    unit: Unit::File {
                        path: ip.path.clone(),
                        planned: false,
                    },
                },
                locations: vec![ResolvedLocation {
                    file: ip.path.clone(),
                    span: None,
                }],
                not_compared: None,
            });
        }
    }
    out.sort_by_cached_key(|c| claim_key(&c.claim));
    out.dedup_by(|x, y| x.claim == y.claim);
    Ok(out)
}

/// Where two claims meet: one answer for each shared path.
fn claims_meet(x: &LocatedClaim, y: &LocatedClaim) -> Vec<(Option<String>, OverlapKind)> {
    let mut met: std::collections::BTreeMap<String, OverlapKind> =
        std::collections::BTreeMap::new();
    for a in &x.locations {
        for b in &y.locations {
            let path = if territory_covers(&a.file, &b.file) {
                &b.file
            } else if territory_covers(&b.file, &a.file) {
                &a.file
            } else {
                continue;
            };
            let kind = match (a.span, b.span) {
                (Some(s), Some(t)) if s.end_line < t.start_line || t.end_line < s.start_line => {
                    OverlapKind::SameFile
                }
                _ => OverlapKind::SameTerritory,
            };
            met.entry(path.clone())
                .and_modify(|k| *k = (*k).min(kind))
                .or_insert(kind);
        }
    }
    if met.is_empty() && x.claim.unit.subject() == y.claim.unit.subject() {
        // Named alike and located on one side at most. The located side, when
        // there is one, says where.
        let path = x.locations.iter().chain(&y.locations).next();
        return vec![(path.map(|l| l.file.clone()), OverlapKind::SameTerritory)];
    }
    met.into_iter().map(|(p, k)| (Some(p), k)).collect()
}

/// [`claim_covers`], with a package at the repository root covering everything.
fn territory_covers(claim: &str, path: &str) -> bool {
    claim == "." || claim_covers(claim, path)
}
