---
id: "244-two-specs-can-be-compared-by-territory"
title: "Two specs can be compared by territory"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  `registry plan` reports overlapping territory between ready specs, and calls
  the answer a lower bound because it leaves out blocked specs and never
  compares a symbol with a file. A person deciding which of two specs lands
  first reads both front matters by hand. `index overlap <A> <B>` compares any
  two specs through the resolved index, names every shared unit, and names
  every claim it could not compare. It is a read and refuses nothing.
depends_on:
  - "031-references-non-owning-paths"
  - "048-the-ledger-answers-what-consumers-rebuild"
  - "072-two-ready-specs-can-collide"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/overlap.rs" }
extends:
  # The query, beside `owner`.
  - { spec: "004-codebase-index", unit: "crates/spec-spine-core/src/index.rs", nature: additive }
  # The subcommand and its text form.
  - { spec: "004-codebase-index", unit: "crates/spec-spine-cli/src/cmd_index.rs", nature: additive }
  # 072's unit helpers, shared.
  - { spec: "002-registry-query", unit: "crates/spec-spine-core/src/query.rs", nature: additive }
  # The facade.
  - { spec: "001-compile-registry", unit: "crates/spec-spine-core/src/lib.rs", nature: additive }
  # The catalog entry.
  - { spec: "162-capability-catalog", unit: "crates/spec-spine-core/src/capability.rs", nature: additive }
  # Its output axis.
  - { spec: "170-a-consumer-is-served-answers-not-access", unit: "crates/spec-spine-cli/src/cmd_capabilities.rs", nature: additive }
  # The read axis takes a MINOR.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/src/version.rs", nature: additive }
  # Its history.
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/schema-versioning.md", nature: additive }
  # The command reference.
  - { spec: "155-selected-content-accessor", unit: "docs/cli-reference.md", nature: additive }
  # The version pins.
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-core/tests/read.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-core/tests/scope.rs", nature: additive }
  - { spec: "108-a-work-scope-is-declared", unit: "crates/spec-spine-cli/tests/scope.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-core/tests/content.rs", nature: additive }
  - { spec: "155-selected-content-accessor", unit: "crates/spec-spine-cli/tests/content.rs", nature: additive }
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/tests/dtos.rs", nature: additive }
  - { spec: "169-declared-obligation-traceability", unit: "crates/spec-spine-core/tests/fixtures/traceability/", nature: additive }
  # The verb joins two censuses.
  - { spec: "152-a-refusal-says-what-it-is-in-every-form", unit: "crates/spec-spine-cli/tests/refusal_envelopes.rs", nature: additive }
  - { spec: "094-one-gate-and-the-boundaries-it-holds", unit: "crates/spec-spine-core/tests/gate.rs", nature: additive }
  # The verb's name in a failure envelope.
  - { spec: "034-machine-readable-verdicts", unit: "crates/spec-spine-types/src/verdict.rs", nature: additive }
  - { spec: "001-compile-registry", unit: "crates/spec-spine-cli/src/main.rs", nature: additive }
  # The catalog's inventories.
  - { spec: "162-capability-catalog", unit: "crates/spec-spine-cli/tests/capability_catalog.rs", nature: additive }
  - { spec: "167-read-only-tool-projection", unit: "crates/spec-spine-core/tests/projection.rs", nature: additive }
---

# 244: Two specs can be compared by territory

## 1. Purpose

A session working in rahi asked on 2026-12-25 whether two of its specs touch
the same code, to decide which lands first. `registry plan` answered with one
pair and this heading:

```
overlapping territory (1 pair(s), a lower bound on what the corpus declares; an absent pair is not a safety verdict):
```

It could use the pair that was listed. It could not use the absence of any
other, so it read the front matter of both specs by hand.

Spec 072 chose that wording on purpose, for three reasons. Two are limits of
`plan` and not of the question:

- `plan` compares only ready specs. A blocked spec is never compared.
- `plan` does not read the index, so it cannot tell whether a symbol lies in a
  file. 072 3.2 leaves such a pair out.
- Two specs with separate territory can still share a lockfile, a generated file
  or an API. No declaration records that.

The third stands. The first two can be answered exactly by a read that names two
specs and uses the committed index, which already records where symbols and
sections resolve.

## 2. Territory

- **`crates/spec-spine-cli/tests/overlap.rs`** (new): the tests.

In files other specs own: the query beside `owner` in the core index module, the
subcommand in `cmd_index.rs`, its entry in the capability catalog, the read
schema's version and history with the tests that pin it, and the command
reference. A merged draft that claims shared files can hold up other changes to
them, so those edges came with the build.

## 3. Behavior

### 3.1 The command

```
spec-spine index overlap <SPEC> <SPEC> [--json]
```

- Each argument is a spec id, short or full, under the rule every verb shares
  (spec 067).
- The two specs MAY have any `status` and any `implementation`.
- Naming one spec twice MUST be refused as usage, exit `3`. An id that names no
  spec exits `1`.
- It reads the committed registry and index, writes nothing, and MUST refuse a
  stale tree with exit `1`.
- With both specs found and a fresh ledger it MUST exit `0`, whatever it finds.
  An overlap is an answer and not a finding.

### 3.2 What is compared

The owned units of each spec, over the edges 072 3.1 lists. A `planned` unit
counts, and so does a file claimed by a `// Spec:` header. `references` MUST NOT
contribute, and neither does a package manifest's floor.

Each unit is compared by where the committed index resolves it:

| Claim | Compared as |
|---|---|
| file | its path |
| directory, or a file path ending in `/` | every path below it |
| section, symbol | its file, and its lines where the index records them |
| crate, module | the paths the index resolves it to |

Two claims overlap when their paths intersect. When both have lines in the same
file and the lines do not intersect, the result MUST say `same-file`. In every
other case it MUST say `same-territory`.

### 3.3 What it answers

For each overlapping pair of claims: the claim each spec makes, as that spec
declares it, the path they share, and `same-territory` or `same-file`.

A claim the index gives no location, because it is a planned symbol or does not
resolve, MUST be compared by identity and MUST also be listed under
`notCompared` with its reason. When that list is empty, every declared claim was
compared.

The text form MUST end with one of these lines:

- `no declared overlap; every claim was compared`
- `no declared overlap; N claim(s) could not be compared`
- `N overlapping claim(s)`, followed by `; M claim(s) could not be compared`
  when M is not zero

### 3.4 What it does not say

The answer is exact about what two specs declare. It MUST NOT call a pair safe,
independent or parallel, in text or in a JSON member. The text form MUST state,
once, that two specs without a declared overlap can still share generated files,
lockfiles or an API.

### 3.5 The document

`--json` answers a read document on the read schema's axis, which takes an
additive MINOR. Its lists are sorted, so equal inputs give equal bytes. The
library form takes the loaded registry and index, and the JSON facade gains the
matching query.

### 3.6 `plan` keeps its report

072's section of `registry plan` MUST NOT change, wording included. The command
reference MUST name `index overlap` beside `registry plan`.

## 4. Out of scope

- **Any order between the two.** Which spec lands first is a person's decision.
- **Comparing every pair in the corpus.** Where twenty specs share one file,
  that is a long list and not an answer about two specs.
- **Reading a spec from another git revision.** The same report asked for it as a
  convenience. It concerns every read, not this one.
- **Comparing declared scopes.** `scope compare` (spec 108) does that, for
  documents a consumer writes.

## 5. Resolved decisions

**D-1 (2026-12-25): under `index`, not `registry`.** The answer depends on
resolution, which only the index records. `registry` verbs answer from the
compiled specs alone.

**D-2 (2026-12-25): it exits `0` on an overlap.** 072 section 4 settled that
refusing would need a claim of safety the data cannot support. A script reads
the JSON.

**D-3 (2026-12-26): the two specs are reported in ascending order.** Which one is
named first means nothing here, and equal questions then give equal bytes.

**D-4 (2026-12-26): a planned path is compared, and is not listed.** The index has
no location for a file, directory or section that is not written yet, but the
claim itself names the path, so nothing is left uncompared. 3.3 lists a planned
symbol, crate or module, and any claim that is not planned and does not resolve.

**D-5 (2026-12-26): a unit handed to a successor is not the predecessor's.** Under a
partial `supersedes` the index records the predecessor's claim as non-owning (spec
142), and the comparison follows the index.

**D-6 (2026-12-26): one entry for each path.** When two claims meet in several
paths, each path is one entry, and the count in the last line counts entries.

**D-7 (2026-12-26): in the catalog it is experimental until this spec is
approved.** The catalog calls an operation stable only when the specs that govern it
are approved and complete (spec 162). The change to stable follows ratification. It
writes nothing and runs nothing, so it joins the read-only projection, which has 28
tools with it (167 D-16 counted 27).

**2026-12-26: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

**D-8 (2026-12-27): stable.** This spec is approved and complete, so the catalog
now lists `index.overlap` as stable, as D-7 said it would.

## Verification

The test target does not exist before the build, so the first command fails
there. The second is the suite that holds `plan`'s own report.

```verify:cli
cargo test -p spec-spine-cli --test overlap --locked
cargo test -p spec-spine-core --test query --locked
```
