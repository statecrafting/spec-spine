//! `spec-spine index`: write the per-spec/per-package index shards (spec 022)
//! under `<derived>/codebase-index/{by-spec,by-package}/`; `spec-spine index
//! check`: per-shard staleness; `spec-spine index render` / `index orphans`:
//! read-side projections of the committed shard set (spec 010; never recompute,
//! never check freshness); `spec-spine index coverage`: file-granular
//! ownership coverage of the tree against the committed shards (spec 029;
//! freshness-guarded like `couple`). The single monolithic `index.json` is no
//! longer emitted, so PRs touching different specs/packages write disjoint files.

use std::fs;
use std::path::Path;

use clap::Subcommand;
use spec_spine_core::shard::{self, BY_PACKAGE_DIR, BY_SPEC_DIR};
use spec_spine_core::{
    DiagnosticCounts, Freshness, IndexCheckReport, ReadDocument, UnwitnessedCounts, Versioning,
    annotate_unreadable, check_slice_freshness, committed_diagnostics, coverage_with_inventory,
    empty_universe, index, index_dir, index_freshness_report, index_inputs_file, index_shard_files,
    load_committed_index, load_committed_registry, partition_orphans, read_document,
    render_markdown, slices_path, verdict_tally,
};
use spec_spine_types::{
    Config, CoverageReport, Enumeration, Error, Inventory, InventoryProvenance, Verdict,
    verdict::verb,
};

use crate::load_repo_config;
use crate::out;

#[derive(Subcommand)]
pub enum IndexAction {
    /// Check the committed index against current inputs (the staleness gate).
    Check {
        /// Gate one named [index.slices] slice instead of the shard set.
        #[arg(long, value_name = "NAME")]
        slice: Option<String>,
        /// Fail (exit 1) if the committed index records any unresolved unit
        /// (`W-001` / `W-002`). Opt-in: specs 023 and 044 exist to let a corpus
        /// that ratifies before it builds carry these while work is under way.
        #[arg(long)]
        fail_on_unresolved: bool,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Render the committed index as markdown (a projection; never recomputes).
    Render,
    /// List orphaned specs from the committed index.
    Orphans {
        #[arg(long)]
        json: bool,
    },
    /// List the diagnostics the committed index records (spec 044).
    ///
    /// A read verb beside `orphans` and `coverage`: it recomputes nothing and
    /// never refuses, so a consumer reaches a structured fact without parsing
    /// `index render`'s markdown. The refusal lives on `check`.
    Diagnostics {
        #[arg(long)]
        json: bool,
    },
    /// Report which specs own one path, and how (spec 048).
    ///
    /// Calls the coupling gate's own owner derivation, so this answer and a
    /// `C-001` decision cannot disagree. The path need not exist on disk:
    /// asking who *would* own a file before creating it is a legitimate
    /// question, computed the same way.
    Owner {
        /// A repo-relative POSIX path.
        path: String,
        #[arg(long)]
        json: bool,
    },
    /// Report what two specs both claim (spec 244).
    ///
    /// Exits 0 whether or not they overlap: the answer is about what the two
    /// specs declare, and two that share nothing here can still share a
    /// generated file, a lockfile or an API.
    Overlap {
        /// A spec id, short or full.
        #[arg(value_name = "SPEC")]
        first: String,
        /// The spec to compare it with.
        #[arg(value_name = "SPEC")]
        second: String,
        #[arg(long)]
        json: bool,
    },
    /// Report which source files no spec specifically claims (spec 029).
    Coverage {
        #[arg(long)]
        json: bool,
        /// Fail (exit 1) unless every source file has a specific owning spec.
        #[arg(long)]
        fail_on_untraced: bool,
        /// The files `[coverage] governed_scope` may match, one repo-relative
        /// path per line, instead of asking git (spec 078). The git-free route.
        #[arg(long, value_name = "FILE")]
        paths_from: Option<std::path::PathBuf>,
    },
}

/// `index` (no action) writes the shard tree; `index check` verifies freshness.
pub fn run(repo: &Path, action: Option<&IndexAction>) -> Result<u8, Error> {
    let cfg = load_repo_config(repo)?;

    match action {
        Some(IndexAction::Render) => {
            let idx = load_committed_index(&cfg, repo)?;
            out!("{}", render_markdown(&cfg, &idx));
            Ok(0)
        }
        Some(IndexAction::Orphans { json }) => {
            let idx = load_committed_index(&cfg, repo)?;
            // Spec 052 3.1: the lifecycle half comes from the registry, since
            // the index shard records `spec_status` but not `implementation`
            // and adding it would restamp every shard for a read verb.
            //
            // An absent registry is an empty one, not an error. This verb
            // answered from the index alone before spec 052, and a read verb
            // that started failing because a *different* artifact is missing
            // would be a regression dressed as a feature. With no records
            // every orphan reads as in flight, which is the same "cannot say
            // otherwise" rule 3.1 applies per spec.
            let records = load_committed_registry(&cfg, repo)
                .map(|r| r.specs)
                .unwrap_or_default();
            let report = partition_orphans(&idx, &records);
            if *json {
                out!(
                    "{}",
                    read_document(&report, Versioning::Stamp(ReadDocument::IndexOrphans))?
                );
            } else if !report.orphaned.is_empty() || !report.in_flight.is_empty() {
                // Both groups are printed whenever either has members, so a
                // reader always sees which side of the partition an id fell on.
                // A corpus with no orphans at all stays silent, as it did
                // before spec 052: two headers and two "(none)" lines would be
                // noise on the answer "nothing to report".
                outln!("orphaned (claims nothing that resolves, and is not in flight):");
                if report.orphaned.is_empty() {
                    outln!("  (none)");
                }
                for id in &report.orphaned {
                    outln!("  {id}");
                }
                outln!();
                outln!("in flight (claims nothing that resolves yet; draft or pending):");
                if report.in_flight.is_empty() {
                    outln!("  (none)");
                }
                for id in &report.in_flight {
                    outln!("  {id}");
                }
            }
            Ok(0)
        }
        Some(IndexAction::Diagnostics { json }) => {
            let diags = committed_diagnostics(&cfg, repo)?;
            if *json {
                // Spec 074 §3.6: the listing sits under `items` in a versioned
                // object; the emitter wraps the array.
                out!(
                    "{}",
                    read_document(&diags, Versioning::Stamp(ReadDocument::IndexDiagnostics))?
                );
            } else {
                for d in &diags {
                    let at = d.path.as_deref().unwrap_or("-");
                    outln!("  {} [{}] [{}] {}", d.code, d.spec_id, at, d.message);
                }
            }
            Ok(0)
        }
        Some(IndexAction::Owner { path, json }) => {
            // Freshness-guarded inside `owner`: an owner answer read off a
            // stale ledger is the one wrong answer this verb must never give,
            // because its caller is deciding what to edit.
            let report = spec_spine_core::owner(&cfg, repo, path)?;
            if *json {
                out!(
                    "{}",
                    read_document(&report, Versioning::Stamp(ReadDocument::IndexOwner))?
                );
            } else {
                outln!("{}", report.path);
                if report.owners.is_empty() {
                    // A true and common answer on a specify-first corpus, and
                    // not a `NotFound`: nothing was asked for by name.
                    outln!("  (no spec owns this path)");
                }
                let width = report
                    .owners
                    .iter()
                    .map(|o| o.spec_id.chars().count())
                    .max()
                    .unwrap_or(0);
                for o in &report.owners {
                    outln!(
                        "  {:<width$}  {:<9}  {}",
                        o.spec_id,
                        owner_kind_label(o.kind),
                        o.claim,
                        width = width
                    );
                }
            }
            Ok(0)
        }
        Some(IndexAction::Overlap {
            first,
            second,
            json,
        }) => {
            let report = spec_spine_core::overlap(&cfg, repo, first, second)?;
            if *json {
                out!(
                    "{}",
                    read_document(&report, Versioning::Stamp(ReadDocument::IndexOverlap))?
                );
            } else {
                out!("{}", render_overlap(&report));
            }
            Ok(0)
        }
        Some(IndexAction::Coverage {
            json,
            fail_on_untraced,
            paths_from,
        }) => {
            // Spec 078 §3.6: a declared scope is matched against an inventory
            // the CLI supplies, because the core has no git. Nothing is
            // enumerated while the scope is empty, so a corpus that never sets
            // the key never needs git here.
            let inventory = if cfg.coverage.governed_scope.is_empty() {
                None
            } else {
                Some(match paths_from {
                    Some(file) => supplied_inventory(file)?,
                    None => tracked_inventory(repo)?,
                })
            };
            // Freshness-guarded inside `coverage`: a stale index is `Error::Stale`
            // (exit 1 since spec 132), so the report never describes the wrong
            // ledger.
            let report = coverage_with_inventory(&cfg, repo, inventory.as_ref())?;
            if *json {
                out!(
                    "{}",
                    read_document(&report, Versioning::Stamp(ReadDocument::IndexCoverage))?
                );
            } else {
                out!("{}", render_coverage(&report));
            }
            // Spec 052 3.2: an assertion over an empty set is vacuously true,
            // which is the wrong answer for a CI step whose whole purpose is to
            // assert. Reporting is unaffected: without the flag an empty
            // universe is still a true and useful thing to say.
            if let (true, Some(reason)) = (*fail_on_untraced, empty_universe(&report)) {
                eprintln!(
                    "coverage: {}.\n--fail-on-untraced asserts that every source file has a \
                     specific owning spec, and there are none to assert about. Nothing was \
                     verified.",
                    reason.explain()
                );
                return Ok(1);
            }
            Ok(if *fail_on_untraced && !report.is_fully_claimed() {
                1
            } else {
                0
            })
        }
        Some(IndexAction::Check {
            slice,
            fail_on_unresolved,
            json,
        }) => {
            // Spec 079 §3.2: for the index subject the two refusals arrive
            // apart, from one read. A `--slice` check has only one (the sidecar
            // hashes it compares carry no diagnostics), so it carries `None` and
            // keeps every word it printed before.
            let (freshness, partition, subject) = match slice {
                Some(name) => (
                    check_slice_freshness(&cfg, repo, name)?,
                    None,
                    format!("slice '{name}'"),
                ),
                None => {
                    let report = index_freshness_report(&cfg, repo)?;
                    (report.freshness(), Some(report), "index".to_string())
                }
            };
            // Spec 076 §3.1: the verdict above is already decided, and the tally
            // only adorns it. The same function the facades call (§3.4).
            let counts = verdict_tally(&cfg, repo);
            // Spec 050 3.3: the count of claimed paths no content hash covers.
            // Reporting only, never an exit code: `index check` is where a
            // person reads the word "fresh", and "fresh" is the word this
            // qualifies. Computed by the same core function the JSON facade
            // uses, so the two payloads cannot diverge.
            let unwitnessed = spec_spine_core::unwitnessed_counts(&cfg, repo);

            // Spec 044 3.3: staleness outranks unresolution. A stale index's
            // diagnostics describe a tree that no longer exists, so refusing
            // for them would name the wrong problem. The counts are still
            // reported either way; suppressing them would hide the number the
            // operator ran the command for.
            // `partition` is `None` only on the `--slice` arm bound above, which
            // compares sidecar hashes and carries no diagnostics at all, so
            // there is no blocking set for `is_some_and` to skip: the `false`
            // it yields there is the right answer and not a fall-through.
            let code = if partition.as_ref().is_some_and(|p| !p.blocking.is_empty()) {
                // Spec 080 §3.2, amending spec 069 §3.1: an unresolved claim is
                // a validation failure, not staleness. `check` composes this
                // verb, so the two must spend the same code on the same fact;
                // a caller must not have to know which one it invoked to know
                // what a code means. Checked first, so a tree holding a
                // blocking claim AND drift exits 1 (spec 062 §3.3's order).
                1
            } else if matches!(freshness, Freshness::Fresh) {
                if *fail_on_unresolved && counts.has_unresolved() {
                    1
                } else {
                    0
                }
            } else {
                // Spec 132 §3.2: staleness is a finding.
                1
            };

            if *json {
                // One shape, built in core (`IndexCheckReport`), so the facade
                // and this arm cannot drift; spec 034 pins them against each
                // other. `compile --check` keeps the bare freshness object:
                // index diagnostics are meaningless for the registry (3.1).
                // Spec 152 §3.1: the whole-index report answers drift alone and
                // carries each unresolved claim beside it; a `--slice` check has
                // no claims and keeps its bare verdict.
                let built = match &partition {
                    Some(p) => {
                        IndexCheckReport::from_freshness_report(p, counts.clone(), unwitnessed)
                    }
                    None => {
                        IndexCheckReport::with_unwitnessed(&freshness, counts.clone(), unwitnessed)
                    }
                };
                let report =
                    serde_json::to_value(built).map_err(|e| Error::Internal(e.to_string()))?;
                out::verdict(&Verdict::report(verb::INDEX_CHECK, code, report))?;
                return Ok(code);
            }

            let stale = matches!(freshness, Freshness::Stale { .. });
            match freshness {
                // Say the refusal on stdout too. `is fresh` is true on its own
                // axis even when the run refuses, and a reader seeing only that
                // line would take it for a pass. Prose is not the machine
                // surface (that is the exit code and `--json`, spec 034), but a
                // line that reads as a pass while the process exits 1 is worth
                // one clause to avoid.
                // One line for one fact. An earlier round printed this on
                // stdout *and* repeated it on stderr, which said the same thing
                // twice on two streams. `coverage --fail-on-untraced` reports
                // on stdout and lets the exit code carry the refusal; this
                // matches it.
                Freshness::Fresh if code == 1 => {
                    outln!(
                        "{subject} is fresh; --fail-on-unresolved refuses{}",
                        counts_suffix(&counts)
                    );
                    report_unwitnessed(&unwitnessed);
                }
                Freshness::Fresh => {
                    outln!("{subject} is fresh{}", counts_suffix(&counts));
                    report_unwitnessed(&unwitnessed);
                }
                // Spec 079 §3.3: an unresolved claim is reported as itself. The
                // remedy `STALE` carries is regeneration, and regeneration
                // provably does not clear a claim on a unit that does not
                // exist: `index` exits 0, writes the same bytes, and the next
                // read refuses identically.
                Freshness::Stale { .. }
                    if partition.as_ref().is_some_and(|p| !p.blocking.is_empty()) =>
                {
                    let p = partition.as_ref().expect("guarded above");
                    if !p.stale.is_empty() {
                        eprintln!("{subject} is STALE (run `spec-spine index` to refresh)");
                        if let Freshness::Stale { actual, .. } = p.stale_verdict() {
                            eprintln!("{}", annotate_unreadable(&actual, &counts.unreadable));
                        }
                    }
                    eprintln!(
                        "{subject}: UNRESOLVED CLAIM: {}",
                        p.unresolved_claim_summary()
                    );
                    for line in p.unresolved_claim_lines() {
                        eprintln!("{line}");
                    }
                }
                Freshness::Stale { expected, actual } => {
                    eprintln!("{subject} is STALE (run `spec-spine index` to refresh)");
                    // Spec 069 3.2: for the index, `actual` is already the count
                    // line plus one line per drifted shard with its class, so it
                    // is printed as it stands, the way `compile --check` prints
                    // the registry's. The paired `expected` stays on the typed
                    // verdict for JSON consumers; an operator's next action does
                    // not depend on it.
                    //
                    // A `--slice` check is the other shape on this arm: its two
                    // values are the sidecar hashes (spec 011 3.3), where the
                    // expected/actual pair is the whole report and dropping half
                    // of it would say nothing.
                    if slice.is_some() {
                        eprintln!("  expected: {expected}");
                        eprintln!("  actual:   {actual}");
                    } else {
                        eprintln!("{}", annotate_unreadable(&actual, &counts.unreadable));
                    }
                    if !counts.is_empty() {
                        eprintln!(
                            "  the stale ledger also records {}",
                            counts_summary(&counts)
                        );
                    }
                }
            }
            if stale {
                crate::cmd_resolve_derived::note_unmerged(repo, &cfg);
            }
            Ok(code)
        }
        None => {
            let outcome = index(&cfg, repo)?;
            let dir = index_dir(&cfg, repo);

            // Every output of the run is checked before any is written (spec
            // 127 3.3): the per-spec and per-package shards, whose syncs prune
            // a removed unit's shard so the shard set always equals the
            // current corpus; `slices.json`, written or removed; and the
            // pre-024 monolithic index.json dropped on upgrade. Both batches'
            // names (spec 126 3.1) and every path's links are checked before
            // either batch is written, so a refusal leaves no artifact root
            // and no half-written tree (spec 126 D-5).
            let (by_spec, by_package) = index_shard_files(&outcome.shards)?;
            let (inputs_name, inputs) = index_inputs_file(&outcome.shards)?;
            let run = shard::DerivedWrites::new(repo)
                .sync_dir(&dir.join(BY_SPEC_DIR), by_spec)
                .sync_dir(&dir.join(BY_PACKAGE_DIR), by_package)
                .write(&dir, &inputs_name, inputs);
            slices_output(run, &cfg, repo, &outcome.index.build.slice_hashes)?
                .remove(&dir, "index.json")
                .apply()?;

            // Print both tiers. Spec 023 downgrades an unresolved unit on an
            // in-flight spec (or a `references` edge) to a counted `W-001` /
            // `W-002`; those land in the shard either way, but a warning the
            // operator never sees is a unit that quietly went unresolved.
            let idx = &outcome.index;
            for diag in idx
                .diagnostics
                .errors
                .iter()
                .chain(idx.diagnostics.warnings.iter())
            {
                let at = diag.path.as_deref().unwrap_or("-");
                eprintln!("  {} [{}] {}", diag.code, at, diag.message);
            }
            outln!(
                "indexed {} package(s), {} mapping(s) -> {} ({} error diagnostic(s), {} warning(s))",
                idx.packages.len(),
                idx.traceability.mappings.len(),
                dir.display(),
                idx.diagnostics.errors.len(),
                idx.diagnostics.warnings.len()
            );
            Ok(0)
        }
    }
}

/// The counts appended to `index check`'s verdict line, or `""` when the
/// committed index records nothing.
///
/// A clean corpus keeps printing the bare `index is fresh`, so a tree with no
/// diagnostics reads exactly as it did before spec 044 (3.1).
fn counts_suffix(counts: &DiagnosticCounts) -> String {
    if counts.is_empty() {
        return String::new();
    }
    format!(" ({})", counts_summary(counts))
}

/// `"1 warning(s), 0 error(s): 1 W-001"`. Bare, so a caller can place it in a
/// sentence as well as in parentheses.
fn enumeration_label(e: Enumeration) -> &'static str {
    match e {
        Enumeration::Tracked => "tracked",
        Enumeration::Supplied => "supplied",
        Enumeration::Walk => "walk",
    }
}

fn counts_summary(counts: &DiagnosticCounts) -> String {
    let by_code = counts
        .by_code
        .iter()
        .map(|(code, n)| format!("{n} {code}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} warning(s), {} error(s): {by_code}",
        counts.warnings, counts.errors
    )
}

/// An explicit path list for `index coverage --paths-from` (spec 078 §3.6):
/// one path per line, blank lines ignored. Supplied as given, so a list that
/// is empty is an answer ("nothing to govern"), not a request to enumerate.
fn supplied_inventory(file: &Path) -> Result<Inventory, Error> {
    let text = fs::read_to_string(file)
        .map_err(|e| Error::Io(format!("read --paths-from {}: {e}", file.display())))?;
    Ok(Inventory {
        provenance: InventoryProvenance::Supplied,
        paths: text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
    })
}

/// The tracked-file inventory (spec 078 §3.6): `git ls-files -z --cached
/// --others --exclude-standard`, minus paths the working tree no longer holds.
///
/// `--cached` lists every tracked file, whether or not an ignore rule matches
/// it, and `--exclude-standard` filters only `--others`, so an untracked
/// ignored file is left out while a new unstaged file is in. A git failure is
/// an error naming the remedy, never a silent fall back to a walk: that would
/// change the denominator without changing any message.
fn tracked_inventory(repo: &Path) -> Result<Inventory, Error> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|e| {
            Error::Io(format!(
                "[coverage] governed_scope needs the tracked-file list, and git could not be \
                 run ({e}); run inside a git repository, or pass `--paths-from FILE`"
            ))
        })?;
    if !out.status.success() {
        return Err(Error::Io(format!(
            "[coverage] governed_scope needs the tracked-file list, and `git ls-files` exited \
             {:?}: {}; run inside a git repository, or pass `--paths-from FILE`",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let mut paths: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .filter(|p| fs::symlink_metadata(repo.join(p)).is_ok())
        .collect();
    paths.sort();
    paths.dedup();
    Ok(Inventory {
        provenance: InventoryProvenance::Tracked,
        paths,
    })
}

/// The human form of the coverage report: one headline, one line per package,
/// then the two debt lists (omitted when empty).
fn render_coverage(report: &CoverageReport) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let total = report.source_files;
    if total == 0 {
        out.push_str("coverage: no source files under any discovered package\n");
        return out;
    }
    let pct = (report.claimed_files as f64) * 100.0 / (total as f64);
    let _ = writeln!(
        out,
        "coverage: {}/{total} source files specifically claimed ({pct:.1}%); {} floor-only, {} unclaimed",
        report.claimed_files,
        report.floor_only_files.len(),
        report.unclaimed_files.len()
    );
    // Spec 063 §3.6: a file nothing claims and a file something has planned are
    // different states, and the report could not tell them apart before. Listed
    // beside the counts rather than inside them: these paths are not on disk,
    // so counting a declared intention as coverage would let a spec satisfy
    // `--fail-on-untraced` by promising.
    // Spec 078 §3.5: the files only the declared scope brought in, on their own
    // line, because their denominator is not a package and a reader comparing
    // two runs must be able to see where the new files came from.
    if let (Some(declared), Some(enumeration)) = (&report.declared_scope_files, report.enumeration)
    {
        let unclaimed = declared
            .iter()
            .filter(|f| report.unclaimed_files.contains(f) || report.floor_only_files.contains(f))
            .count();
        let _ = writeln!(
            out,
            "  declared scope ({}): {} file(s) outside the package totals, {} claimed, {} unclaimed",
            enumeration_label(enumeration),
            declared.len(),
            declared.len() - unclaimed,
            unclaimed
        );
    }
    if !report.planned_territory.is_empty() {
        let _ = writeln!(
            out,
            "  planned (declared, not yet written): {}",
            report.planned_territory.len()
        );
        for entry in &report.planned_territory {
            let _ = writeln!(out, "    {entry}");
        }
    }
    // Spec 075 §3.4: a file that tried to claim itself and failed, told apart
    // from one that never tried. Explanation only; the counts above stand.
    if !report.near_miss_headers.is_empty() {
        let _ = writeln!(
            out,
            "  near-miss comment headers (claimed nothing): {}",
            report.near_miss_headers.len()
        );
        for m in &report.near_miss_headers {
            let spec = m
                .spec_id
                .as_deref()
                .map(|s| format!(" (names {s})"))
                .unwrap_or_default();
            let _ = writeln!(out, "    {}:{} {}{spec}", m.path, m.line, m.reason.as_str());
        }
    }
    for p in &report.packages {
        let path = if p.path.is_empty() {
            "."
        } else {
            p.path.as_str()
        };
        let floor = p
            .floor_spec
            .as_deref()
            .map(|s| format!("floor {s}"))
            .unwrap_or_else(|| "no floor".to_string());
        let _ = writeln!(
            out,
            "  {path} ({floor}): {}/{} claimed, {} floor-only, {} unclaimed",
            p.claimed_files, p.source_files, p.floor_only, p.unclaimed
        );
    }
    if !report.floor_only_files.is_empty() {
        out.push_str("\nfloor-only (owned only by a package floor; claim in a spec):\n");
        for f in &report.floor_only_files {
            let _ = writeln!(out, "  {f}");
        }
    }
    if !report.unclaimed_files.is_empty() {
        out.push_str("\nunclaimed (no owning spec):\n");
        for f in &report.unclaimed_files {
            let _ = writeln!(out, "  {f}");
        }
    }
    out
}

/// Add the per-slice sidecar `slices.json` (spec 011/024) to `run`: written
/// when `[index.slices]` is configured, removed when it is not, so a corpus
/// with no slices commits no such file. Canonical (`BTreeMap` ⇒ sorted keys,
/// 2-space, trailing LF).
fn slices_output(
    run: shard::DerivedWrites,
    cfg: &Config,
    repo: &Path,
    slice_hashes: &std::collections::BTreeMap<String, String>,
) -> Result<shard::DerivedWrites, Error> {
    let path = slices_path(cfg, repo);
    let dir = path.parent().unwrap_or(repo);
    let name = "slices.json";
    if slice_hashes.is_empty() {
        return Ok(run.remove(dir, name));
    }
    let json = serde_json::to_string_pretty(slice_hashes)
        .map_err(|e| Error::Internal(e.to_string()))?
        + "\n";
    Ok(run.write(dir, name, json))
}

/// The prose form of `index overlap` (spec 244 §3.3, §3.4).
fn render_overlap(report: &spec_spine_core::TerritoryOverlap) -> String {
    use std::fmt::Write as _;
    let claim = |c: &spec_spine_core::TerritoryClaim| {
        let planned = if c.unit.is_planned() {
            " (planned)"
        } else {
            ""
        };
        format!(
            "{} {}{planned}",
            c.source,
            spec_spine_core::unit_identity(&c.unit)
        )
    };
    let mut out = format!("{} and {}\n", report.specs[0], report.specs[1]);
    for o in &report.overlaps {
        let kind = match o.kind {
            spec_spine_core::OverlapKind::SameTerritory => "same-territory",
            spec_spine_core::OverlapKind::SameFile => "same-file",
        };
        let path = o.path.as_deref().unwrap_or("(no location)");
        let _ = writeln!(out, "  {kind:<14}  {path}");
        for (id, c) in report.specs.iter().zip(&o.claims) {
            let _ = writeln!(out, "      {id}: {}", claim(c));
        }
    }
    if !report.not_compared.is_empty() {
        out.push_str("could not be compared by location:\n");
        for c in &report.not_compared {
            let reason = match c.reason {
                spec_spine_core::NotComparedReason::Planned => "not written yet",
                spec_spine_core::NotComparedReason::Unresolved => "does not resolve",
            };
            let _ = writeln!(out, "  {}: {}: {reason}", c.spec_id, claim(&c.claim));
        }
    }
    out.push_str(
        "Two specs without a declared overlap can still share generated files, lockfiles or an API.\n",
    );
    let (n, m) = (report.overlaps.len(), report.not_compared.len());
    let _ = match (n, m) {
        (0, 0) => writeln!(out, "no declared overlap; every claim was compared"),
        (0, m) => writeln!(
            out,
            "no declared overlap; {m} claim(s) could not be compared"
        ),
        (n, 0) => writeln!(out, "{n} overlapping claim(s)"),
        (n, m) => writeln!(
            out,
            "{n} overlapping claim(s); {m} claim(s) could not be compared"
        ),
    };
    out
}

/// The token the prose form prints for a linkage kind (spec 048 §3.1).
fn owner_kind_label(kind: spec_spine_core::OwnerKind) -> &'static str {
    match kind {
        spec_spine_core::OwnerKind::Unit => "unit",
        spec_spine_core::OwnerKind::Floor => "floor",
        spec_spine_core::OwnerKind::Header => "header",
        spec_spine_core::OwnerKind::Inherited => "inherited",
    }
}

/// The spec 050 §3.3 line: how many claimed paths no content hash witnesses,
/// and how many of those this corpus has declared deliberate.
///
/// Silent at zero. A corpus with no gap does not need to be told it has none,
/// and the line exists to qualify the word "fresh" only where the
/// qualification bites.
fn report_unwitnessed(u: &UnwitnessedCounts) {
    if u.total == 0 {
        return;
    }
    if u.allowed == 0 {
        outln!("  unwitnessed claims: {}", u.total);
    } else {
        outln!(
            "  unwitnessed claims: {} ({} allowed by [lint] unwitnessed_allowed)",
            u.total,
            u.allowed
        );
    }
}
