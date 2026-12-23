//! The `spec-spine.toml` configuration model.
//!
//! Everything the reference repos had to fork over is a knob here. An absent
//! config yields a working default for a single-Cargo-workspace repo with
//! `specs/` at the root ([`Config::default`]). Every struct is
//! `#[serde(default, deny_unknown_fields)]`: missing keys default, and a
//! *misspelled* knob is a loud [`Error::Config`] rather than a silently-ignored
//! setting: the exact failure class that left template-encore blind to its npm
//! packages. See `docs/design/00-architecture.md` §3.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// The full configuration. All sections are optional. `Default` is derived;
/// each field's own `Default` supplies the conventional value.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub manifest: ManifestConfig,
    /// Opt-in `domain` taxonomy (empty `allowed` ⇒ free-text/disabled).
    pub domains: AllowlistConfig,
    /// Opt-in `kind` taxonomy, symmetric with `domains` (empty ⇒ disabled).
    pub kind: AllowlistConfig,
    pub layout: LayoutConfig,
    pub index: IndexConfig,
    pub branding: BrandingConfig,
    pub coupling: CouplingConfig,
    pub provenance: ProvenanceConfig,
    pub frontmatter: FrontmatterConfig,
    pub lint: LintConfig,
    /// `[coverage]`: the declared governed scope (spec 078).
    pub coverage: CoverageConfig,
    /// `[acceptance]`: what selects the whole corpus's acceptance (spec 158).
    pub acceptance: AcceptanceConfig,
    pub meta: MetaConfig,
}

/// `[manifest]`: how a manifest links a compilation unit back to its spec.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ManifestConfig {
    /// Drives both `[package.metadata.<ns>].spec` (Cargo) and `"<ns>".spec`
    /// (package.json). OAP used `oap`; aide/encore used `spec`.
    pub metadata_namespace: String,
}

impl Default for ManifestConfig {
    fn default() -> Self {
        ManifestConfig {
            metadata_namespace: "spec-spine".to_string(),
        }
    }
}

/// A reusable opt-in categorical allowlist (used by `[domains]` and `[kind]`).
///
/// Empty ⇒ the field is free-text / disabled (no enum check). Non-empty ⇒ a
/// closed enum: the field value, *when present*, must be a member (a `V`-error
/// otherwise). Field absence is allowed.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AllowlistConfig {
    pub allowed: Vec<String>,
}

impl AllowlistConfig {
    /// True if this taxonomy is disabled (no allowlist configured).
    pub fn is_disabled(&self) -> bool {
        self.allowed.is_empty()
    }

    /// True if `value` is permitted: always when disabled, else membership.
    pub fn permits(&self, value: &str) -> bool {
        self.is_disabled() || self.allowed.iter().any(|a| a == value)
    }
}

/// `[layout]`: path conventions. Never hardcode `specs/`, `.derived/`, etc.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutConfig {
    pub specs_dir: String,
    pub derived_dir: String,
    pub standards_dir: String,
    pub schemas_dir: String,
    /// Root Cargo workspace manifest (relative to repo root).
    pub cargo_workspace: String,
    /// Manifests that DECLARE npm/pnpm workspace members. The indexer reads
    /// member globs from whichever exists. The default reads root
    /// `package.json#workspaces`, fixing the template-encore bug where a
    /// hardcoded `public/pnpm-workspace.yaml` made all npm packages invisible.
    pub npm_workspaces: Vec<String>,
    /// Crates outside the root Cargo workspace.
    pub standalone_rust_workspaces: Vec<String>,
    /// npm packages outside the declared workspaces.
    pub standalone_npm_packages: Vec<String>,
    /// A declared, ungoverned tool-state root (spec 036). Empty means **no
    /// state root is declared**, and every behavior keyed on it is inert.
    ///
    /// Declared: the gates recognize it, so `couple` bypasses it, `coverage`
    /// excludes it from classification, the resolver does not scan it, and it
    /// contributes to no content hash. Ungoverned: spec-spine never reads its
    /// contents and never writes into it, so the purity invariant holds (a root
    /// read from would be a second input to functions contracted to be pure in
    /// the corpus, and one written to would make a read command mutate the tree).
    ///
    /// A default of `.spec-spine/` was rejected: silently bypassing a real path
    /// in every adopter's repo on upgrade changes what the gate refuses, and a
    /// gate that quietly stops refusing something is the regression this project
    /// can least afford.
    pub state_dir: String,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        LayoutConfig {
            specs_dir: "specs".to_string(),
            derived_dir: ".derived".to_string(),
            standards_dir: "standards/spec".to_string(),
            schemas_dir: "standards/schemas".to_string(),
            cargo_workspace: "Cargo.toml".to_string(),
            npm_workspaces: vec![
                "package.json".to_string(),
                "pnpm-workspace.yaml".to_string(),
            ],
            standalone_rust_workspaces: Vec::new(),
            standalone_npm_packages: Vec::new(),
            state_dir: String::new(),
        }
    }
}

impl LayoutConfig {
    /// Whether `path` (repo-relative, POSIX) lies under the declared state root.
    ///
    /// Always false when no root is declared. Matching is separator-aware, so a
    /// root of `state` covers `state` itself and `state/journal.db` but never
    /// `stateful/x`: a prefix test on the raw string would silently ungovern a
    /// sibling directory that merely shares a name.
    pub fn is_state_path(&self, path: &str) -> bool {
        under(&self.state_dir, path)
    }

    /// Whether `path` (repo-relative, POSIX) lies under the **configured**
    /// derived root (spec 092 §3.8).
    ///
    /// The derived tree is compiler output wherever it is configured to sit,
    /// and two places in the engine used to answer that question by spelling
    /// the default: the coupling gate's built-in bypass floor, and the source
    /// and territory walks (which prune by path *component*, a form that cannot
    /// express a nested root like `.statecraft/derived` without also excluding
    /// every directory named `derived` anywhere in the tree).
    ///
    /// Same separator-aware matching as [`Self::is_state_path`], and for the
    /// same reason: a raw prefix test would swallow a sibling `.derived-old/`.
    /// Unlike the state root this is never empty in a valid configuration, so
    /// there is no "not declared" answer.
    pub fn is_derived_path(&self, path: &str) -> bool {
        under(&self.derived_dir, path)
    }
}

/// Whether `path` is `root` or lies beneath it, both reduced by [`trim_root`].
/// An empty root matches nothing.
fn under(root: &str, path: &str) -> bool {
    let root = trim_root(root);
    if root.is_empty() {
        return false;
    }
    let path = trim_root(path);
    path == root || path.strip_prefix(root).is_some_and(|r| r.starts_with('/'))
}

/// A layout root reduced to its comparable form: no trailing slash, and no
/// leading `./`, so `state`, `state/` and `./state` name one root (the handling
/// spec 033 established for `specs_dir`).
fn trim_root(value: &str) -> &str {
    value
        .trim_end_matches('/')
        .strip_prefix("./")
        .unwrap_or_else(|| value.trim_end_matches('/'))
}

/// `[index]`: inputs and exclusions for the codebase indexer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IndexConfig {
    /// Globs folded into the content-hash beyond the always-hashed core
    /// (all spec.md + discovered manifests + `spec-spine.toml`).
    pub extra_hashed_inputs: Vec<String>,
    /// Directory names pruned from symbol/section resolution walks.
    pub resolver_exclusions: Vec<String>,
    /// `[index.slices]` (spec 011): named glob groups, each emitted as a
    /// `build.sliceHashes` entry and gated by `index check --slice <name>`.
    /// Names match `[a-z0-9][a-z0-9-]*`; each list is non-empty, with
    /// `extra_hashed_inputs` pattern semantics. Slices are independent of the
    /// global hash: listing a file here does NOT fold it into `contentHash`.
    pub slices: BTreeMap<String, Vec<String>>,
}

impl Default for IndexConfig {
    fn default() -> Self {
        IndexConfig {
            // Spec 058: the trailing `/*` is load-bearing. In the `glob`
            // crate `dir/**` enumerates directories, and `glob_files` keeps
            // only entries that are files, so the bare form these two carried
            // until 069 matched nothing at all: an adopter on the default
            // folded no governance file into any content hash and was told
            // nothing. `dir/**/*` is the same intent, spelled so it matches.
            extra_hashed_inputs: vec![
                "standards/**/*".to_string(),
                ".github/workflows/**/*".to_string(),
            ],
            slices: BTreeMap::new(),
            resolver_exclusions: vec![
                "target".to_string(),
                "node_modules".to_string(),
                ".derived".to_string(),
                "dist".to_string(),
                "build".to_string(),
                ".next".to_string(),
            ],
        }
    }
}

/// `[branding]`: identifiers stamped into emitted `build` metadata.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BrandingConfig {
    pub compiler_id: String,
    pub indexer_id: String,
}

impl Default for BrandingConfig {
    fn default() -> Self {
        BrandingConfig {
            compiler_id: "spec-spine".to_string(),
            indexer_id: "spec-spine".to_string(),
        }
    }
}

/// `[coupling]`: the PR-time gate's exemptions and waiver keyword.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CouplingConfig {
    /// **Additional** paths exempt from the gate, on top of the always-applied
    /// hardcoded floor (`spec_spine_core::DEFAULT_BYPASS_PREFIXES`). Match rules:
    /// trailing `/` ⇒ dir prefix; leading `**/` ⇒ tail-suffix anywhere; else
    /// exact file. This list is **additive**: it adds to the floor and can never
    /// remove a floor entry. The default is **empty**: the floor is the single
    /// built-in source, so an adopter declares only their own additions rather
    /// than restating (and seeming able to override) the floor.
    pub bypass_prefixes: Vec<String>,
    /// The PR-body waiver keyword; the free-text reason follows the colon.
    pub waiver_keyword: String,
    /// Opt-in mechanical auto-waiver for dependency-only diffs (spec 005
    /// §3.5). When `true` and no PR-body waiver is present, the CLI compares
    /// the parsed base/head JSON of every non-bypassed changed path: if all
    /// are `package.json` manifests whose only differences are version
    /// strings inside the standard dependency tables (same package keys),
    /// the gate self-waives: the path dependabot-class PRs cannot take
    /// (they can edit neither specs nor PR bodies). Anything beyond a
    /// version string (a new package, a `scripts` edit, spec-binding
    /// metadata) refuses the auto-waiver, fail-closed. Default `false`.
    pub auto_waive_dependency_only: bool,
    /// Opt-in ownership ratchet (spec 029). When `true`, a changed source file
    /// inside a discovered package that no spec **specifically** claims is a
    /// `C-002` violation instead of being skipped as "not a coupling concern".
    /// Specific means a resolved ownership-bearing unit (file / section /
    /// symbol / directory / crate / module) or a `// Spec:` comment header;
    /// a manifest floor alone (`[package.metadata.<ns>].spec`, spec 005 §3.6)
    /// does not count, because it covers a whole package regardless of what
    /// anyone has thought about. Default `false`: `C-001` holds for any
    /// corpus the day it is written, but full coverage is a state a repo has
    /// to reach first. `spec-spine index coverage` reports the distance.
    pub require_ownership: bool,
}

impl Default for CouplingConfig {
    fn default() -> Self {
        CouplingConfig {
            // Empty by design: the floor lives in `couple.rs` and is always
            // unioned in; duplicating it here was redundant and misleadingly
            // implied it was overridable.
            bypass_prefixes: Vec::new(),
            waiver_keyword: "Spec-Drift-Waiver:".to_string(),
            auto_waive_dependency_only: false,
            require_ownership: false,
        }
    }
}

/// `[provenance]`: the OPEN provenance-scheme registry (kind → URI scheme).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProvenanceConfig {
    pub uri_schemes: BTreeMap<String, String>,
}

impl Default for ProvenanceConfig {
    fn default() -> Self {
        let mut uri_schemes = BTreeMap::new();
        uri_schemes.insert("knowledge".to_string(), "knowledge://".to_string());
        uri_schemes.insert("code-fingerprint".to_string(), "fingerprint://".to_string());
        ProvenanceConfig { uri_schemes }
    }
}

/// `[frontmatter]`: recognized-key extensions.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FrontmatterConfig {
    /// Keys an adopter recognizes (suppresses the lint's unknown-key warning);
    /// they still overflow into `extra_frontmatter`.
    pub extra_known_keys: Vec<String>,
}

/// `[lint]`: opt-in conformance conventions (spec 046).
///
/// A table of its own rather than a field on an existing one, because no
/// existing home is honest: `[frontmatter]` configures the authored grammar and
/// this is not a grammar rule, and `[coupling]` is the PR-time gate, where this
/// never runs. The table names what the knob gates, and it is where the next
/// opt-in convention belongs, so that one does not have to relitigate this.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LintConfig {
    /// Emit `L-007` for a `depends_on` entry that does not name a lower
    /// ordinal than the spec declaring it (spec 046 §3.2).
    ///
    /// Off by default. The convention is real but not universal: a corpus that
    /// files by domain, or one that renumbered once and lives with the result,
    /// holds a coherent position this lint would spam. Adopters who want it
    /// asked for it by each writing the same script; the knob is how they stop
    /// maintaining it, not a verdict on anybody who did not.
    pub require_ordinal_monotonic_depends_on: bool,
    /// Glob patterns naming claimed paths this corpus deliberately leaves out
    /// of every content hash, suppressing `L-008` for them (spec 050).
    ///
    /// An unwitnessed claim is a real gap and a legitimate state, and a corpus
    /// that has decided which of its gaps are deliberate should be able to
    /// write that decision down rather than carry a permanent warning it has
    /// agreed to ignore. Every entry is still counted by `index check`, which
    /// reports the total and how many of it this list covers: the list makes an
    /// exception explicit, never invisible.
    ///
    /// Patterns match the repo-relative POSIX path.
    pub unwitnessed_allowed: Vec<String>,
    /// Report `L-020`, front matter that is not in the plain form, as an error
    /// (spec 235).
    ///
    /// Off by default, where `L-020` is a note: YAML allows many spellings of
    /// one value, and a corpus that uses another is still valid.
    pub require_plain_front_matter: bool,
}

/// `[coverage]`: paths this corpus governs whatever their extension and
/// wherever they sit (spec 078).
///
/// The ownership ratchet's universe is otherwise inferred: a source extension
/// inside a discovered package. That leaves out governance files at the root,
/// scripts and hooks in no package, and anything whose extension is not code.
/// A declared scope adds them to the coverage universe, and so to `index
/// coverage` and to `C-002`. Empty by default, so no verdict moves on upgrade.
///
/// Both lists are glob patterns over repo-relative POSIX paths, matched with the
/// semantics `[index] extra_hashed_inputs` uses, trap included: `dir/**`
/// matches directories and so no files, and `dir/**/*` is what matches files.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverageConfig {
    /// Paths that join the coverage universe regardless of extension or package.
    /// A resolver exclusion and a bypass still win (spec 078 §3.3).
    pub governed_scope: Vec<String>,
    /// Carved back out of `governed_scope`, applied after it. It removes only
    /// what the scope added, never a file in the universe for another reason.
    pub governed_scope_exclusions: Vec<String>,
}

/// `[acceptance]`: how `verify --affected-by` selects acceptance (spec 158).
///
/// Empty by default, so a corpus that configures nothing selects by reference
/// alone: a spec whose `spec.md` changed, or whose effective plan names a
/// changed spec, a changed path or a changed test.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AcceptanceConfig {
    /// Glob patterns over repo-relative POSIX paths. A change touching any path
    /// one of them matches selects every spec, with rule `select-all` (spec 158
    /// §3.3): the paths a corpus's plans run, so that any change to them may
    /// have moved what every plan asserts.
    ///
    /// Matched with `*` and `?` stopping at `/`, and `**` spanning directories,
    /// so `crates/*/src/**/*` is every file below any crate's `src`. The trap
    /// of `[index] extra_hashed_inputs` applies: `dir/**` matches directories
    /// and so no files.
    pub select_all_on: Vec<String>,
}

/// `[meta]`: facts about the governed repository itself (spec 055).
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetaConfig {
    /// The spec-spine version this repository is governed by, as a semver
    /// **requirement** (`"0.15.0"`, `">=0.15, <0.16"`, `"=0.15.0"`).
    ///
    /// Absent means unpinned, which is every existing repository.
    ///
    /// A requirement rather than an exact version, because both intentions are
    /// legitimate: an adopter reproducing a byte-identical ledger pins exactly
    /// with `=`, and one who wants fixes but not a MAJOR writes a range. A
    /// single exact string would force the first on everybody and produce a pin
    /// that is bumped without being thought about.
    ///
    /// A config key rather than a `.spec-spine-version` sidecar: one file
    /// already governs the repository, `spec-spine config show` reports it with
    /// everything else, and a sidecar would be a second configuration surface
    /// with its own discovery rules for one scalar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_version: Option<String>,
}

/// One comparator of a version requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    /// `=1.2.3`: every stated field must match.
    Exact,
    /// `^1.2` or a bare `1.2`: up to the next breaking change.
    Caret,
    Gt,
    Ge,
    Lt,
    Le,
}

/// A parsed comparator: an operator and a possibly-partial version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Comparator {
    op: Op,
    major: u64,
    minor: Option<u64>,
    patch: Option<u64>,
}

/// A semver requirement: comparators joined by `,`, all of which must hold.
///
/// Cargo's conventions, deliberately, because that is what an adopter writing
/// `"^0.15"` or `">=0.15, <0.16"` will expect: a bare version is a caret
/// requirement, `=` is the exact one, `*` matches anything, and a missing minor
/// or patch is a wildcard rather than a zero.
///
/// Hand-written rather than pulled in as a dependency. The requirement grammar
/// this needs is small and closed, and `spec-spine-types` is the substrate every
/// binding wraps: it carries four serde crates and nothing else, and a version
/// pin is not the reason to change that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionReq(Vec<Comparator>);

impl VersionReq {
    /// Parse a requirement, or say why it is not one.
    pub fn parse(src: &str) -> std::result::Result<Self, String> {
        let mut out = Vec::new();
        for part in src.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if part == "*" {
                continue; // matches anything, so it constrains nothing
            }
            let (op, rest) = if let Some(r) = part.strip_prefix(">=") {
                (Op::Ge, r)
            } else if let Some(r) = part.strip_prefix("<=") {
                (Op::Le, r)
            } else if let Some(r) = part.strip_prefix('>') {
                (Op::Gt, r)
            } else if let Some(r) = part.strip_prefix('<') {
                (Op::Lt, r)
            } else if let Some(r) = part.strip_prefix('=') {
                (Op::Exact, r)
            } else if let Some(r) = part.strip_prefix('^') {
                (Op::Caret, r)
            } else {
                (Op::Caret, part)
            };
            out.push(parse_comparator(op, rest.trim())?);
        }
        Ok(VersionReq(out))
    }

    /// Does `version` satisfy every comparator?
    ///
    /// An empty requirement (`"*"`, or an empty string) matches everything,
    /// which is the same as being unpinned.
    pub fn matches(&self, version: (u64, u64, u64)) -> bool {
        self.0.iter().all(|c| c.matches(version))
    }
}

fn parse_comparator(op: Op, src: &str) -> std::result::Result<Comparator, String> {
    // Strip any pre-release / build metadata: this tool's own versions carry
    // none, and comparing them would be grammar nobody here needs.
    let core = src.split(['-', '+']).next().unwrap_or(src);
    let mut parts = core.split('.');
    let major = next_number(&mut parts, src)?.ok_or_else(|| format!("'{src}' has no major"))?;
    let minor = next_number(&mut parts, src)?;
    let patch = next_number(&mut parts, src)?;
    if parts.next().is_some() {
        return Err(format!("'{src}' has more than three components"));
    }
    Ok(Comparator {
        op,
        major,
        minor,
        patch,
    })
}

fn next_number<'a>(
    parts: &mut impl Iterator<Item = &'a str>,
    src: &str,
) -> std::result::Result<Option<u64>, String> {
    match parts.next() {
        None => Ok(None),
        Some("*") | Some("x") | Some("X") => Ok(None),
        Some(n) => n
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("'{src}' is not a version: '{n}' is not a number")),
    }
}

impl Comparator {
    fn matches(&self, (vmaj, vmin, vpat): (u64, u64, u64)) -> bool {
        let lower = (self.major, self.minor.unwrap_or(0), self.patch.unwrap_or(0));
        let v = (vmaj, vmin, vpat);
        match self.op {
            // Only the stated fields are compared, so `=0.15` accepts any patch
            // of 0.15, which is what writing two components asks for.
            Op::Exact => {
                vmaj == self.major
                    && self.minor.is_none_or(|m| vmin == m)
                    && self.patch.is_none_or(|p| vpat == p)
            }
            Op::Gt => v > lower,
            Op::Ge => v >= lower,
            Op::Lt => v < lower,
            Op::Le => v <= lower,
            // Up to the next breaking change, with 0.x treated as its own
            // major line, exactly as Cargo reads it: `^0.15` is
            // `>=0.15.0, <0.16.0`, and `^1.2` is `>=1.2.0, <2.0.0`.
            Op::Caret => {
                if v < lower {
                    return false;
                }
                if self.major > 0 {
                    return vmaj == self.major;
                }
                match self.minor {
                    // `^0` allows any 0.x.
                    None => vmaj == 0,
                    Some(m) => vmaj == 0 && vmin == m,
                }
            }
        }
    }
}

impl Config {
    /// Refuse when `[meta] required_version` is present and `running` does not
    /// satisfy it (spec 055 §3.2).
    ///
    /// [`Error::Refused`] (exit 2, spec 132): a precondition the tool cannot
    /// honour, and nothing was done. Not 1 (nothing was validated or found),
    /// and not 0. A requirement that is not semver is [`Error::Config`], also
    /// exit 2.
    ///
    /// The message names the requirement, the running version, and where the
    /// pin lives, because an operator told only "version mismatch" has to go
    /// find all three.
    pub fn check_required_version(&self, running: &str) -> Result<()> {
        let Some(req_src) = &self.meta.required_version else {
            return Ok(());
        };
        let req = VersionReq::parse(req_src).map_err(|e| {
            Error::Config(format!(
                "[meta] required_version '{req_src}' is not a semver requirement: {e}"
            ))
        })?;
        // Spec 132 §3.2: a pin the running binary does not satisfy is a
        // refusal, exit 2. A pin that is not a requirement at all stays a
        // configuration error.
        let Some(version) = crate::parse_semver(running) else {
            return Err(Error::Refused(format!(
                "cannot compare the running version '{running}' against [meta] \
                 required_version '{req_src}'"
            )));
        };
        if req.matches(version) {
            return Ok(());
        }
        Err(Error::Refused(format!(
            "this repository requires spec-spine {req_src} (spec-spine.toml [meta] \
             required_version); running {running}. Install the required version, or \
             change the pin deliberately"
        )))
    }
}

/// Where a bypass entry came from (spec 047 §3.2).
///
/// Attribution is the load-bearing part of `config show`, and the reason it is
/// not a TOML echo. A consumer answers two different questions from the same
/// list: "is this path bypassed" (the merged list) and "did the adopter ask for
/// that" (the source). An unattributed merge answers only the first, and an
/// orchestrator deciding whether a target's configuration is unusual needs the
/// second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BypassSource {
    /// `couple.rs::DEFAULT_BYPASS_PREFIXES`, compiled into the binary.
    BuiltIn,
    /// The adopter's `[coupling] bypass_prefixes`.
    #[serde(rename = "spec-spine.toml")]
    Config,
}

impl BypassSource {
    /// The token the prose rendering prints in parentheses.
    pub fn label(self) -> &'static str {
        match self {
            BypassSource::BuiltIn => "built-in",
            BypassSource::Config => "spec-spine.toml",
        }
    }
}

/// One entry of the merged bypass list the gate matches against (spec 047 §3.2).
///
/// An entry declared in both lists appears **once**, attributed to both. That is
/// legal and harmless, since the match is an `or`; reporting it twice would
/// suggest a duplicate the adopter should remove when there is nothing to fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BypassEntry {
    pub prefix: String,
    /// Every list this prefix appears in, built-in first.
    pub sources: Vec<BypassSource>,
}

/// `[coupling]` as the gate resolves it: the adopter's keys, plus the bypass
/// list merged with the built-in floor and attributed (spec 047 §3.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectiveCouplingConfig {
    pub waiver_keyword: String,
    pub require_ownership: bool,
    pub auto_waive_dependency_only: bool,
    /// The merged list, in the order the gate evaluates it: the built-in floor
    /// first, then the adopter's entries in their declared order. A consumer
    /// reimplementing the match gets the same answer in the same order, which
    /// is the whole point of publishing it.
    pub bypass_prefixes: Vec<BypassEntry>,
}

/// The configuration the verbs in this process would consume, every default
/// resolved (spec 047 §3.4).
///
/// No field is omitted for being defaulted. Omitting them would rebuild the
/// problem this exists to solve: a consumer would see a short document and have
/// to know which absences mean which values, which is reading `spec-spine.toml`
/// again with extra steps. The verb is worth having precisely because it is
/// exhaustive.
///
/// Keys are snake_case, unlike every other emitted JSON in this system. Those
/// are machine artifacts and camelCase is their house style; this document is a
/// mirror of an authored TOML file, and a consumer holding the report beside
/// `spec-spine.toml` should be reading the same token in both. Mixing the two
/// (a camelCase envelope over snake_case tables) would be worse than either.
///
/// Mirrors [`Config`]'s tables one for one, with `coupling` widened. That
/// duplication is guarded by a test asserting the two key sets agree, so a
/// table added to `Config` and forgotten here fails the build rather than
/// silently going unreported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectiveConfig {
    /// [`crate::CONFIG_VERSION`], so a consumer pinning against this shape has
    /// the shape's version in the document rather than inferring it from the
    /// binary's `--version`.
    pub config_version: String,
    pub manifest: ManifestConfig,
    pub domains: AllowlistConfig,
    pub kind: AllowlistConfig,
    pub layout: LayoutConfig,
    pub index: IndexConfig,
    pub branding: BrandingConfig,
    pub coupling: EffectiveCouplingConfig,
    pub provenance: ProvenanceConfig,
    pub frontmatter: FrontmatterConfig,
    pub lint: LintConfig,
    /// `[coverage]`: the declared governed scope (spec 078).
    pub coverage: CoverageConfig,
    /// `[acceptance]`: what selects the whole corpus's acceptance (spec 158).
    pub acceptance: AcceptanceConfig,
    pub meta: MetaConfig,
}

impl EffectiveConfig {
    /// Build the report from a loaded [`Config`] and the merged bypass list.
    ///
    /// The bypass list is passed in rather than computed here because the
    /// built-in floor lives in `spec-spine-core` (the gate that matches against
    /// it owns it), and this crate is below that one in the dependency order.
    pub fn new(config: &Config, bypass_prefixes: Vec<BypassEntry>) -> Self {
        EffectiveConfig {
            config_version: crate::CONFIG_VERSION.to_string(),
            manifest: config.manifest.clone(),
            domains: config.domains.clone(),
            kind: config.kind.clone(),
            layout: config.layout.clone(),
            index: config.index.clone(),
            branding: config.branding.clone(),
            coupling: EffectiveCouplingConfig {
                waiver_keyword: config.coupling.waiver_keyword.clone(),
                require_ownership: config.coupling.require_ownership,
                auto_waive_dependency_only: config.coupling.auto_waive_dependency_only,
                bypass_prefixes,
            },
            provenance: config.provenance.clone(),
            frontmatter: config.frontmatter.clone(),
            lint: config.lint.clone(),
            coverage: config.coverage.clone(),
            acceptance: config.acceptance.clone(),
            meta: config.meta.clone(),
        }
    }
}

/// Load and validate a `spec-spine.toml` from its source text.
///
/// Returns [`Error::Config`] (mapped to exit code 2) on any malformed or
/// unknown-key error; never panics.
pub fn load_config(toml_src: &str) -> Result<Config> {
    let config: Config = toml::from_str(toml_src).map_err(|e| Error::Config(e.to_string()))?;
    validate_config(&config)?;
    Ok(config)
}

/// The rules a [`Config`] must satisfy wherever it comes from (spec 129).
///
/// [`load_config`] runs them on a parsed `spec-spine.toml`, and the core
/// crate's JSON facade runs them on every configuration it deserializes, so a
/// binding cannot hand the engine a configuration no `spec-spine.toml` could
/// hold. Each rule is over the values as written: nothing is resolved against
/// the filesystem, no clock or environment is read, and the version pin
/// (`[meta] required_version`) is not checked here, because only the running
/// binary knows the version it would compare against (129 3.4).
pub fn validate_config(config: &Config) -> Result<()> {
    validate_slices(config)?;
    validate_derived_dir(config)?;
    validate_read_roots(config)?;
    validate_state_dir(config)
}

/// `layout.derived_dir` names a directory inside the repository (spec 128 3.1).
///
/// `compile`, `index` and `attest` write, create and prune below it, and the
/// configuration is committed content, so a value leaving the repository made
/// those verbs write and prune wherever it pointed. The rule is over the value
/// as written and the same on every platform (128 D-2): nothing is resolved
/// against the filesystem, so a repository reached through a link is
/// unaffected. `\` and `:` are refused everywhere because on Windows they are a
/// separator and a drive or stream form, as spec 126 refuses them in a derived
/// file name. An empty value and `.` name the repository root, which is inside
/// it (128 D-3).
fn validate_derived_dir(config: &Config) -> Result<()> {
    let raw = &config.layout.derived_dir;
    match crate::repo_path::repo_path_problem(raw) {
        None => Ok(()),
        Some(why) => Err(Error::Config(format!(
            "layout.derived_dir '{raw}' must name a directory inside the repository, and it \
             {why}: compile, index and attest would write and prune outside it \
             (specs 128, 144). Use a relative path of plain segments, such as '.derived'"
        ))),
    }
}

/// `layout.specs_dir` and `layout.standards_dir` name directories inside the
/// repository (spec 144 §3.2), by the rule `derived_dir` follows. Every verb
/// reads the corpus through the first, and `delta` classifies a change under
/// the second as constitutional, so a value leaving the repository made the
/// engine read, and judge, a tree the repository does not hold.
fn validate_read_roots(config: &Config) -> Result<()> {
    for (key, raw) in [
        ("specs_dir", &config.layout.specs_dir),
        ("standards_dir", &config.layout.standards_dir),
    ] {
        if let Some(why) = crate::repo_path::repo_path_problem(raw) {
            return Err(Error::Config(format!(
                "layout.{key} '{raw}' must name a directory inside the repository, and it \
                 {why} (spec 144). Use a relative path of plain segments"
            )));
        }
    }
    Ok(())
}

/// `layout.state_dir` may not overlap `specs_dir` or `derived_dir` in either
/// direction (spec 036 3.2).
///
/// The comparison is against the **resolved** values of those two keys, never
/// against their defaults. Both are configurable, so a check written against the
/// literal `specs` would clear a repo with `specs_dir = "corpus"` and
/// `state_dir = "corpus/state"` and quietly make every `spec.md` under it
/// ungoverned. This is the defect spec 033 fixed in `couple.rs`, and a
/// validation rule is exactly where a default is easiest to hardcode.
///
/// The test is overlap, not equality, because the dangerous values are the ones
/// that *contain* a root: a `state_dir` of `.` ungoverns the whole repository,
/// and every gate then keeps exiting 0 while adjudicating nothing. The
/// descendant direction is refused too, since a path inside a governed root and
/// an ungoverned one at once would need a precedence rule for a situation with
/// no legitimate use, and refusing the configuration is cheaper than specifying
/// which root wins.
fn validate_state_dir(config: &Config) -> Result<()> {
    // The raw value decides whether a root was declared at all. Normalizing
    // first would fold `/` into the empty string and read a value the adopter
    // wrote as *unset*, which is the silent-nothing outcome every arm below
    // exists to refuse.
    let raw = &config.layout.state_dir;
    if raw.is_empty() {
        return Ok(());
    }

    // Not a repo-relative directory. Each such value matches no path the gates
    // ever test, so they would behave as though no root were declared while the
    // config says one is: silence that claims to be a decision.
    //
    // The `..` test is over **segments**, not prefixes. `..`, `../x` and
    // `x/../y` are all inert for the same reason (a repo-relative path produced
    // by `rel_posix` carries no `..`), and three rounds of review found three
    // separate spellings of it, so the check closes the class rather than
    // another instance of it.
    let traverses = raw.split('/').any(|segment| segment == "..");
    // Spec 144: the shared rule adds the Windows forms (`\`, `:`, a device-name
    // segment) to the two this arm always refused.
    if raw.starts_with('/') || traverses || crate::repo_path::repo_path_problem(raw).is_some() {
        return Err(Error::Config(format!(
            "layout.state_dir '{raw}' is not a repo-relative directory: an absolute path, or \
             one carrying a '..' segment, would match no path the gates test and would \
             silently declare nothing"
        )));
    }

    // The repository root contains every governed root, so it fails the overlap
    // test below only if that test knows `.` is an ancestor of everything, which
    // a string comparison does not. Refused by name instead: this is the value
    // spec 036 3.2 calls the worst outcome, since every gate would keep exiting
    // 0 while adjudicating nothing at all.
    let state = trim_root(raw);
    if state.is_empty() || state == "." {
        return Err(Error::Config(format!(
            "layout.state_dir '{raw}' is the repository root: a state root is ungoverned, \
             so declaring the whole repository one would silence every gate"
        )));
    }

    // The comparison is against the **resolved** values of the two governed
    // roots, never against their defaults. Both are configurable, so a check
    // written against the literal `specs` would clear a repo with
    // `specs_dir = "corpus"` and `state_dir = "corpus/state"` and quietly make
    // every `spec.md` under it ungoverned. This is the defect spec 033 fixed in
    // `couple.rs`, and a validation rule is exactly where a default is easiest
    // to hardcode.
    //
    // The test is overlap, not equality, because the dangerous values are the
    // ones that *contain* a root. The descendant direction is refused too, since
    // a path inside a governed root and an ungoverned one at once would need a
    // precedence rule for a situation with no legitimate use, and refusing the
    // configuration is cheaper than specifying which root wins.
    for (key, value) in [
        ("specs_dir", &config.layout.specs_dir),
        ("derived_dir", &config.layout.derived_dir),
    ] {
        let other = trim_root(value);
        if other.is_empty() {
            continue;
        }
        let contains =
            |a: &str, b: &str| a == b || b.strip_prefix(a).is_some_and(|r| r.starts_with('/'));
        if contains(state, other) || contains(other, state) {
            return Err(Error::Config(format!(
                "layout.state_dir '{raw}' overlaps layout.{key} '{value}': a state root is \
                 ungoverned, so it may not equal, contain, or sit inside a governed root"
            )));
        }
    }
    Ok(())
}

/// `[index.slices]` grammar (spec 011 §3.1): names match
/// `[a-z0-9][a-z0-9-]*`, glob lists are non-empty.
fn validate_slices(config: &Config) -> Result<()> {
    for (name, globs) in &config.index.slices {
        let mut chars = name.chars();
        let head_ok = chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let tail_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !(head_ok && tail_ok) {
            return Err(Error::Config(format!(
                "[index.slices] name '{name}' must match [a-z0-9][a-z0-9-]*"
            )));
        }
        if globs.is_empty() {
            return Err(Error::Config(format!(
                "[index.slices] '{name}' must list at least one glob"
            )));
        }
    }
    Ok(())
}
