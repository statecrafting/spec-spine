---
id: "255-an-owner-record-names-its-edge"
title: "An owner record names its edge"
status: approved
kind: "tooling"
created: "2026-12-30"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  `index owner --json` says which edge makes a spec an owner only inside
  `claim`, a sentence for people. A gate that must tell `extends` from
  `establishes` reads the end of that sentence. Each record now carries `edge`,
  the edge's own name, and leaves it out when there is no name to give.
depends_on:
  - "048-the-ledger-answers-what-consumers-rebuild"
  - "254-each-read-document-has-its-own-version"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/owner_edge.rs" }
extends:
  # 3.1: the member, and 3.2: the reason of an inherited owner.
  - { spec: "004-codebase-index", unit: "crates/spec-spine-core/src/index.rs", nature: additive }
  # The gate's own successor walk, shared inside the crate.
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-core/src/couple.rs", nature: additive }
  # 3.3: the document's version, the shared one, and the recorded shape.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-core/src/read.rs", nature: additive }
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/src/version.rs", nature: additive }
  - { spec: "254-each-read-document-has-its-own-version", unit: "crates/spec-spine-core/tests/document_versions.rs", nature: additive }
  - { spec: "254-each-read-document-has-its-own-version", unit: "crates/spec-spine-core/tests/fixtures/read-documents/", nature: additive }
  # The version's history, and the command reference.
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/schema-versioning.md", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "docs/cli-reference.md", nature: additive }
  # The pins of the shared version.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-core/tests/read.rs", nature: additive }
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/tests/dtos.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-core/tests/scope.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-cli/tests/scope.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-core/tests/content.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-cli/tests/content.rs", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "crates/spec-spine-core/tests/fixtures/traceability/", nature: additive }
---

# 255: An owner record names its edge

## 1. Purpose

`index owner --json` answers with one record for each claim:

```json
{ "claim": "src/lint.rs (extends)", "kind": "unit", "specId": "036-declared-state-dir" }
```

`kind` says how the claim is made: a unit, a package's floor, a `// Spec:` header, or
inherited. It does not say which edge. That stands only in `claim`, which spec 048 wrote
for a person to read.

A consumer needs the edge. The Statecraft gate refuses a change to a path that a draft
`establishes`, and lets one through that a draft only `extends`, unless the change edits
that draft. It reads the word at the end of `claim`, so a rewording here would change
what it admits. Its owner decided on 2026-12-13 to ask for a typed member
(statecraft-cli spec 158, section 5), and the gate already reads one when it is present.

## 2. Territory

- **`crates/spec-spine-cli/tests/owner_edge.rs`** (new): the tests.

The change also touches the owner query in the core index module, the recorded shape and
version of spec 254, the pins of the shared version, and the documentation. Each is an
`extends` edge above.

## 3. Behavior

### 3.1 The member

Each record of `index owner --json` gains `edge`:

| `kind` | `edge` |
|---|---|
| `unit` | the edge that carries the claim: `establishes`, `extends`, `refines`, `supersedes`, `amends`, `co_authority` or `constrains` |
| `floor` | `establishes` |
| `header` | `establishes` |
| `inherited`, by supersession | `supersedes` |
| `inherited`, by an amendment or an amendment record | `amends` |
| `inherited`, with no relation to name | absent |

- The words MUST be the front matter's own keys.
- `extends` MUST appear only on a record whose own claim is a direct `extends`. A spec
  that inherits a unit its predecessor extended is `supersedes`.
- When a spec has several claims on the path, each record MUST carry its own edge, as
  each has its own `claim` today.
- An absent `edge` means that the engine has no edge to name. A consumer MUST NOT read it
  as any particular one.

### 3.2 What does not change

`claim`, `kind`, `specId`, the set of owners, their order and the text form stay as they
are, except for the one `claim` that D-4 corrects. No verdict of `couple` or `index coverage` reads `edge`.

### 3.3 The version

It is a new member that changes the meaning of no other, so the `documentVersion` of
`index owner` takes a MINOR, and so does the shared `schemaVersion` (spec 254 3.3, spec
074 3.4). A later spec that adds a word to 3.1 says so and moves the version by 254 3.3.

## 4. Out of scope

- **`index overlap`.** Its claims already name their edge in `source` (spec 244).
- **The text form.** It shows `claim`.
- **What a consumer does with an edge.** That is its own rule.

## 5. Resolved decisions

**D-1 (2026-12-30): the real word, not only two.** The request named `establishes` and
`extends`. A `refines` claim is neither, and this corpus has three. Calling it
`establishes` would be false. The consumer that asked treats every word but those two as
one it cannot read, and refuses as it would for `establishes`, so its result does not
change.

**D-2 (2026-12-30): a floor and a header are `establishes`.** Neither is an edge in the
front matter. Both claim the file outright and add to no other spec, which is what
`establishes` says. The same consumer already reads a floor that way.

**D-3 (2026-12-30): absent, not a word for "unknown".** An owner with no relation to name
has no edge, and a word for that would look like one.

**D-4 (2026-12-30, build): an inherited owner gives the relation that made it one.** An
owner by amendment that also supersedes some other spec was reported as `supersedes` that
spec, though the superseded one claims nothing on the path. Copying that into `edge` would
give a consumer a false word. A successor is now one that takes over a claim on the path;
otherwise the amendment is named. `claim` says the same, so the two cannot disagree.

**2026-12-31: ratification.** Pull request #668 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the first command fails there. The
second asks the built engine about a file with a floor, an `establishes` and an `extends`.

```verify:cli
cargo test -p spec-spine-cli --test owner_edge --locked
sh -c 'target/release/spec-spine index owner crates/spec-spine-core/src/lint.rs --json | python3 -c "import json,sys; e={(o[\"kind\"],o.get(\"edge\")) for o in json.load(sys.stdin)[\"owners\"]}; assert {(\"floor\",\"establishes\"),(\"unit\",\"establishes\"),(\"unit\",\"extends\")} <= e, e"'
```
