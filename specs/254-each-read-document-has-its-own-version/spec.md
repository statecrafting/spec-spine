---
id: "254-each-read-document-has-its-own-version"
title: "Each read document has its own version"
status: approved
kind: "tooling"
created: "2026-12-30"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  Every read document carries one shared `schemaVersion`, so a new document
  moves the version of all the others. A consumer that lists the versions it
  reads then refuses an answer that did not change. Each document now also
  carries `documentVersion`, which moves only when that document does.
  `schemaVersion` stays as it is.
depends_on:
  - "074-a-governed-read-names-its-version"
  - "158-the-affected-selection-is-a-governed-read"
  - "169-declared-obligation-traceability"
establishes:
  - { kind: file, path: "crates/spec-spine-core/tests/document_versions.rs" }
  - { kind: directory, path: "crates/spec-spine-core/tests/fixtures/read-documents/" }
extends:
  # 3.1, 3.4: the member, and the list of documents.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-core/src/read.rs", nature: additive }
  # The shared version takes a MINOR.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/src/version.rs", nature: additive }
  # 3.2: each caller names its document.
  - { spec: "001-compile-registry", unit: "crates/spec-spine-core/src/lib.rs", nature: additive }
  - { spec: "158-the-affected-selection-is-a-governed-read", unit: "crates/spec-spine-core/src/affected.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-core/src/content.rs", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "crates/spec-spine-core/src/traceability.rs", nature: additive }
  - { spec: "002-registry-query", unit: "crates/spec-spine-cli/src/cmd_registry.rs", nature: additive }
  - { spec: "004-codebase-index", unit: "crates/spec-spine-cli/src/cmd_index.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-cli/src/cmd_scope.rs", nature: additive }
  - { spec: "110-an-interface-reference-is-digest-pinned", unit: "crates/spec-spine-cli/src/cmd_interface.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-cli/src/cmd_content.rs", nature: additive }
  # The two documents with an embedded schema.
  - { spec: "158-the-affected-selection-is-a-governed-read", unit: "crates/spec-spine-types/schemas/affected.schema.json", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "crates/spec-spine-types/schemas/traceability.schema.json", nature: additive }
  # 3.6: the rule, the table and the reader's choice.
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/schema-versioning.md", nature: additive }
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/api.md", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "docs/traceability.md", nature: additive }
  # 3.4: each command.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-cli/tests/cli.rs", nature: additive }
  # The version pins, the callers in tests, and the answers compared whole.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-core/tests/read.rs", nature: additive }
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/tests/dtos.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-core/tests/scope.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-cli/tests/scope.rs", nature: additive }
  - { spec: "110-an-interface-reference-is-digest-pinned", unit: "crates/spec-spine-core/tests/interface.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-core/tests/content.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-cli/tests/content.rs", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "crates/spec-spine-core/tests/traceability.rs", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "crates/spec-spine-core/tests/fixtures/traceability/", nature: additive }
  - { spec: "244-two-specs-can-be-compared-by-territory", unit: "crates/spec-spine-cli/tests/overlap.rs", nature: additive }
amends:
  # 3.1: a second version member, beside the shared one. 3.3: when it moves.
  - "074-a-governed-read-names-its-version"
---

# 254: Each read document has its own version

## 1. Purpose

Spec 074 gave every read document one version, `READ_SCHEMA_VERSION`. It rejected a
version for each verb because those would "always move together" (074 3.4, D-2).

They do not. The shared version has moved seven times since `0.7.0`, and
`docs/schema-versioning.md` gives the cause each time:

| Version | What changed |
|---|---|
| `0.8.0`, `0.9.0`, `0.10.0`, `0.11.0`, `0.14.0` | a new document; no existing one |
| `0.12.0` | the selected-content response |
| `0.13.0` | the scope evaluation |

So a consumer of `scope evaluate` had one change to read and saw seven. statecraft-cli
lists the versions it reads and refuses the rest, which is what 074 1.2 wants of a
consumer. Its releases up to 0.6.1 stop at `0.13`. When 0.35.0 added `index overlap`,
a command they do not call, the version became `0.14.0` and they refused every scope
answer, though that document had not changed.

Accepting every later MINOR is not the remedy. A consumer that acts on `owners` would
accept a later document in which a new member narrows what `owners` means.

## 2. Territory

- **`crates/spec-spine-core/tests/document_versions.rs`** (new): the tests of 3.4.
- **`crates/spec-spine-core/tests/fixtures/read-documents/shapes.json`** (new): each document's
  recorded shape and version.

The change also touches files that other specs own: the emitter and its callers, the
version module, two embedded schemas, the tests that pin the shared version or compare a
whole answer, and three documents. Each is an `extends` edge above.

## 3. Behavior

### 3.1 The member

Every read document that carries the shared `schemaVersion` MUST also carry
`documentVersion`, a string `MAJOR.MINOR.PATCH`, at the top level:

```json
{
  "documentVersion": "1.0.0",
  "entries": [],
  "findings": [],
  "indexHash": "...",
  "ownSpec": "...",
  "schemaVersion": "0.15.0"
}
```

`schemaVersion` MUST keep its name, its place and its rule (074 3.4). Released consumers
read it. Adding this member is an additive change to every document, so the shared
version moves to `0.15.0`.

074 3.7 says that a document with two version members needs a rule about which one wins.
The rule: a consumer that knows `documentVersion` decides on it alone when it is present,
and on `schemaVersion` when it is absent, as in every release before this one. A
`documentVersion` that is present and not understood, a value that is not a string
included, is a refusal and not an absence.

A refusal under `--json` is a verdict envelope (spec 034) and MUST NOT carry the member.

### 3.2 The documents

Each of these starts at `1.0.0`, which names the shape 0.35.0 emits plus this member:

| Verb | Documents |
|---|---|
| `registry list` | the records; `--ids-only` |
| `registry show` | one |
| `registry status-report` | the report; `--nonzero-only` |
| `registry relationships` | one |
| `registry plan` | the plan; `--next` |
| `registry obligation` | one |
| `registry closure` | one |
| `registry impacts` | one |
| `registry moves` | the lookup; the list |
| `registry traceability` | one |
| `index owner`, `index overlap`, `index coverage`, `index diagnostics`, `index orphans` | one each |
| `interface verify` | one |
| `scope evaluate`, `scope compare` | one each |
| `content select` | one |
| `verify --affected-by <base> --plan` | one |

That is 24 documents. `orphans_json` answers a different shape from `index orphans`
(074 D-8) and is the twenty-fifth. Every other facade answers the document of its verb,
version included.

`registry traceability` already has `traceabilityVersion` (spec 169). It keeps it, and its
`documentVersion` MUST have the same value, from the same constant. When it moves is spec
169's rule, which is stricter than 3.3 in one row: a new relation kind, target kind or
state is MAJOR there.

A document that carries a version of its own and not the shared one gains nothing:
`config show`, `capabilities`, the context packet and its delta, the edit plan, the
documentation manifest and the reference documents. Nor does a verdict envelope, or the
`delta` report inside one.

### 3.3 When it moves

It MUST move when that document's shape or meaning changes, and MUST NOT move for any
other reason. A new document starts at `1.0.0` and moves no other.

| Change | Moves |
|---|---|
| a new member, when every existing member keeps its meaning | MINOR |
| a new value in a member's closed list, for a case that had no value before | MINOR |
| a member removed or renamed, or its type changed | MAJOR |
| a changed meaning, which includes a narrower one, in an unchanged shape | MAJOR |
| a new value that takes over cases an existing value covered | MAJOR |

A document that embeds a registry record or an index record changes when that record
does, so it moves with it. The shared version does not (074 3.4).

The spec that changes a document MUST say which document, which row above applies, and
the new version.

### 3.4 What holds the rule

- **No document can be left out.** A caller names the document it emits, from a closed
  list, and the list gives each one its version. A document with no version does not
  compile.
- **A shape cannot move alone.** A test emits every document from a value in which every
  optional member is present, and compares the members and their JSON types, at every
  depth, with the recorded shape. It fails when the shape differs and the version does
  not, when the version differs and the shape record was not updated, and when a
  document has no record. The values are built without defaults, so a member added to a
  type does not compile until the test names it.
  A new shape is recorded only together with a new version.
- **The verbs emit it.** A test runs each verb and flag in 3.2, asserts its
  `documentVersion`, and checks that the answer holds no member the recorded shape lacks.
  Some members, such as `contentHash`, are added by the command and not by the library,
  so only this test sees them.

### 3.5 What nothing holds

No test can see a changed meaning in an unchanged shape. The recorded shape also does not
hold the values of a closed list, or whether a member is always present. Those changes
rest on the spec that makes them and on its review.

It does not help a consumer that reads only `schemaVersion`. One that lists its values
refuses `0.15.0` as it refused `0.14.0`, until it reads the new member.

### 3.6 What is said about it

`docs/schema-versioning.md` MUST gain the rule of 3.3 and a table of the documents and
their versions, and a test MUST hold that table to the constants. `docs/api.md` MUST tell
a consumer which member to decide on. The release notes MUST name the member, the shared
version's move, and the Rust change of D-3.

## 4. Out of scope

- **Freezing or removing `schemaVersion`.** Consumers read it.
- **The versions in the `capabilities` document.** It reports the shared read version for
  each verb. Reporting each document's own is a change to that document, for a consumer
  that asks for it.
- **The `schemaVersion` inside each selected-content item** (spec 155). It is part of the
  item and not of the document.
- **A JSON Schema for each read document** (074 section 4).
- **The verdict envelope.** It is one document with one version.

## 5. Resolved decisions

**D-1 (2026-12-30): a new member, not a new meaning for `schemaVersion`.** Released
consumers list the values of `schemaVersion` they accept. Changing it to a per-document
value would break each of them once more, and would leave no way to tell which rule a
value follows.

**D-2 (2026-12-30): `1.0.0`, not `0.x`.** These shapes are released and read. A `0.x`
version would also leave open whether a MINOR can break, which is what 3.3 settles.

**D-3 (2026-12-30): the caller names the document.** The library's `Versioning::Stamp`
gains the document as its argument, as 074 3.2 wants: the mode is told, never inferred.
A Rust caller of `read_document` must name one, which is a source break in that function
and in no JSON facade.

**D-4 (2026-12-30): every document at once.** One function writes them all. Giving the
member to `scope evaluate` alone would need a rule for which documents have it.

**D-5 (2026-12-30): an exact list stays a consumer's choice.** statecraft-cli will accept
`1.0` only and read each later MINOR before it lists it. 3.3 permits a consumer to accept
any `1.x` and does not require it.

**D-6 (2026-12-30, build): the recorded shape names members and types only.** The draft did
not say what the record leaves out. Section 3.5 now does. Recording each closed list
would copy every vocabulary into a second place, and it is the spec that must say whether
a new value takes over an old one's cases.

**D-7 (2026-12-30, build): the two embedded schemas require the member.** They describe
what this build writes, as they do for `schemaVersion`. A document that an earlier
release wrote does not validate against them; it validates against that release's own.

**2026-12-30: ratification.** Pull request #665 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the first command fails there. The
next two suites hold the emitter and each verb's document.

```verify:cli
cargo test -p spec-spine-core --test document_versions --locked
cargo test -p spec-spine-core --test read --locked
cargo test -p spec-spine-cli --test cli --locked
sh -c 'target/release/spec-spine index owner Cargo.toml --json | python3 -c "import json,sys; d=json.load(sys.stdin); assert d[\"documentVersion\"].split(\".\")[0].isdigit(); assert d[\"schemaVersion\"]"'
grep -qF 'documentVersion' docs/schema-versioning.md
```
