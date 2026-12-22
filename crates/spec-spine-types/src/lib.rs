//! # spec-spine-types
//!
//! The typed data substrate for spec-spine: configuration, the spec frontmatter
//! grammar, the authority-unit and typed-edge vocabulary, the registry DTOs,
//! schema-version constants, and the stable [`Error`] enum.
//!
//! Everything here is plain, owned, `serde`-serializable data (no lifetimes,
//! generics, or trait objects at the public boundary) so the same types back
//! both the `spec-spine-core` engine and future FFI bindings.
//!
//! See `docs/design/00-architecture.md` for the design and the provenance of
//! the ported semantics.
//!
//! ## Layout
//! - [`config`]: the `spec-spine.toml` model ([`Config`]).
//! - [`coverage`]: the ownership-coverage report DTOs (spec 029).
//! - [`delta`]: the change-classification report (spec 071).
//! - [`frontmatter`]: the authored grammar ([`Frontmatter`], [`parse_frontmatter`]).
//! - [`unit`] / [`edges`]: the authority-unit and relationship vocabulary.
//! - [`registry`]: the compiled spec-as-source DTOs ([`Registry`]).
//! - [`verify`]: declared-acceptance plan and report shapes (spec 043).
//! - [`version`]: schema-version constants.
//! - [`error`]: the [`Error`] enum and its exit-code contract.

pub mod attest;
pub mod capabilities;
pub mod capability;
pub mod codebase;
pub mod config;
pub mod content;
pub mod context_packet;
pub mod context_packet_delta;
pub mod coverage;
pub mod delta;
pub mod documentation_manifest;
pub mod edges;
pub mod edit_plan;
pub mod error;
pub mod frontmatter;
pub mod impact;
pub mod intent;
pub mod interface;
pub mod moves;
pub mod obligation;
pub mod projection;
pub mod reference;
pub mod registry;
pub mod relocation;
pub mod repo_path;
pub mod schema;
pub mod snapshot;
pub mod traceability;
pub mod unit;
pub mod verdict;
pub mod verify;
pub mod version;
pub mod yaml;

// --- curated public prelude (the names callers reach for most) ---

pub use attest::{
    ATTESTATION_SCHEMA_VERSION, AttestedLifecycle, AttestedUnit, CompileVerdict, CorpusAttestation,
    CoupleVerdict, LedgerSeal, LintVerdict, ResolutionVerdict, SpecAttestation, SpecVerdicts,
    ToolStamp, Verdicts,
};
pub use capabilities::{Capabilities, SchemaAxis, VerbCapability};
pub use capability::{
    AddedEffects, Bound, Budget, CapabilitiesDiscovery, CapabilityCatalog, CapabilityVerifyReport,
    CapabilityVerifyRequest, CatalogDiscovery, CliBinding, ConditionalEffects, Deprecation,
    Effects, Example, ExitOutcome, FacadeBinding, Flag, InterfaceDiscovery, Operation, PinResult,
    Precondition, RequestRef, ResponseRef,
};
pub use codebase::{
    CodebaseIndex, Diagnostic, Diagnostics, ImplementingPath, IndexBuild, IndexInputs,
    IndexPackageShard, IndexSpecShard, InputDigest, LineSpan, PackageKind, PackageRecord,
    ResolvedLocation, ResolvedUnit, SourceField, TraceMapping, TraceSource, Traceability,
};
pub use config::{
    AcceptanceConfig, AllowlistConfig, BrandingConfig, BypassEntry, BypassSource, Config,
    CouplingConfig, CoverageConfig, EffectiveConfig, EffectiveCouplingConfig, FrontmatterConfig,
    IndexConfig, LayoutConfig, LintConfig, ManifestConfig, MetaConfig, ProvenanceConfig,
    VersionReq, load_config, validate_config,
};
pub use content::{
    CoalescedSelector, ContentCompleteness, ContentContinuation, ContentDirtyState, ContentItem,
    ContentOmission, ContentOmissionReason, ContentProjection, ContentRequest, ContentResolution,
    ContentResponse, ContentSelector, ContentSnapshot, ContentSnapshotBinding, ContentSpan,
};
pub use context_packet::{
    ContextPacket, PACKET_DEFAULT_MAX_BYTES, PACKET_DEFAULT_MAX_ITEMS, PACKET_MAX_BYTES_LIMIT,
    PACKET_MAX_ITEMS_LIMIT, PACKET_OPAQUE_LIMIT, PacketClosure, PacketInterface,
    PacketInterfaceKind, PacketMember, PacketMemberRequest, PacketOmission, PacketOmissionReason,
    PacketOrigin, PacketProducer, PacketRequest, PacketRequirement, PacketSnapshot, PacketWarning,
    PacketWarningCode,
};
pub use context_packet_delta::{
    CandidateCoverage, ChangeBasis, ChangedField, ContextDeltaRequest, ContextDeltaResult,
    ContextPacketDelta, ContextPacketFallback, DELTA_MAX_BYTES, DELTA_MAX_MANIFESTS,
    DELTA_MAX_PREDECESSOR_PAGES, DeltaCounts, DeltaEntry, DeltaFallbackReason, DeltaMemberState,
    DeltaPageLayout, DeltaPredecessor, DeltaTarget, FallbackPredecessor, FallbackTarget,
    InvalidationCandidate, InvalidationCandidates, MemberChange, MemberKey,
};
pub use coverage::{
    CoverageReport, Enumeration, Inventory, InventoryProvenance, NearMissHeader, NearMissReason,
    PackageCoverage,
};
pub use delta::{
    AuthorityDelta, ChangeKind, DeltaChange, DeltaClass, DeltaCommits, DeltaReport, PriorPolicy,
    RelocationCheck, ValueChange, VerificationDelta,
};
pub use documentation_manifest::{
    DOCUMENTATION_MANIFEST_SCHEMA, DocumentationFreshness, DocumentationManifest, ExampleExit,
    ExternalPurpose, ExternalResolution, FreshnessFinding, FreshnessReason, FreshnessStatus,
    MANIFEST_LABEL_LIMIT, MANIFEST_MAX_BYTES, MANIFEST_MAX_EXAMPLES,
    MANIFEST_MAX_EXTERNAL_REFERENCES, MANIFEST_MAX_INPUTS, MANIFEST_MAX_INTERFACES,
    MANIFEST_MAX_OUTPUTS, MANIFEST_MAX_REGIONS, ManifestExample, ManifestExternalReference,
    ManifestGenerator, ManifestInput, ManifestInterface, ManifestOmission, ManifestOutput,
    ManifestPacket, ManifestRegion, RegionKind, RegionSpan,
};
pub use edges::{
    CoAuthorityItem, ConstrainItem, ExtendItem, Origin, Provenance, ReferenceItem, RefineItem,
    SupersedeItem, SupersedeScope, SupersedeScoped,
};
pub use edit_plan::{
    AuthorityEffect, ClaimEdge, ConflictKind, DerivedTree, EDIT_PLAN_MAX_BYTES,
    EDIT_PLAN_MAX_OPERATIONS, EXPECTED_ABSENT, EditOperation, EditPlan, EditPlanRequest,
    FilePreview, FindingSeverity, PlanConflict, PlanRefusal, PlanStatus, PlannedOperation,
    PredictedFinding, RefusalReason,
};
pub use error::{Error, Result, outcome};
pub use frontmatter::{
    Frontmatter, FrontmatterIssue, Implementation, KNOWN_KEYS, Risk, Status, parse_frontmatter,
    parse_frontmatter_with, split_frontmatter,
};
pub use impact::{Conflict, ConflictResolution, Impact, ImpactNature};
pub use intent::{Intent, IntentDeclaration};
pub use interface::{
    InterfaceReference, InterfaceReport, Outcome, PinnedSection, ReferenceResult, SectionOutcome,
    SectionResult, Summary, valid_corpus_name, valid_digest, valid_obtained_date,
};
pub use moves::{MoveDeclaration, MoveKind, MovePaths};
pub use obligation::{Obligation, ObligationKind, split_obligation_ref, valid_obligation_id};
pub use projection::{
    AdapterError, ArgumentMapping, EXCLUSION_REASONS, Exclusion, Invocation,
    TOOL_DESCRIPTION_SUFFIX, TOOL_PROJECTION_SCHEMA, TOOL_TRUST, Tool, ToolAnswer, ToolHints,
    ToolProjection,
};
pub use reference::{
    OwningEdge, REFERENCE_INDEX_REGIONS, REFERENCE_LIMITATION, REFERENCE_MAX_NOTES_BYTES,
    REFERENCE_MAX_PAGE_BYTES, REFERENCE_MAX_PAGES, REFERENCE_MAX_SIGNATURES, REFERENCE_REGIONS,
    REFERENCE_SPEC_PAGE_VERSION, ReferenceChanges, ReferenceCheck, ReferenceEvidence,
    ReferenceEvidenceInputs, ReferenceFinding, ReferenceFindingKind, ReferenceHeader,
    ReferenceIndex, ReferenceIndexRow, ReferenceInput, ReferenceLifecycle, ReferenceLimits,
    ReferenceModel, ReferenceOperation, ReferenceOwnership, ReferencePage, ReferenceRelation,
    ReferenceRequest, ReferenceSignature, ReferenceSpecs, ReferenceUnit, SelectAll, SelectKeyword,
    SignatureLanguage, SpecIds, UnitResolution,
};
pub use registry::{
    Build, BuildMeta, Registry, RegistrySpecShard, Severity, SpecRecord, ValidationReport,
    Violation,
};
pub use relocation::Relocation;
pub use repo_path::{RepoPath, is_device_name, repo_path_problem};
pub use schema::{
    AFFECTED_SCHEMA, BUILD_META_SCHEMA, CAPABILITY_CATALOG_SCHEMA, CONTEXT_PACKET_DELTA_SCHEMA,
    CONTEXT_PACKET_SCHEMA, EDIT_PLAN_SCHEMA, INDEX_INPUTS_SCHEMA, INDEX_PACKAGE_SHARD_SCHEMA,
    INDEX_SCHEMA, INDEX_SPEC_SHARD_SCHEMA, REFERENCE_PAGE_SCHEMA, REGISTRY_SCHEMA,
    REGISTRY_SPEC_SHARD_SCHEMA, TRACEABILITY_SCHEMA,
};
pub use snapshot::{
    AuthoritySnapshot, CommittedTree, FRAME_DIGEST, NON_UTF8_DIRECT_CLAIM, SnapshotCommitted,
    SnapshotCompileVerdict, SnapshotConfig, SnapshotCorpus, SnapshotExclusions,
    SnapshotGovernanceInputs, SnapshotOwnership, SnapshotResolutionVerdict, SnapshotSchemas,
    SnapshotSpec, SnapshotUnwitnessed, SnapshotVerdicts,
};
pub use traceability::{
    InterfaceRole, TRACEABILITY_SCHEMA_VERSION, TraceDeclaration, TraceRelation, TraceRelationKind,
    TraceState, TraceTarget, TraceabilityReport, TraceabilityRequest,
};
pub use unit::Unit;
pub use verdict::{Verdict, VerdictError, error_kind};
pub use verify::{SkippedBlocks, VerifyFailure, VerifyOutcome, VerifyPlan, VerifyReport};
pub use version::{
    BUILD_META_SCHEMA_VERSION, CAPABILITIES_SCHEMA_VERSION, CATALOG_SCHEMA_VERSION, CONFIG_VERSION,
    CONTEXT_PACKET_DELTA_SCHEMA_VERSION, CONTEXT_PACKET_SCHEMA_VERSION, DELTA_SCHEMA_VERSION,
    DOCUMENTATION_MANIFEST_SCHEMA_VERSION, EDIT_PLAN_SCHEMA_VERSION, INDEX_SCHEMA_VERSION,
    READ_SCHEMA_VERSION, REFERENCE_PAGE_SCHEMA_VERSION, REGISTRY_SCHEMA_VERSION,
    SNAPSHOT_SCHEMA_VERSION, SPEC_ATTESTATION_SCHEMA_VERSION, TOOL_PROJECTION_SCHEMA_VERSION,
    VERDICT_SCHEMA_VERSION, parse_semver,
};
