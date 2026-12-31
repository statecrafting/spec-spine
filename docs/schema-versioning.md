# Schema versioning

> The registry and index schemas are **library-owned** and decoupled from any
> consumer's history. They start fresh at `0.1.0` (not OAP's `2.2.0` / `3.0.0`
> lines). This document is the policy: what is MINOR vs MAJOR, how loaders react,
> the pre-1.0 caveat, the `deny_unknown_fields` forward-compat consequence, and
> how adopters pin.

## The versioned artifacts

| Artifact | Field | Current | Owner |
|---|---|---|---|
| registry shards (`spec-registry/by-spec/<id>.json`) | `specVersion` | `1.11.0` | library |
| index shards (`codebase-index/by-spec/<id>.json`, `by-package/<slug>.json`, `inputs.json`) | `schemaVersion` | `1.3.0` | library |
| corpus attestation (`attestation/attestation.json`) | `schemaVersion` | `0.1.0` | library |
| per-spec attestation (`attestation/by-spec/<id>.json`) | `schemaVersion` | `0.1.0` | library |
| authority snapshot (`attestation/snapshot.json`, spec 070) | `schemaVersion` | `0.1.0` | library |
| verdict envelope (any `--json` verdict verb, and every `--json` read's failure) | `schemaVersion` | `1.2.0` | library |
| change-classification report (`delta --json`, spec 071) | `schemaVersion` | `0.3.0` | library |
| read documents (`--json` on the read verbs, and the facades behind them; spec 074) | `schemaVersion` | `0.16.0` | library |
| traceability report (`registry traceability --json`, `traceability_json`; spec 169) | `traceabilityVersion` | `1.0.0` | library (beside the read stamp) |
| capabilities document (`capabilities --json`, spec 170) | `schemaVersion` | `0.2.0` | library |
| capability catalog (the document's `catalog`, `capability_catalog_json()`, spec 162) | `schemaVersion` | `1.1.0` | library |
| context packet (`context packet --json`, `context_packet_json`, spec 159) | `schemaVersion` | `1.1.0` | library |
| context-packet delta (`context delta --json`, `context_packet_delta_json`, spec 164) | `schemaVersion` | `1.0.0` | library |
| edit plan (`edit-plan --json`, `edit_plan_json`, spec 165) | `schemaVersion` | `1.0.0` | library |
| reference model and check (`reference model --json`, `reference check --json`, spec 166) | `schemaVersion` | `2.0.0` | library |
| read-only tool projection (`capabilities --projection --json`, `tool_projection_json()`, spec 167) | `schemaVersion` | `1.0.0` | library |
| documentation manifest and freshness result (`documentation manifest validate\|freshness --json`, spec 160) | `schemaVersion` | `1.0.0` | library |
| `build-meta.json` | `schemaVersion` | `0.1.0` | library (non-deterministic; excluded from goldens) |
| `spec-spine.toml` | `config_version` (optional) | `0.1.0` | library |
| verifier fixture set (`fixtures/verifier/`, spec 103) | `schemaVersion` | `1.0.0` | library (test data, not emitted at runtime) |

Every row is a compile-time `const` in `spec-spine-types/src/version.rs`
(`attest.rs` for the corpus attestation), and the conformance test asserts the
emitted JSON validates against the embedded schema of that version, so a value
here that has gone stale is a documentation bug rather than a behavior one. The
list is the whole set: an artifact that carries a version and is absent from
this table is a gap in the table.

Since spec 022 both artifacts are **sharded** (one committed file per authority
unit; no monolithic `registry.json` / `index.json`). Each shard carries its
artifact's schema version; a reader gates the MAJOR per shard. The in-memory
aggregate DTOs (`Registry`, `CodebaseIndex`) are unchanged and carry the same
version.

MINOR history:

- capabilities `0.2.0` (spec 162): additive. The document gains `catalog`, the
  capability catalog; `version` and `verbs` are unchanged.
- capability catalog `1.0.0` (spec 162): the axis begins. A new vocabulary
  token or optional member is MINOR; removing or renaming one, or changing the
  digest construction, is MAJOR. Its schema is embedded as
  `capability-catalog.schema.json`.
- capability catalog `1.1.0` (spec 167 D-14): additive. A `cli` binding gains
  `selector`, the flags whose presence selects that operation among those
  sharing its argv (`verify.plan` is `verify --plan`). Every operation
  digest, and so the catalog digest, moves.
- read-only tool projection `1.0.0` (spec 167): the axis begins. A new
  optional member, or a tool projected because the catalog gained an
  operation, is MINOR; a change to the eligibility rule, the name rule, the
  argv mapping, the hints, an exclusion reason or an error code is MAJOR. Its
  schema is embedded as `tool-projection.schema.json`. The catalog's
  `compatibility` map gains the axis, so the catalog digest moves.

- `index.json` `0.2.0` (spec 011): additive `build.sliceHashes` -- per-slice
  content hashes for `index check --slice <name>`.
- `registry.json` `0.2.0` (spec 012): `extraFrontmatter` values under
  **declared** keys (`frontmatter.extra_known_keys`) widen from
  `string | string[]` + scalars to arbitrary JSON. Generic readers
  (`serde_json::Value`) are untouched; readers that assumed the narrow shape
  were depending on an undocumented restriction. Undeclared keys keep the
  narrow shape.
- `index.json` `0.3.0` (spec 016): additive `directory` / `crate` / `module`
  resolved-unit kinds. The payload is schema-permissive, so the bump is the
  version const alone; readers that handled only `file`/`section`/`symbol`
  see new `kind` values in `resolvedUnits[].unit`.
- `registry.json` `0.3.0` (spec 018): a `supersedes` item may be a structured
  object (`{ spec, scope, unit? }`) as well as a bare id. Full supersession
  still emits a bare string, so a full-only corpus is byte-identical; only a
  `partial` item emits an object. Readers that assumed `supersedes: string[]`
  must accept `string | object` entries.
- registry `1.4.0` (spec 106): additive `obligations` (a spec's declared
  requirements, invariants and verifications) and `sectionDigests` (every body
  section's anchor mapped to a SHA-256 over `<specPath>#<anchor>`, NUL, and the
  section's normalized lines). `sectionDigests` appears on **every** shard,
  because every spec has headings, so every shard's bytes change once; no
  `shardHash` moves, because it is over `spec.md`. (This table read `1.2.0`
  before this change; `1.3.0` was spec 082's `amendsVerification`.)
- registry `1.5.0` (spec 109): additive `impacts` and `conflicts` on a record,
  each entry's `obligation` normalized to its full qualified
  `<spec-id>#<obligation-id>` form. Absent on every existing spec (neither key
  existed before this spec), so only `specVersion` restamps and no
  `shardHash` moves.
- registry `1.6.0` (spec 110): additive `interfaceReferences` on a record, a
  spec's cross-corpus citations carried verbatim (`corpus`, `spec`, `digest`,
  `sections`?, `obtained`, `rationale`?). Absent on every existing spec, so only
  `specVersion` restamps and no `shardHash` moves. A binary predating it meets
  the member as a schema mismatch (exit 4, `kind: schema`; exit 3 before 0.26.0).
- registry `1.7.0` (spec 114): additive `intent` on a record, a spec's standing
  `goal` and `nonGoals` as authored. Read by no gate. Absent on every existing
  spec, so only `specVersion` restamps and no `shardHash` moves. A binary
  predating it meets the member as a schema mismatch (exit 4, `kind: schema`; exit 3 before 0.26.0).
- registry `1.8.0` (spec 111): additive `moves` on a record, a spec's declared
  relocation, split, merge or removal of a path it once owned
  (`from`, `to`, `kind`, `answered_by`?), `answered_by`'s spec half normalized
  to its full id. Absent on every existing spec, so only `specVersion`
  restamps and no `shardHash` moves. A binary predating it meets the member
  as a schema mismatch (exit 4, `kind: schema`; exit 3 before 0.26.0).
- index `1.2.0` (spec 141): the global inputs (`spec-spine.toml` and every
  `[index] extra_hashed_inputs` match) leave every shard's `shardHash` and are
  recorded one entry per file in a new committed sidecar,
  `codebase-index/inputs.json`, which `index check` compares byte for byte and
  the aggregate `contentHash` folds. Shard documents keep their shape; each
  `shardHash` value changes once, so adopters regenerate once. A governance
  edit then rewrites one file instead of every shard.
- registry `1.9.0` (spec 142): additive `relocates` on a record, a spec's
  declared section relocations from another spec (`spec`, `from`, `to`?),
  `spec` normalized to its full id. Absent on every existing spec, so only
  `specVersion` restamps and no `shardHash` moves.
- registry `1.10.0` (spec 169): additive `traceability` on a record, a spec's
  declared relations from an obligation to a typed target (`id`,
  `obligation`, `relation`, `target`, `withdrawn`?), every spec reference
  normalized to its full id. Absent on every existing spec, so only
  `specVersion` restamps and no `shardHash` moves.
- registry `1.11.0` (spec 207): additive `declaresAcceptance` on a record,
  `true` when the spec's own `## Verification` section holds at least one
  command by `verify`'s parse, omitted when false. An amended block is
  resolved at query time (`registry list --has-acceptance`), never compiled
  in. Unlike 1.4.0 to 1.10.0, the field is present on most existing specs, so
  their shard bytes change beside `specVersion`; no `shardHash` moves (it is
  over `spec.md`'s bytes). It moved with the 0.32.0 pin (spec 208), so a
  0.31.0 reader reports a 1.11.0 tree stale.
- delta report `0.2.0` (spec 142): additive. A twelfth class, `relocation`, for
  a `spec.md` body that only lost sections another spec proved it received
  unchanged, carried instead of `requirement` and not requiring prior policy;
  and `relocations`, one entry per declared relocation the change touches with
  `proven` and a `reason` when not. A consumer that treats the class set as
  closed must add `relocation`.
- delta report `0.3.0` (spec 219): additive. A thirteenth class, `fulfilled`,
  for a path added under a `file` or `directory` unit the merge base planned
  and for a `spec.md` whose only edge change is dropping `planned` from units
  the head resolves; each carried instead of `authority` and not requiring
  prior policy, with a `fulfilled` member naming `plannedBy` or `units`. A
  report over a change that fulfils nothing differs only in this version and a
  zero `counts` entry. A consumer that treats the class set as closed must add
  `fulfilled`.
- index `1.3.0` (spec 163): semantics-only, like `1.1.0`. The document shape
  is unchanged; the version records the resolver matrix that produced the
  bytes. Every index file restamps `schemaVersion` once; a unit that newly
  resolves gains locations, loses its warning and adds its backing file to
  its shard's `shardHash` inputs; a unit newly classified `unsupported` or
  `unknown` changes only its message. It moved with the 0.31.0 pin (spec 163
  D-9, spec 199), so a 0.30.0 reader reports a 1.3.0 tree stale.

MAJOR history:

- registry + index `1.0.0` (spec 022): **breaking on-disk shape.** The committed
  artifacts move from one monolithic file behind a global content-hash line to a
  per-unit shard tree (`by-spec/<id>.json`, `by-package/<slug>.json`), so two PRs
  touching different units write disjoint files and never conflict. The aggregate
  view (validation, orphans, untraced code, content hash) is recomputed from the
  shard set on read, never committed. The in-memory DTOs are unchanged; only the
  storage shape and the version line move. A 0.x reader rejects a 1.x shard
  (unknown MAJOR), so adopters re-run `compile` + `index` once on upgrade. The
  spec 011 `[index.slices]` hashes move to a small `codebase-index/slices.json`
  sidecar.
- verdict envelope `1.0.0` (spec 132): see "Verdict `1.0.0` (spec 132)" below.
- verdict envelope `1.1.0` (spec 152): see "Verdict `1.1.0` (spec 152)" below.
- verdict envelope `1.2.0` (spec 245): see "Verdict `1.2.0` (spec 245)" below.
- verifier fixture set `1.0.0` (spec 132, formerly `0.1.0` since spec 103):
  every case's recorded `expect.exit` moves to the five-code contract; a case
  whose payload fails to load (an unreadable, missing-`schemaVersion` or
  unsupported-MAJOR document, an unknown member, a duplicate key) now expects
  exit `4` rather than `3`, matching `Error::Schema`'s new exit code. A
  content or version mismatch that does load still expects exit `1`.

Each is a **compile-time `const`** in `spec-spine-types`
(`REGISTRY_SCHEMA_VERSION`, `INDEX_SCHEMA_VERSION`, `BUILD_META_SCHEMA_VERSION`,
`CONFIG_VERSION`, and the record axes `VERDICT_SCHEMA_VERSION`,
`DELTA_SCHEMA_VERSION`, `READ_SCHEMA_VERSION` and `SNAPSHOT_SCHEMA_VERSION`). The conformance test asserts that emitted JSON validates
against the *embedded* JSON Schema of that version, so a schema/version mismatch
fails the **build**, not at runtime. The schemas live inside
`spec-spine-types/schemas/` and are `include_str!`'d, which makes the published
crate self-contained and the version a true compile-time constant.

---

## MINOR vs MAJOR

The version line is SemVer over the *schema*, independent of the toolchain's own
crate version (though in practice they move together pre-1.0).

**MINOR bump = additive only.** Old readers keep working.

- a new **optional** field
- a new enum variant (e.g. a new edge type)
- a new unit kind (`crate` / `module` are reserved for exactly this)

**MAJOR bump = breaking.** Old readers must refuse.

- a removed or renamed field
- a retyped field
- changed semantics of an existing field

---

## How loaders react

`load_registry` / `load_index` (the overlay seam; see
[overlay-contract.md](overlay-contract.md)) enforce the policy at read time. They
**reject an unknown MAJOR**:

```text
parse the artifact's specVersion / schemaVersion
  → not semver?           → Error::Schema("… is not semver")
  → MAJOR ≠ our MAJOR?     → Error::Schema("… schema MAJOR N is unsupported (this build understands M.x)")
  → otherwise             → load (the build understands its own MAJOR line)
```

So a build understands **its own MAJOR line only**. A `0.x` build reads any `0.y`
artifact; it refuses a `1.x` artifact. A `1.x` build refuses a `0.x` or `2.x`
artifact. This is what lets an overlay pinned to a MAJOR trust the bytes it reads.

Within a MAJOR, MINOR differences are *not* rejected by the loader; new optional
fields a newer producer added are simply ignored by an older reader (standard
additive evolution). The exception is the pre-1.0 caveat below.

---

## Pre-1.0 caveat (`0.x`)

Under SemVer `0.x`, **MINOR may break.** While the library is `0.x`, a MINOR
schema bump (`0.1 → 0.2`) is permitted to make a breaking change; there is no
stable MAJOR yet to absorb it. Because every MAJOR is `0`, the loader's
MAJOR-equality check does **not** catch a `0.1`-vs-`0.2` break; the guard against
it is:

1. **Pin the toolchain version** (see below) so producer and reader move together.
2. **`deny_unknown_fields`** (next section) turns any field the older reader does
   not know into a hard error rather than a silent misread.

Once the library reaches `1.0.0`, MINOR becomes strictly additive and the
MAJOR-rejection rule is the full forward-compatibility story.

---

## `deny_unknown_fields` and forward compatibility

Which types refuse a member they do not know, as of spec 068:

| Refuses an unknown member | Does not |
|---|---|
| `Config` (every `spec-spine.toml` table) | the registry DTOs |
| the typed-edge items and `Unit` | the index DTOs |
| every attestation type (corpus and per-spec, and their nested types) | |
| `LedgerSeal` | |

The registry and index DTOs are the deliberate exception. Their loaders gate the
MAJOR per shard, and a committed shard is regenerated by the reader's own build
rather than handed between parties, so there is no second party whose unknown
member could go unverified. Whether they should refuse one anyway is a separate
question with a whole-tree restale as its cost (spec 068 4).

For the types that do refuse, it is a deliberate trade:

- **Upside:** a misspelled config knob, or a field from a newer schema an older
  binary does not understand, is a **loud error**, never a silently-ignored
  setting or a silent misread. This is the exact failure class that sank a
  reference repo (a stale config silently producing wrong output).
- **Consequence: an older pinned binary errors on a newer config/artifact.** If
  you upgrade your `spec-spine.toml` to use a knob added in a newer release, an
  older pinned `spec-spine` binary will reject it with a clear `config error`
  rather than ignoring the knob. **This is correct behavior under the pre-1.0
  pin model**: the error tells you to upgrade the binary, instead of letting a
  newer config quietly do nothing on an old binary. Upgrade the binary and the
  config together.

The same applies to artifacts: an older reader given a newer-schema artifact with
an unknown field fails loudly, which is the intended safety net.

**Store the bytes `attest` wrote.** `verify-attestation` decides on the bytes it
is given (spec 068 3.1): the seal is checked over SHA-256 of those bytes, and
`--recompute` compares them against the canonical serialization of what they
parsed to. That is the rule a consumer can check without trusting the verifier,
since the digest a record is referenced by is over the stored bytes. It also
means a re-serialized copy no longer verifies, even when every value survived
the round trip. Keep the file, byte for byte; do not pass an attestation through
a formatter, a JSON library that reorders keys, or a database column that
normalizes whitespace. A consumer holding only a parsed value can still verify
it through the facade by sending `attestationText` (spec 068 3.4).

---

## How adopters pin

Determinism + pinning is how an adopter gets reproducible governance:

- **crates.io:** pin the CLI version, `cargo install spec-spine-cli --version
  =X.Y.Z`, or commit a `Cargo.lock`/`--locked` in CI.
- **Prebuilt binary:** pin the release tag, `SPEC_SPINE_VERSION=vX.Y.Z
  install.sh` (see [adoption-guide.md](adoption-guide.md)).
- The binary **embeds** the schema version; every emitted artifact **carries** it
  (`specVersion` / `schemaVersion`). So a committed `registry.json` /
  `index.json` records exactly which schema produced it, and a mismatched binary
  is caught at load.

Keep the binary version and the committed artifacts in lockstep; bump them
together, and let the loader's MAJOR check (post-1.0) or the pin + `deny_unknown_fields`
(pre-1.0) catch any drift.

---

## Reserved-for-MINOR extension points (additive by construction)

These are already shaped so they slot in as a MINOR (additive) bump later,
without breaking readers:

- **`Unit` kinds `crate` and `module`**: the enum is additive; today's readers
  ignore a unit kind they do not recognize within the same MAJOR.
- **New edge types**: additive enum variant.
- **`provenance.uri_schemes`**: an open map, so new schemes are config, not a
  schema change at all.
- **`frontmatter.extra_known_keys` / `extra_frontmatter`**: overlay-specific
  fields ride through without a schema bump (see
  [overlay-contract.md](overlay-contract.md) §5).

## The read-document axis: spec 074

`READ_SCHEMA_VERSION` versions **the shape of an answer**: the JSON a read verb
emits with `--json` (`registry list`, `show`, `status-report`, `relationships`,
`plan`, their projection flags, and `index owner`, `coverage`, `diagnostics`,
`orphans`, `content select`, and `verify --affected-by --plan`), and what the
facades `query_json`, `coverage_json`, `orphans_json`, `selected_content_json`
and `affected_json` return. It does not version the artifacts those answers are
about, so it does not move when `REGISTRY_SCHEMA_VERSION` or
`INDEX_SCHEMA_VERSION` does. MINOR adds a member; MAJOR removes, renames or
changes the meaning of one.

Every read document is an object with sorted keys and a top-level
`schemaVersion`. `config show --json` is the one exception to the stamp: it
already carries `config_version` (spec 047) and gains no second version member.
A read is not a verdict, so it is not wrapped in the spec 034 envelope.

**Breaking in the release that ships spec 074**, for the CLI and the facades
alike:

| Document | Before | After |
|---|---|---|
| `registry list --json` / `query_json` `list` | `[ {...} ]` | `{ "items": [ {...} ], "schemaVersion" }` |
| `registry list --ids-only --json` / `query_json` `list` + `idsOnly` | `[ "id" ]` | `{ "items": [ "id" ], "schemaVersion" }` |
| `index diagnostics --json` | `[ {...} ]` | `{ "items": [ {...} ], "schemaVersion" }` |
| `registry plan --next --json` | `{ "id", "title" }` or `null` | `{ "next": { "id", "title" } \| null, "schemaVersion" }` |
| `orphans_json` (facade) | `[ "id" ]` | `{ "items": [ "id" ], "schemaVersion" }` |

Every other read document gains `schemaVersion` and keeps its members, now in
sorted order. That is additive when reading by key; a strict decoder that
rejects unknown members, or a consumer that hashes or golden-files the bytes,
sees a change. The text forms are unchanged.

**`0.2.0` (spec 102), additive.** Each `registry plan` ready entry gains
`status`, the spec's `status` as the registry records it:
`{ "id", "status", "title" }`, and so does `plan --next`'s `next` object,
which is a ready entry. `blocked` entries do not gain it. Ready-set
membership and order are unchanged; `status` is reported, never consulted. The
registry schema does not move, and no `shardHash` changes. Every read document
carries the new `schemaVersion`, because the axis is one constant (spec 074).

**`0.3.0` (spec 106), additive.** A new read document: the `obligation` answer
(`registry obligation <spec>#<id> --json`, `query_json` `op: "obligation"`),
`{ "spec", "specPath", "obligation", "sectionDigest", "schemaVersion" }`, and
`contentHash` from the CLI when the committed shard is present. No member of
an existing document moved.

**`0.4.0` (spec 107), additive.** A new read document: the resolved closure
(`registry closure --request <file> --json`, `closure_json`),
`{ "digest", "members", "rationale"?, "schemaVersion" }`. No member of an
existing document moved.

**`0.5.0` (spec 109), additive.** A new read document: the impact set
(`registry impacts [--target] [--declared-by] --json`, `query_json`
`op: "impacts"`), `{ "impacts": [...], "conflicts": [...], "schemaVersion" }`.
No member of an existing document moved. (This table's summary row above had
drifted to `0.2.0` since spec 102; corrected here alongside the axis's own
move, since spec 106's and 107's entries below were already accurate and only
the summary line had fallen behind.)

**`0.6.0` (spec 110), additive.** A new read document: the interface report
(`interface verify --json`, `interface_verify_json`), `{ "references": [...],
"summary": {...}, "schemaVersion" }`. No member of an existing document moved.

**`0.7.0` (spec 108), additive.** Two new read documents: the scope evaluation
(`scope evaluate --scope <file> --json`, `scope_json`), `{ "ownSpec",
"indexHash", "entries": [...], "findings": [...], "id"?, "schemaVersion" }`,
and the scope comparison (`scope compare <a> <b> --json`,
`scope_compare_json`), `{ "a", "b", "conflicts": [...], "schemaVersion" }`. No
member of an existing document moved.

**`0.8.0` (spec 111), additive.** A new read document, the move lookup
(`registry moves <path> --json`, `query_json` `op: "moves"`):
`{ "outcome": "unmapped" | "resolved" | "ambiguous" | "cycle", "path",
"hops"?, "terminals"?, "at"?, "candidates"?, "chain"?, "schemaVersion" }`, and
the flattened move list (`registry moves --json` with no path), `{ "items":
[ { "from", "to"?, "kind", "declaredBy", "answeredBy"? } ], "schemaVersion" }`.
No member of an existing document moved.

**`0.9.0` (spec 155), additive.** A new read document, the bounded
selected-content response (`content select --json`, `selected_content_json`):
snapshot identity, completeness, selected `items`, explicit `omissions`,
deduplication records, and optional continuation. No member of an existing
document moved.

**`0.10.0` (spec 158), additive.** A new read document, the
affected-acceptance selection (`verify --affected-by <base> [--head <rev>]
--plan --json`, `affected_json`): `{ "base", "head", "mergeBase",
"changedPaths", "corpusSize", "selectAll", "selectAllPaths", "selected": [ {
"id", "rule", "plan" } ], "schemaVersion" }`, with `rule` one of `select-all`,
`changed-spec`, `names-spec`, `names-path`, `names-test`. It has an embedded
schema, `affected.schema.json`, which the conformance test validates an
emitted document against. The `[acceptance] select_all_on` table is a new
optional `spec-spine.toml` key (an older binary rejects it, as it does any
unknown key); `config_version` does not move. No member of an existing
document moved.

**`0.11.0` (spec 169), additive.** A new read document, the traceability
report (`registry traceability [--declared-by] [--obligation] [--state]
--json`, `traceability_json`): `{ "relations": [ { "identity", "declaredBy",
"id", "obligation", "relation", "target", "targetIdentity", "withdrawn",
"state", "detail"? } ], "summary": { <state>: <count> }, "traceabilityVersion",
"schemaVersion" }`. `traceabilityVersion` is the document's own axis, starting
at `1.0.0`: a reader accepts any `1.x` and refuses another major, and an
unknown relation, target kind or state is a parse failure, never downcast, and
adding one moves `traceabilityVersion` MAJOR. No
member of an existing document moved.

**`0.12.0` (spec 163), additive.** The selected-content omission reason
gains `indeterminate-selector`, for a `symbol`, `module` or `test` id whose
scope the resolver cannot enumerate, and a `test` selector resolves a Rust
function bound to a bare `#[test]` instead of always answering
`unsupported-selector`. Each `unsupported` or `unknown` omission names its
reason token in `message`. A context packet records an indeterminate selector
as `unresolved`, and the traceability report as `unsupported`; neither axis
moves.
No member of an existing document moved.

**`0.13.0` (spec 219), additive.** A scope evaluation entry gains `planned`,
the specs whose live, planned `file` or `directory` unit overlaps the declared
path and has no location in the committed index, sorted and omitted when empty;
`owners` keeps its meaning. `S-001`, `S-002` and `S-003` read owners and
planners together. An evaluation over a corpus with no planned unit is
unchanged.

**`0.14.0` (spec 244), additive.** A new read document, the comparison of two
specs' territory (`index overlap --json`, `overlap_json`): `specs`, `overlaps`
and `notCompared`. Existing read documents are unchanged.

**`0.15.0` (spec 254), additive.** Every read document gains `documentVersion`,
its own version. This version keeps its rule: it moves when any read document
does.

**`0.16.0` (spec 255), additive.** A record of `index owner` gains `edge`, the
front matter's name for the edge behind the claim, and that document moves to
`1.1.0`. It is absent when there is no relation to name. No other document
moves.

## Each read document's own version: spec 254

A read document on the shared axis carries two versions at the top level:

- `documentVersion` moves only when that document changes. Decide on this one.
- `schemaVersion` moves when any read document changes, or when one is added.
  Decide on it only when `documentVersion` is absent, which is every release
  before the one that brought read schema `0.15.0`.

Refuse a `documentVersion` that is present and that you do not understand, a
value that is not a string included. A refusal under `--json` is a verdict
envelope and has no `documentVersion`.

| Read document | `documentVersion` |
|---|---|
| `registry list` | `1.0.0` |
| `registry list --ids-only` | `1.0.0` |
| `registry show` | `1.0.0` |
| `registry status-report` | `1.0.0` |
| `registry status-report --nonzero-only` | `1.0.0` |
| `registry relationships` | `1.0.0` |
| `registry plan` | `1.0.0` |
| `registry plan --next` | `1.0.0` |
| `registry obligation` | `1.0.0` |
| `registry closure` | `1.0.0` |
| `registry impacts` | `1.0.0` |
| `registry moves <path>` | `1.0.0` |
| `registry moves` | `1.0.0` |
| `registry traceability` | `1.0.0` |
| `index owner` | `1.1.0` |
| `index overlap` | `1.0.0` |
| `index coverage` | `1.0.0` |
| `index diagnostics` | `1.0.0` |
| `index orphans` | `1.0.0` |
| `interface verify` | `1.0.0` |
| `scope evaluate` | `1.0.0` |
| `scope compare` | `1.0.0` |
| `content select` | `1.0.0` |
| `verify --affected-by <base> --plan` | `1.0.0` |
| `orphans_json` | `1.0.0` |

`orphans_json` is a facade with no command: `index orphans` answers another
shape. `registry list --has-acceptance` is the `registry list` document. The
traceability report's `documentVersion` always equals its `traceabilityVersion`,
and moves by that axis's rule, under which a new kind or state is MAJOR.
A document with a version of its own and not the shared one (`config show`,
`capabilities`, the context packet and the others in the first table) has no
`documentVersion`.

| Change to a document | Moves |
|---|---|
| a new member, when every existing member keeps its meaning | MINOR |
| a new value in a member's closed list, for a case that had no value before | MINOR |
| a member removed or renamed, or its type changed | MAJOR |
| a changed meaning, a narrower one included, in an unchanged shape | MAJOR |
| a new value that takes over cases an existing value covered | MAJOR |

A document that embeds a registry or index record moves when that record does.
`crates/spec-spine-core/tests/document_versions.rs` compares each document's
members and their types with `tests/fixtures/read-documents/shapes.json`, and fails when
a shape moves without its version. It cannot see a changed meaning, a new value
in a closed list, or a member that becomes optional: the spec that makes such a
change names the document and its new version.

## The context-packet axis: spec 159

A context packet is a document with its own axis, not a read document: it
carries `schemaVersion` = `CONTEXT_PACKET_SCHEMA_VERSION`, starting at
`1.0.0`, and the read axis is never stamped over it. Its schema is embedded as
`CONTEXT_PACKET_SCHEMA` (`schemas/context-packet.schema.json`).

**`1.0.0` (spec 159).** The first packet document: producer identity, snapshot,
normalized request and `requestDigest`, the spec 107 closure and its digest,
ordered members carrying complete spec 155 items, omissions, warnings,
`completeness`, an opaque `continuation`, and `packetDigest`.

**`1.1.0` (spec 164 3.5, D-10).** Additive: each member gains `interface`,
`{ "kind", "digest" }`, the digest a dependent consumer pins. A `1.0.0` page
still reads back; a request naming `1.0.0` is still served.

The axis moves MINOR for an added optional member, and MAJOR for a removed or
reinterpreted member, ordering rule, digest input or enum value. PATCH changes
only descriptions or constraints and accepts and emits the same instances. A
request names the version it reads in `consumerSchemaVersion`; the producer
refuses another major or a minor above its own.

## The context-packet-delta axis: spec 164

A context-packet delta request, delta and fallback share one axis of their own,
`CONTEXT_PACKET_DELTA_SCHEMA_VERSION`, starting at `1.0.0`, distinct from spec
071's `DELTA_SCHEMA_VERSION`. Their schema is embedded as
`CONTEXT_PACKET_DELTA_SCHEMA` (`schemas/context-packet-delta.schema.json`): the
root validates a delta or a fallback, and `$defs/request` is the request.

**`1.0.0` (spec 164).** The first delta (producer, predecessor and target
snapshots and page digests, the reused-or-carried closure, per-page layouts,
change entries in six closed kinds, counts, invalidation candidates,
`deltaDigest`) and fallback (reason, request digest, predecessor page digests,
target snapshot, candidates, `deltaDigest`).

Additive optional members are MINOR. Removing or reinterpreting a member,
change kind, basis, fallback reason, ordering rule or digest input is MAJOR.

## The edit-plan axis: spec 165

An edit plan carries `schemaVersion` = `EDIT_PLAN_SCHEMA_VERSION`, starting at
`1.0.0`. Its schema is embedded as `EDIT_PLAN_SCHEMA`
(`schemas/edit-plan.schema.json`): the root validates a plan, and
`$defs/request` is the request.

**`1.0.0` (spec 165).** The first plan: status, snapshot, subject, request
digest, the greatest authority effect, operations in canonical order,
refusals, conflicts, file previews, predicted findings, the derived trees it
would stale, and `planDigest`.

Additive optional members move MINOR. A new operation, effect or refusal
reason, or any change to ordering, digest input or overlap rules, moves
MAJOR.

## The reference-page axis: spec 166

The reference model (`reference model --json`) and check document
(`reference check --json`) carry `schemaVersion` =
`REFERENCE_PAGE_SCHEMA_VERSION`, starting at `1.0.0`. Their schema is embedded
as `REFERENCE_PAGE_SCHEMA` (`schemas/reference-page.schema.json`), whose
`$defs/page` is one page model and `$defs/request` the export request.

**`1.0.0` (spec 166).** The first page model, with its twelve regions, and
the first check result, with its five finding kinds.

**`1.1.0` (spec 227).** Additive: a request may name an `index` page, and the
model document then carries `index`. A spec page's own model and `header`
region state `REFERENCE_SPEC_PAGE_VERSION`, which stays `1.0.0`: the page did
not change, so no committed page's bytes do. A `1.0.0` request is served
unchanged.

**`2.0.0` (spec 230).** A spec page opens with its number and title, shows
ownership units in words, and links its spec, its resolved paths and the
related specs in the same export. Its model gains `linkedSpecs`. Regions and
their order do not change, so authored notes carry forward. To move: set
`schemaVersion` to `2.0.0` in the request, then run `reference generate` once.

The Markdown template is part of this axis: a new optional model field moves
MINOR; any change to region ids or order, heading text, escaping, delimiters
or ordering rules moves MAJOR, because it changes committed page bytes.

## The documentation-manifest axis: spec 160

A documentation manifest and its freshness result share one axis of their own:
both carry `schemaVersion` = `DOCUMENTATION_MANIFEST_SCHEMA_VERSION`, starting
at `1.0.0`. Their schema is embedded as `DOCUMENTATION_MANIFEST_SCHEMA`
(`schemas/documentation-manifest.schema.json`), whose `$defs/manifest` and
`$defs/freshness` are the two documents.

**`1.0.0` (spec 160).** The first manifest (packet page set, local, interface
and external inputs, generator identity, outputs with regions and examples,
omissions, `manifestDigest`) and freshness result (both snapshots,
`repositoryTreeChanged`, `status`, ordered findings, `freshnessDigest`).

Adding an optional member moves MINOR. Removing or reinterpreting a member,
ordering rule, limit, digest input, status or enum value moves MAJOR. PATCH is
reserved for description changes that alter no accepted or emitted instance.
A manifest whose major differs, or whose minor is above the binary's, is a
usage error. No existing document moved.

## Migration note: spec 034, the verdict envelope

**If you regex a field out of a verdict verb's stdout, stop, and parse the
`--json` envelope instead.**

The case that broke: `spec-spine attest` printed its `attestationHash` in a
prose line, and claude-observatory matched that line with a regular expression
at two call sites. Prose is a rendering. It is allowed to change wording, and it
did. The envelope is the contract.

```sh
# Don't
spec-spine attest | grep -o 'attestationHash: .*' | cut -d' ' -f2

# Do
spec-spine attest --json | jq -r '.report.attestationHash'
```

Every verb that renders a verdict takes `--json`: `check`, `compile --check`,
`compile --spec`, `index check`, `lint`, `couple`, `delta`, `attest`,
`verify-attestation`, `verify`. Each writes one envelope with
`schemaVersion`, `tool`, `verb`, `outcome`, `exitCode`, `summary`, and either
`report` or `error` (before spec 132, the header carried `ok` instead of
`outcome`/`summary`, and had no `tool` member).

**Verdict `0.5.0` (spec 100).** `couple`'s report gained a `deletions` block
naming, for each deleted path examined, which snapshot resolved its owners
(`merge-base`, `head-commit` or `head-tree`) and whether the path was absent
from it. Additive in the strict sense this policy requires: the block is
**omitted when empty**, so every input that produced a verdict before spec 100
still produces the same payload bytes, and a consumer that does not read it is
unaffected.

**Verdict `0.6.0` (spec 113).** `couple`'s report gained `waivers`, one entry
per declared waiver in declaration order (its `id`, `reason`, `scoped` and
`paths`, each declared lifecycle check as `satisfied`, `failed` or
`not-evaluated`, whether it was `effective`, and the violations it `clears`),
and `unattachedWaiverLines`. Both are omitted when empty, so a run that
declares no waiver produces the same payload bytes. A run with a waiver
decides exactly as before unless the waiver declares a lifecycle line, and
`waiver` still means "this run was waived". A consumer that reads `waiver`
alone keeps working; one that wants to know what a waiver excused reads
`waivers[].clears`.

**Verdict `1.0.0` (spec 132), MAJOR.** The header is fixed as the family
contract shared with the Statecraft CLI: it gains `tool` (always
`"spec-spine"`), `outcome` (one of `ok`, `finding`, `refused`, `usage`,
`failed`, derived from `exitCode` and never passed separately) and `summary`
(one line of human text, no stability promise), and loses `ok`. `exitCode`
itself takes the five-code contract: staleness moves from `2` to `1`, a
config or containment refusal that was `3` moves to `2`, and an I/O,
tool-produced-artifact-schema or internal failure that was `3` moves to `4`.
`error.kind` becomes the closed set `validation`, `stale`, `not-found`,
`drift`, `refused`, `config`, `io`, `schema`, `usage`, `internal`: `parse` is
gone (authored content that does not parse now reports `validation`, since
it is a finding about the corpus like any other), and `refused`, `usage`,
`internal` and `drift` are new. A reader gates on the MAJOR: a `0.x` verdict
reader must refuse a `1.x` envelope.

**Verdict `1.2.0` (spec 245), MINOR.** The report of `verify --json` gains
`acceptanceFrom`, the full id of the spec whose `## Verification` block ran. It is
omitted when the spec ran its own. In every envelope `summary` is now one line:
when an error message has several, it is the first, and `error.message` keeps them
all.

**Verdict `1.1.0` (spec 152), MINOR.** Three changes, none of which moves an
exit code or an `outcome`:

- The index half of `check --json` (`report.index`), the `index check --json`
  report, and the `check_freshness_json` facade answer drift alone. `fresh` is
  `true` exactly when no committed shard differs from the recompute, and
  `expected`/`actual` name drifted shards only, never a
  `blocking-diagnostics <shard>` line. Each unresolved claim moves to a new
  member, `unresolvedClaims`, one violation each (`code`, `severity`,
  `message`, `path`) in the words and order the other verbs' validation refusal
  uses (spec 145). It is omitted when there is none, so a report on a corpus
  without one is byte-identical to `1.0.0`'s.
- Every read that takes `--json` (`registry`, `index orphans`, `index
  diagnostics`, `index owner`, `index coverage`, `config show`, `interface
  verify`, `scope evaluate`, `scope compare`) answers a failure with this
  envelope on stdout, `verb` naming the read in dotted form (`index.coverage`,
  `registry.show`, ...), and nothing on stderr. Before, stdout was empty and
  the failure was prose on stderr. A successful read still writes its bare read
  document, not an envelope.
- New `verb` tokens for those reads, which is the additive case.

**Who this breaks.** A consumer that gated on `report.index.fresh` alone and
ignored `exitCode` read an unresolved claim as "not fresh" under `1.0.0`; under
`1.1.0` it reads `fresh: true` for the same corpus while the process still
exits `1` with `outcome: finding`. That consumer was already wrong before this
change: `fresh: false` said "regenerate", and regenerating never clears an
unresolved claim, so it looped. Under both versions the decision is `exitCode`
or `outcome`; `fresh` answers only whether regenerating would change a shard,
and `unresolvedClaims` says what does not resolve.

**The guarantee that makes migrating safe:** `--json` changes what is written
and never what is decided. Every exit code is identical with and without it. A
consumer switching to the envelope is changing its parsing, not its control
flow, so the migration can be done one call site at a time with no behavioral
risk.

## Pinning the binary: `[meta] required_version`

The schema versions above tell a **loader** what it can read. They say nothing
about which **binary** should be reading it, and a repository is otherwise
governed by whichever `spec-spine` happens to be on the path. Spec 055 adds
`[meta] required_version` for that: a semver requirement the CLI checks before
doing any work, refusing (`Error::Refused`, exit `2`; exit `3` before spec 132)
and naming the requirement, the running version, and where the pin lives.
Under `--json` the refusal is an envelope like any other (`outcome: "refused"`,
`error.kind: "refused"`), rather than the prose line it was before spec 132.

Cargo's conventions: a bare `"0.15.0"` is a caret range, `"=0.15.0"` is exact,
`">=0.15, <0.16"` is a range, `"*"` constrains nothing. `--version` and
`--help` are exempt, because they are how an operator finds out what they are
running and what to do about it. (There is no `init` verb since spec 092; an
earlier revision of this pin also exempted it.)

**A binary older than the pin refuses too, for the wrong reason.** Every
`Config` table carries `deny_unknown_fields`, so a binary released before spec
055 rejects the whole `[meta]` table as an unknown field:

```
spec-spine: config error: TOML parse error at line 1, column 2
unknown field `meta`, expected one of `manifest`, `domains`, ...
```

That is worth knowing rather than discovering. It is the property that makes the
pin usable at all: an adopter adding the key today is protected from every older
binary immediately, not only from future ones. The message is poor, naming a
parse error rather than a version mismatch, and it cannot be improved, because
the binary producing it was built before the key existed. **If you see "unknown
field `meta`", your binary is out of date; it is not a corrupt config.**

The two axes stay separate. `required_version` constrains the binary; a
repository can pin a binary without pinning a schema (the ordinary case), or
find its shards rejected by a binary that satisfies its pin, which is the pin
being too loose and the loader being right to refuse.
