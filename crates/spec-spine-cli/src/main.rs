//! `spec-spine`: the multi-call CLI. A thin wrapper over `spec-spine-core`:
//! it parses args, loads config, calls the engine, prints results, and maps the
//! typed `Error` to a stable process exit code. All `process::exit`, stdout, and
//! `git`/clock side effects live here, never in the library.

/// `println!` for stdout that does not panic when the reader goes away.
///
/// Defined before the `mod` items below so every submodule sees it (textual
/// macro scoping). See `out.rs` for why this exists (spec 032).
macro_rules! outln {
    () => { $crate::out::line(format_args!("")) };
    ($($arg:tt)*) => { $crate::out::line(format_args!($($arg)*)) };
}

/// `print!` for stdout that does not panic when the reader goes away. For
/// pre-formatted blocks that already carry their own trailing newline.
macro_rules! out {
    ($($arg:tt)*) => { $crate::out::block(format_args!($($arg)*)) };
}

mod cmd_attest;
mod cmd_capabilities;
mod cmd_check;
mod cmd_compact;
mod cmd_compile;
mod cmd_config;
mod cmd_content;
mod cmd_context;
mod cmd_context_delta;
mod cmd_couple;
mod cmd_delta;
mod cmd_documentation;
mod cmd_edit_plan;
mod cmd_index;
mod cmd_interface;
mod cmd_lint;
mod cmd_reference;
mod cmd_registry;
mod cmd_resolve_derived;
mod cmd_scope;
mod cmd_verify;
mod out;
mod seal;
mod verify_attestation;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use spec_spine_types::{Config, Error, Verdict, verdict::verb};

#[derive(Parser)]
#[command(
    name = "spec-spine",
    version,
    about = "A typed, hash-verifiable authority ledger over a markdown spec corpus."
)]
struct Cli {
    /// Repository root (defaults to the current directory).
    #[arg(long, global = true, value_name = "DIR")]
    repo: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// State what this binary supports: every verb, its flags, and the schema
    /// its `--json` output carries (spec 170). Reads no repository and writes
    /// nothing.
    Capabilities {
        /// Emit the capabilities document as JSON on stdout.
        #[arg(long)]
        json: bool,
        /// Show one operation record from the capability catalog (spec 162)
        /// instead of the whole document.
        #[arg(long, value_name = "NAME")]
        operation: Option<String>,
        /// Show the read-only tool projection (spec 167): the catalog's
        /// judging-tier reads described as tools an adapter can serve.
        #[arg(long)]
        projection: bool,
        #[command(subcommand)]
        action: Option<cmd_capabilities::CapabilitiesAction>,
    },
    /// Compile specs/*/spec.md into a deterministic registry.
    Compile {
        /// Verify the committed shards match the corpus without writing
        /// anything (exit 1 if stale). The registry counterpart of
        /// `index check`.
        #[arg(long)]
        check: bool,
        /// Emit the verdict as a JSON envelope on stdout (spec 034). Requires
        /// `--check` or `--spec`: the writing form mutates `.derived`, and its
        /// verdict is deliberately not machine-readable (spec 034 4).
        #[arg(long)]
        json: bool,
        /// Validate exactly one spec and write nothing (spec 049). Accepts the
        /// short id (`056`). Incompatible with `--check`.
        #[arg(long, value_name = "ID")]
        spec: Option<String>,
        /// Fail (exit 1) when the compile produces any warning-tier violation
        /// (spec 064). Accepted on every form of the verb: it changes the exit
        /// code only, never `validation.passed` and never an emitted byte, and
        /// an exit code is not written output, so spec 034 §4's withholding of
        /// `--json` from the writing form does not reach it.
        #[arg(long)]
        fail_on_warn: bool,
    },
    /// Both freshness reads in one verb: are the committed registry shards and
    /// the committed index shards current (spec 062)?
    ///
    /// Additive over `compile --check` and `index check`, which keep their
    /// flags and their contracts. Reads only; it never repairs the tree it is
    /// judging. The exit code is the most severe of the two: 3, then 1, then 2,
    /// then 0.
    Check {
        /// Fail (exit 1) when the committed index records any unresolved-unit
        /// diagnostic. Forwarded to the index half, so the composite gate can
        /// call this verb where it called `index check --fail-on-unresolved`.
        #[arg(long)]
        fail_on_unresolved: bool,
        /// Fail (exit 1) when the compile produces any warning-tier violation
        /// (spec 064 §3.3). Forwarded to the **compile** half, the mirror of
        /// `--fail-on-unresolved` above. This is the only form CI can call:
        /// the self-governance job runs `check` in place of `compile` and
        /// `index`, so a `--fail-on-warn` that existed only on the primitive
        /// would be unreachable from the chain that runs on a pull request.
        ///
        /// Independent of `--fail-on-unresolved`: neither implies the other,
        /// and either may be passed alone.
        #[arg(long)]
        fail_on_warn: bool,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Read the effective configuration: every default resolved, and the
    /// built-in bypass floor merged with the adopter's list and attributed.
    Config {
        #[command(subcommand)]
        action: cmd_config::ConfigAction,
    },
    /// Select bounded text from one clean repository snapshot.
    Content {
        #[command(subcommand)]
        action: cmd_content::ContentAction,
    },
    /// Assemble one bounded context packet from one clean repository snapshot,
    /// or compute and apply a delta between two of its page sets.
    Context {
        #[command(subcommand)]
        action: cmd_context::ContextAction,
    },
    /// Plan a governed edit without applying it: a digest-guarded,
    /// authority-classified proposal with exact post-image bytes (spec 165).
    EditPlan {
        /// JSON edit-plan request document.
        #[arg(long, value_name = "FILE")]
        request: std::path::PathBuf,
        /// Opaque repository identity carried into the plan.
        #[arg(long)]
        repository: String,
        /// Commit-ish to export. Omit to bind the clean working tree at HEAD.
        #[arg(long)]
        revision: Option<String>,
        /// Emit the canonical plan document.
        #[arg(long, required = true)]
        json: bool,
    },
    /// Validate a documentation manifest, or evaluate its freshness, against
    /// one clean repository snapshot (spec 160). Runs nothing it names.
    Documentation {
        #[command(subcommand)]
        action: cmd_documentation::DocumentationAction,
    },
    /// Generate, check or model one deterministic reference page per spec.
    Reference {
        #[command(subcommand)]
        action: cmd_reference::ReferenceAction,
    },
    /// Read-only queries over the compiled registry.
    Registry {
        #[command(subcommand)]
        query: cmd_registry::RegistryQuery,
    },
    /// Build the codebase index, or check it for staleness.
    Index {
        #[command(subcommand)]
        action: Option<cmd_index::IndexAction>,
    },
    /// Cross-corpus interface references (spec 110): recompute each declared
    /// pin against a local checkout of the cited corpus. Reads only; fetches
    /// nothing.
    Interface {
        #[command(subcommand)]
        action: cmd_interface::InterfaceAction,
    },
    /// Evaluate a declared work scope against the committed ownership index,
    /// or compare two declared scopes for conflicting intentions (spec 108).
    /// A scope lives in the consumer's record; nothing here locks, reserves,
    /// excludes or permits anything, and no gate reads one.
    Scope {
        #[command(subcommand)]
        action: cmd_scope::ScopeAction,
    },
    /// Run the corpus conformance lint.
    Lint {
        /// Fail (exit 1) if any warning-tier diagnostic is present.
        #[arg(long)]
        fail_on_warn: bool,
        /// Fail (exit 1) if any info-tier diagnostic is present.
        #[arg(long)]
        fail_on_info: bool,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Run a spec's declared acceptance: the `verify:cli` commands under its
    /// `## Verification` heading, in order, stopping at the first failure.
    ///
    /// Runs code the corpus declares (spec 043), so it is deliberately not part
    /// of the gate chain. `<id>` accepts the short form (`049`).
    ///
    /// `--affected-by <base> --plan` is the one read here (spec 158): it names
    /// every spec whose acceptance the change `<base>...<head>` can break, the
    /// rule that selected it and its effective plan, and runs nothing.
    Verify {
        /// Spec id, full (`049-slug`) or short (`049`). Not given with
        /// `--affected-by`.
        id: Option<String>,
        /// Print the commands that would run, one per line, and run none of
        /// them. Reading the plan before executing it is the safety affordance
        /// for the one verb that runs what the corpus declares.
        #[arg(long)]
        plan: bool,
        /// Select the specs whose acceptance the change `<base>...<head>` can
        /// break (spec 158). Needs `--plan`; takes no `<id>`. With `--json` the
        /// answer is a read document, not a verdict envelope.
        #[arg(long, value_name = "BASE")]
        affected_by: Option<String>,
        /// The head of the change `--affected-by` selects for (default: HEAD).
        #[arg(long, value_name = "REV")]
        head: Option<String>,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// The PR-time coupling gate: refuse code that drifts from its owning spec.
    Couple {
        /// Base ref for the diff (merge-base of `base...head`).
        #[arg(long, default_value = "origin/main")]
        base: String,
        /// Head ref for the diff.
        #[arg(long, default_value = "HEAD")]
        head: String,
        /// PR body (waiver source); a file path. Falls back to $SPEC_SPINE_PR_BODY.
        #[arg(long)]
        pr_body: Option<PathBuf>,
        /// Override the diff: read newline-delimited changed paths from this file
        /// (whole-file authority; no hunk data).
        #[arg(long)]
        paths_from: Option<PathBuf>,
        /// Also judge the index and working tree, so a pre-commit run sees the
        /// change being committed (spec 081). Only valid when `--head` resolves
        /// to `HEAD`, and never with `--paths-from`.
        #[arg(long)]
        include_uncommitted: bool,
        /// The date a declared `-Until:` is judged against, `YYYY-MM-DD`
        /// (spec 113 §3.3). Never read from the clock: without it an expiry is
        /// reported not evaluated.
        #[arg(long, value_name = "YYYY-MM-DD")]
        waiver_as_of: Option<String>,
        /// How many runs a waiver has already cleared, excluding this one, as
        /// `<waiver id>=<count>` (spec 113 §3.3); repeatable. The count is the
        /// caller's: nothing here records or consumes a use.
        #[arg(long, value_name = "ID=N")]
        waiver_uses: Vec<String>,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Classify every path a change touches under the merge base's rules
    /// (spec 071). A report, not a gate: exit 0 whenever a report was produced.
    ///
    /// Each changed path carries every class that applies: implementation,
    /// requirement, verification, authority, lifecycle, constitutional, policy,
    /// derived, bypassed, unowned or unknown. The configuration and the index
    /// that classify are the merge base's, so a change cannot reclassify itself
    /// by editing `spec-spine.toml`. `priorPolicy.required` is true when any
    /// path carries requirement, verification, authority, lifecycle,
    /// constitutional, policy or unknown, and those classes are to be judged
    /// under the base revision's policy.
    ///
    /// `required: false` means only that no structural class above changed. It
    /// does not mean the change is safe, correct or approved: spec-spine decides
    /// nothing here and refuses nothing.
    Delta {
        /// Base ref; the change is `merge-base(base, head)...head`.
        #[arg(long, default_value = "origin/main")]
        base: String,
        /// Head ref.
        #[arg(long, default_value = "HEAD")]
        head: String,
        /// Emit the report as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Settle a stopped merge's conflicts in the derived tree by regenerating it from the merged inputs, or refuse and say why (spec 206).
    ///
    /// Run after a merge, rebase or cherry-pick stops. It refuses while an
    /// authored path is unmerged or the working tree holds anything not
    /// staged, stages exactly the derived root, and never continues, commits
    /// or aborts the operation.
    ResolveDerived {
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Rewrite the corpus under an authored compaction plan (spec 096).
    Compact {
        /// The authored plan: which specs leave and which spec answers for
        /// each, whether the survivors' ordinals are compacted, and which
        /// paths retire and what replaces each form they are spelled in.
        #[arg(long, value_name = "FILE")]
        plan_file: PathBuf,
        /// Print the map and the per-form report and write nothing. Reading a
        /// rewrite of this size before taking it is the whole affordance.
        #[arg(long)]
        plan: bool,
        /// Rewrite even though the working tree is dirty.
        #[arg(long)]
        force: bool,
        /// Where the map document is written.
        #[arg(long, value_name = "FILE", default_value = cmd_compact::DEFAULT_MAP_PATH)]
        map_out: PathBuf,
    },
    /// Emit a reproducible corpus attestation; optionally seal it (spec 021).
    Attest {
        /// Scope the attestation to one spec (spec 039), writing
        /// `<derived>/attestation/by-spec/<id>.json`. Accepts the short id
        /// (`042`); the file is named by the resolved id. Records the verdicts;
        /// it is not a gate, and exit 0 means only that an attestation was
        /// written.
        #[arg(long, value_name = "ID")]
        spec: Option<String>,
        /// Also record the coupling (specs-and-code-in-sync) verdict.
        #[arg(long)]
        with_coupling: bool,
        /// Emit an authority snapshot instead (spec 070), writing
        /// `<derived>/attestation/snapshot.json`: which inputs were read, what
        /// they hashed to, whether the committed ledger matches the recompute,
        /// and every spec's territory digest. Cannot combine with `--spec` or
        /// `--with-coupling`.
        #[arg(long)]
        snapshot: bool,
        /// Produce a detached Ed25519 seal over the attestation hash.
        #[arg(long)]
        sign: bool,
        /// The ed25519 signing key (32-byte seed; raw or hex). Required with --sign.
        #[arg(long, value_name = "PATH")]
        key: Option<PathBuf>,
        /// Override the seal's key id (defaults to the hex public key).
        #[arg(long, value_name = "ID")]
        key_id: Option<String>,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
    /// Verify a corpus attestation by recompute and/or detached signature.
    VerifyAttestation {
        /// Verify the per-spec attestation for this id (spec 039). Accepts
        /// the short id (`042`), resolved against the attestation files.
        #[arg(long, value_name = "ID")]
        spec: Option<String>,
        /// Verify the authority snapshot (spec 070) instead of an attestation.
        #[arg(long)]
        snapshot: bool,
        /// Re-read the corpus and check it reproduces the attestation (no key).
        #[arg(long)]
        recompute: bool,
        /// Check the detached seal against a supplied public key.
        #[arg(long)]
        signature: bool,
        /// The attestation file (defaults to <derived>/attestation/attestation.json).
        #[arg(long, value_name = "PATH")]
        attestation: Option<PathBuf>,
        /// The ed25519 public key (32 bytes; raw or hex). Required with --signature.
        #[arg(long, value_name = "PATH")]
        public_key: Option<PathBuf>,
        /// The detached seal file (defaults to the attestation's sibling .sig).
        #[arg(long, value_name = "PATH")]
        seal: Option<PathBuf>,
        /// Emit the verdict as a JSON envelope on stdout (spec 034).
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    // Spec 093 §3.1: a command line clap cannot parse is a usage error, and a
    // usage error is exit 3. Clap's own default is 2, which spec 132 spends on
    // a refusal, so an unknown flag must not answer 2.
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => return exit_for_clap_error(e),
    };
    let repo = match cli.repo {
        Some(p) => p,
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };

    // Spec 170 3.5: a fact about the binary alone, answered before anything
    // reads the repository, so no pin or configuration can refuse it.
    // Spec 162 §3.12: `--operation` and `verify` read no repository either,
    // so they are answered here too, and under `--json` a failure is the
    // family envelope like any other verb's.
    if let Command::Capabilities {
        json,
        operation,
        projection,
        action,
    } = &cli.command
    {
        let verb = cli.command.json_verb();
        return match cmd_capabilities::dispatch(
            &Cli::command(),
            *json,
            operation.as_deref(),
            *projection,
            action.as_ref(),
        ) {
            Ok(code) => ExitCode::from(code),
            Err(e) => {
                match verb {
                    Some(v) => emit_error_envelope(v, &e),
                    None => eprintln!("spec-spine: {e}"),
                }
                ExitCode::from(e.exit_code())
            }
        };
    }

    let json_verb = cli.command.json_verb();
    // Spec 055 §3.2: the version pin is checked before any work. A read from a
    // mismatched binary is the quiet failure this exists to prevent: `registry
    // plan` from an old binary answers a question about a corpus it may
    // misunderstand, and answers it confidently.
    //
    // Spec 132 §3.4: under `--json` the refusal is an envelope like any other,
    // so a consumer's pin mismatch arrives in the shape its other failures do.
    if let Err(e) = check_version_pin(&repo, &cli.command) {
        match json_verb {
            Some(v) => emit_error_envelope(v, &e),
            None => eprintln!("spec-spine: {e}"),
        }
        return ExitCode::from(e.exit_code());
    }

    let result = match &cli.command {
        // Answered above, before the pin; never reached.
        Command::Capabilities {
            json,
            operation,
            projection,
            action,
        } => cmd_capabilities::dispatch(
            &Cli::command(),
            *json,
            operation.as_deref(),
            *projection,
            action.as_ref(),
        ),
        Command::Compile {
            check,
            json,
            spec,
            fail_on_warn,
        } => cmd_compile::run(&repo, *check, *json, spec.as_deref(), *fail_on_warn),
        Command::Check {
            fail_on_unresolved,
            fail_on_warn,
            json,
        } => cmd_check::run(&repo, *fail_on_unresolved, *fail_on_warn, *json),
        Command::Config { action } => cmd_config::run(&repo, action),
        Command::Content { action } => cmd_content::run(&repo, action),
        Command::Context { action } => cmd_context::run(&repo, action),
        Command::Documentation { action } => cmd_documentation::run(&repo, action),
        Command::EditPlan {
            request,
            repository,
            revision,
            json: _,
        } => cmd_edit_plan::run(&repo, request, repository, revision.as_deref()),
        Command::Reference { action } => cmd_reference::run(&repo, action),
        Command::Registry { query } => cmd_registry::run(&repo, query),
        Command::Index { action } => cmd_index::run(&repo, action.as_ref()),
        Command::Interface { action } => cmd_interface::run(&repo, action),
        Command::Scope { action } => cmd_scope::run(&repo, action),
        Command::Lint {
            fail_on_warn,
            fail_on_info,
            json,
        } => cmd_lint::run(&repo, *fail_on_warn, *fail_on_info, *json),
        Command::Verify {
            id,
            plan,
            affected_by,
            head,
            json,
        } => cmd_verify::dispatch(
            &repo,
            &cmd_verify::VerifyArgs {
                id: id.as_deref(),
                plan: *plan,
                affected_by: affected_by.as_deref(),
                head: head.as_deref(),
                json: *json,
            },
        ),
        Command::Couple {
            base,
            head,
            pr_body,
            paths_from,
            include_uncommitted,
            waiver_as_of,
            waiver_uses,
            json,
        } => cmd_couple::run(
            &repo,
            &cmd_couple::CoupleArgs {
                base: base.clone(),
                head: head.clone(),
                pr_body: pr_body.clone(),
                paths_from: paths_from.clone(),
                include_uncommitted: *include_uncommitted,
                waiver_as_of: waiver_as_of.clone(),
                waiver_uses: waiver_uses.clone(),
                json: *json,
            },
        ),
        Command::Compact {
            plan_file,
            plan,
            force,
            map_out,
        } => cmd_compact::run(
            &repo,
            &cmd_compact::CompactArgs {
                plan_file: plan_file.clone(),
                plan: *plan,
                force: *force,
                map_out: map_out.clone(),
            },
        ),
        Command::Delta { base, head, json } => cmd_delta::run(
            &repo,
            &cmd_delta::DeltaArgs {
                base: base.clone(),
                head: head.clone(),
                json: *json,
            },
        ),
        Command::ResolveDerived { json } => cmd_resolve_derived::run(&repo, *json),
        Command::Attest {
            spec,
            with_coupling,
            snapshot,
            sign,
            key,
            key_id,
            json,
        } => cmd_attest::run(
            &repo,
            &cmd_attest::AttestArgs {
                spec: spec.clone(),
                with_coupling: *with_coupling,
                snapshot: *snapshot,
                sign: *sign,
                key: key.clone(),
                key_id: key_id.clone(),
                json: *json,
            },
        ),
        Command::VerifyAttestation {
            spec,
            snapshot,
            recompute,
            signature,
            attestation,
            public_key,
            seal,
            json,
        } => verify_attestation::run(
            &repo,
            &verify_attestation::VerifyArgs {
                spec: spec.clone(),
                snapshot: *snapshot,
                recompute: *recompute,
                signature: *signature,
                attestation: attestation.clone(),
                public_key: public_key.clone(),
                seal: seal.clone(),
                json: *json,
            },
        ),
    };

    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            // Spec 034 3.3: under `--json` a failure is an envelope on stdout,
            // not bare prose on stderr, so a consumer's happy path and error
            // path have the same shape. Handled once here rather than in six
            // commands: every `run` returning `Err` lands in this arm.
            let code = e.exit_code();
            match json_verb {
                Some(v) => emit_error_envelope(v, &e),
                None => {
                    eprintln!("spec-spine: {e}");
                    // Spec 145: a validation failure names what failed, one
                    // line per violation, rather than only counting it.
                    if let spec_spine_types::Error::Validation(violations) = &e {
                        for v in violations {
                            match &v.path {
                                Some(path) => eprintln!("  {} [{path}] {}", v.code, v.message),
                                None => eprintln!("  {} {}", v.code, v.message),
                            }
                        }
                    }
                }
            }
            ExitCode::from(code)
        }
    }
}

/// Render an error envelope, falling back to prose if the envelope itself
/// cannot be serialized.
///
/// The fallback is unreachable in practice (the envelope is two strings and two
/// scalars), but silently emitting nothing on stdout would leave a consumer
/// waiting on a document that never comes, which is worse than a prose line on
/// a stream it was not reading.
pub(crate) fn emit_error_envelope(verb: &str, error: &Error) {
    let verdict = Verdict::failure(verb, error);
    if let Err(e) = out::verdict(&verdict) {
        eprintln!("spec-spine: {error}");
        eprintln!("spec-spine: (could not render the JSON verdict: {e})");
    }
}

impl Command {
    /// The verdict envelope's `verb` when this invocation passed `--json`, and
    /// `None` otherwise. Drives only the failure path in `main`; the success
    /// path is each command's own, because only it holds the report.
    fn json_verb(&self) -> Option<&'static str> {
        match self {
            // `check: true` as well as `json: true`: `compile --json` without
            // `--check` is refused inside `cmd_compile`, which writes its own
            // envelope, so no envelope from this generic path ever carries a
            // verb the invocation did not qualify for.
            Command::Compile {
                json: true,
                check: true,
                ..
            } => Some(verb::COMPILE_CHECK),
            // Spec 049: `--spec` is its own verb. A consumer that branched on
            // `compile.check` must not silently receive a single-spec verdict.
            Command::Compile {
                json: true,
                spec: Some(_),
                ..
            } => Some(verb::COMPILE_SPEC),
            Command::Check { json: true, .. } => Some(verb::CHECK),
            Command::Capabilities {
                action: Some(cmd_capabilities::CapabilitiesAction::Verify { json: true, .. }),
                ..
            } => Some(verb::CAPABILITIES_VERIFY),
            Command::Capabilities {
                json: true,
                action: Some(cmd_capabilities::CapabilitiesAction::Verify { .. }),
                ..
            } => Some(verb::CAPABILITIES_VERIFY),
            Command::Capabilities {
                json: true,
                action: None,
                ..
            } => Some(verb::CAPABILITIES),
            Command::Content {
                action: cmd_content::ContentAction::Select { json: true, .. },
            } => Some(verb::CONTENT_SELECT),
            Command::Context {
                action: cmd_context::ContextAction::Packet { json: true, .. },
            } => Some(verb::CONTEXT_PACKET),
            Command::Context {
                action: cmd_context::ContextAction::Delta { json: true, .. },
            } => Some(verb::CONTEXT_DELTA),
            Command::Context {
                action: cmd_context::ContextAction::Apply { json: true, .. },
            } => Some(verb::CONTEXT_APPLY),
            Command::EditPlan { json: true, .. } => Some(verb::EDIT_PLAN),
            Command::Reference { action } => match action {
                cmd_reference::ReferenceAction::Generate { json: true, .. } => {
                    Some(verb::REFERENCE_GENERATE)
                }
                cmd_reference::ReferenceAction::Check { json: true, .. } => {
                    Some(verb::REFERENCE_CHECK)
                }
                cmd_reference::ReferenceAction::Model { json: true, .. } => {
                    Some(verb::REFERENCE_MODEL)
                }
                _ => None,
            },
            Command::Documentation {
                action: cmd_documentation::DocumentationAction::Manifest { action },
            } => match action {
                cmd_documentation::ManifestAction::Validate { json: true, .. } => {
                    Some(verb::DOCUMENTATION_MANIFEST_VALIDATE)
                }
                cmd_documentation::ManifestAction::Freshness { json: true, .. } => {
                    Some(verb::DOCUMENTATION_MANIFEST_FRESHNESS)
                }
                _ => None,
            },
            Command::Lint { json: true, .. } => Some(verb::LINT),
            Command::Couple { json: true, .. } => Some(verb::COUPLE),
            Command::Delta { json: true, .. } => Some(verb::DELTA),
            Command::ResolveDerived { json: true } => Some(cmd_resolve_derived::VERB),
            Command::Verify { json: true, .. } => Some(verb::VERIFY),
            Command::Attest { json: true, .. } => Some(verb::ATTEST),
            Command::VerifyAttestation { json: true, .. } => Some(verb::VERIFY_ATTESTATION),
            Command::Index {
                action: Some(cmd_index::IndexAction::Check { json: true, .. }),
            } => Some(verb::INDEX_CHECK),
            // Spec 152 §3.2: every read that takes `--json` answers a failure
            // with the envelope too. Its success is still the bare read
            // document, written by the command; only the `Err` arm uses this.
            Command::Index {
                action: Some(action),
            } => {
                use cmd_index::IndexAction as A;
                match action {
                    A::Orphans { json: true, .. } => Some(verb::INDEX_ORPHANS),
                    A::Diagnostics { json: true, .. } => Some(verb::INDEX_DIAGNOSTICS),
                    A::Owner { json: true, .. } => Some(verb::INDEX_OWNER),
                    A::Overlap { json: true, .. } => Some(verb::INDEX_OVERLAP),
                    A::Coverage { json: true, .. } => Some(verb::INDEX_COVERAGE),
                    _ => None,
                }
            }
            Command::Registry { query } => {
                use cmd_registry::RegistryQuery as Q;
                match query {
                    Q::List { json: true, .. } => Some(verb::REGISTRY_LIST),
                    Q::Show { json: true, .. } => Some(verb::REGISTRY_SHOW),
                    Q::StatusReport { json: true, .. } => Some(verb::REGISTRY_STATUS_REPORT),
                    Q::Relationships { json: true, .. } => Some(verb::REGISTRY_RELATIONSHIPS),
                    Q::Obligation { json: true, .. } => Some(verb::REGISTRY_OBLIGATION),
                    Q::Closure { json: true, .. } => Some(verb::REGISTRY_CLOSURE),
                    Q::Impacts { json: true, .. } => Some(verb::REGISTRY_IMPACTS),
                    Q::Moves { json: true, .. } => Some(verb::REGISTRY_MOVES),
                    Q::Plan { json: true, .. } => Some(verb::REGISTRY_PLAN),
                    _ => None,
                }
            }
            Command::Config {
                action: cmd_config::ConfigAction::Show { json: true, .. },
            } => Some(verb::CONFIG_SHOW),
            Command::Interface {
                action: cmd_interface::InterfaceAction::Verify { json: true, .. },
            } => Some(verb::INTERFACE_VERIFY),
            Command::Scope { action } => match action {
                cmd_scope::ScopeAction::Evaluate { json: true, .. } => Some(verb::SCOPE_EVALUATE),
                cmd_scope::ScopeAction::Compare { json: true, .. } => Some(verb::SCOPE_COMPARE),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Load `<repo>/spec-spine.toml`, or the working default if it is absent.
pub(crate) fn load_repo_config(repo: &Path) -> Result<Config, Error> {
    let path = repo.join("spec-spine.toml");
    match std::fs::read_to_string(&path) {
        Ok(src) => spec_spine_types::load_config(&src),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(Error::Io(format!("read {}: {e}", path.display()))),
    }
}

/// Enforce `[meta] required_version` (spec 055 §3.2).
///
/// `--version` and `--help` are clap's, and never reach here. Spec 055 exempted
/// `init`, the one verb that ran in a repository with no configuration yet;
/// spec 092 §3.1 removed it, so every remaining verb reads a corpus that
/// already has a `spec-spine.toml` and the exemption has nothing left to name.
///
/// A configuration that cannot be read at all is left to the verb: this returns
/// `Ok` rather than pre-empting the real error with a worse one.
fn check_version_pin(repo: &Path, command: &Command) -> Result<(), Error> {
    let _ = command;
    match load_repo_config(repo) {
        Ok(cfg) => cfg.check_required_version(env!("CARGO_PKG_VERSION")),
        Err(_) => Ok(()),
    }
}

/// Render a clap error and map it to this tool's exit-code contract
/// (spec 093 §3.1, spec 132 §3.2).
///
/// Help and version are successful requests for information: stdout, exit 0.
/// Everything else is the invocation failing to parse, which is usage, exit 3.
fn exit_for_clap_error(e: clap::Error) -> ExitCode {
    use clap::error::ErrorKind;
    match e.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            // Asked for explicitly, and clap writes them to stdout itself.
            let _ = e.print();
            ExitCode::from(0)
        }
        // `spec-spine` with no subcommand prints help, but nobody asked for
        // help: the invocation was incomplete. It exits 3 with its siblings
        // rather than 0, so a script that dropped the verb still fails. See
        // spec 093 §3.1's decision entry.
        _ => {
            // Clap's message, unchanged: it names the offending argument better
            // than a paraphrase would.
            let _ = e.print();
            ExitCode::from(3)
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    /// Spec 067 §3.5: the arguments that take a spec id, and no other. Six at
    /// 067; the seventh, `interface verify --spec`, landed with spec 110
    /// through the one resolver, which is the route this census exists to
    /// force.
    ///
    /// 043 §3.2 and 049 §3.1 each asserted the cross-verb rule in prose and
    /// nothing held it, which is how `registry show`, `registry relationships`,
    /// `attest --spec` and `verify-attestation --spec` kept refusing the short
    /// form through two ratifications. This census is the structural half of
    /// the fix: a seventh verb that takes a spec id cannot land without the
    /// resolver by accident, because this test fails when the set moves.
    ///
    /// It keys on the argument ids `id` and `spec`, the two spellings every one
    /// uses today. A future argument spelled differently (`--target <ID>`) would
    /// evade it; keying on `value_name = "ID"` instead would catch
    /// `attest --key-id`, which takes a key id, and renaming value names to
    /// tell the two apart was rejected as help-text churn to close a gap a
    /// reviewer can see (067 D-5).
    ///
    /// The census and the matrix in `tests/spec_id.rs` are two lists, kept
    /// equal by the failure message below rather than by linkage: an
    /// integration test cannot import from a binary crate.
    #[test]
    fn spec_id_census() {
        fn walk(cmd: &clap::Command, path: &str, found: &mut Vec<String>) {
            for arg in cmd.get_arguments() {
                let name = arg.get_id().as_str();
                if name == "id" || name == "spec" {
                    found.push(format!("{path} <{name}>"));
                }
            }
            for sub in cmd.get_subcommands() {
                let child = if path.is_empty() {
                    sub.get_name().to_string()
                } else {
                    format!("{path} {}", sub.get_name())
                };
                walk(sub, &child, found);
            }
        }

        let cmd = super::Cli::command();
        let mut found: Vec<String> = Vec::new();
        walk(&cmd, "", &mut found);
        found.sort();

        let mut expected: Vec<String> = vec![
            "attest <spec>".to_string(),
            "compile <spec>".to_string(),
            "interface verify <spec>".to_string(),
            "registry relationships <id>".to_string(),
            "registry show <id>".to_string(),
            "verify <id>".to_string(),
            "verify-attestation <spec>".to_string(),
        ];
        expected.sort();

        assert_eq!(
            found, expected,
            "the set of spec-id arguments moved (spec 067 §3.5). Every one of \
             them must resolve through `spec_spine_core::spec_id` (067 §3.4), \
             and must be driven by the matrix in \
             `crates/spec-spine-cli/tests/spec_id.rs`. Add it to both lists, or \
             to neither."
        );
    }

    /// Spec 162 §3.10 item 1: the clap tree and the capability catalog's CLI
    /// bindings describe the same commands and the same arguments, and each
    /// command's `about` is the summary of the operation no flag selects.
    ///
    /// The catalog is static data in the core (162 D-1); this is what keeps it
    /// true. Adding, removing or renaming a subcommand or an argument, or
    /// changing its value name, required-ness or repeatability, fails here
    /// until the catalog record moves with it.
    #[test]
    fn capability_census() {
        use std::collections::BTreeMap;

        type Row = (String, bool, Option<String>, bool, bool, Vec<String>);

        fn walk(
            cmd: &clap::Command,
            path: Vec<String>,
            out: &mut BTreeMap<String, (String, Vec<Row>)>,
        ) {
            if cmd.get_name() == "help" {
                return;
            }
            let runnable = cmd.get_subcommands().all(|s| s.get_name() == "help")
                || !cmd.is_subcommand_required_set();
            if runnable && !path.is_empty() {
                let about = cmd.get_about().map(|a| a.to_string()).unwrap_or_default();
                let mut rows: Vec<Row> = cmd
                    .get_arguments()
                    .filter(|a| a.get_id() != "help" && a.get_id() != "version")
                    .map(|a| {
                        let name = match a.get_long() {
                            Some(long) => format!("--{long}"),
                            None => a.get_id().to_string(),
                        };
                        let value_name = if a.get_action().takes_values() {
                            a.get_value_names()
                                .and_then(|v| v.first())
                                .map(|v| v.to_string())
                        } else {
                            None
                        };
                        let mut conflicts: Vec<String> = cmd
                            .get_arg_conflicts_with(a)
                            .iter()
                            .map(|c| c.get_id().to_string())
                            .collect();
                        conflicts.sort();
                        (
                            name,
                            a.is_positional(),
                            value_name,
                            a.is_required_set(),
                            matches!(a.get_action(), clap::ArgAction::Append),
                            conflicts,
                        )
                    })
                    .collect();
                rows.sort();
                out.insert(path.join(" "), (about, rows));
            }
            for sub in cmd.get_subcommands() {
                let mut p = path.clone();
                p.push(sub.get_name().to_string());
                walk(sub, p, out);
            }
        }

        let mut cmd = super::Cli::command();
        cmd.build();
        let mut clap_tree = BTreeMap::new();
        walk(&cmd, Vec::new(), &mut clap_tree);
        assert!(
            clap_tree.len() > 30,
            "the walk found {} commands",
            clap_tree.len()
        );

        let catalog = spec_spine_core::capability_catalog().unwrap();
        let mut bound: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for op in &catalog.operations {
            let Some(cli) = &op.cli else { continue };
            let path = cli.argv.join(" ");
            bound.entry(path.clone()).or_default().push(op.name.clone());
            let Some((about, rows)) = clap_tree.get(&path) else {
                panic!("{} is bound to `{path}`, which clap does not wire", op.name);
            };
            let mut flags: Vec<Row> = cli
                .flags
                .iter()
                .map(|f| {
                    (
                        f.name.clone(),
                        f.positional,
                        f.value_name.clone(),
                        f.required,
                        f.repeatable,
                        f.conflicts_with.clone(),
                    )
                })
                .collect();
            flags.sort();
            assert_eq!(
                &flags, rows,
                "{}: the catalog's arguments for `{path}` differ from clap's",
                op.name
            );
            // A variant a flag selects says what that flag makes it (spec 167
            // D-14); the operation no flag selects carries the command's about.
            if cli.selector.is_empty() {
                assert_eq!(
                    &op.summary, about,
                    "{}: summary differs from `{path}`'s clap about",
                    op.name
                );
            }
        }
        let wired: Vec<&String> = clap_tree.keys().collect();
        let cataloged: Vec<&String> = bound.keys().collect();
        assert_eq!(
            wired, cataloged,
            "a command clap wires has no catalog operation, or the reverse (spec 162 §3.10)"
        );
    }
}
