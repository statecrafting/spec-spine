---
id: "246-the-gate-judges-what-changed"
title: "The gate judges what changed"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: high
summary: >
  States what the coupling gate, the index and `verify` read when they judge a
  change: the lines a section claims, the tree under judgment, the dependency
  tables cargo reads, the bytes of a hashed file, the last owner of a unit
  handed over, and the spec a short id names. Amends 005 section 3.2 by one
  sentence.
depends_on:
  - "005-coupling-gate"
  - "142-a-relocation-is-proven"
amends:
  # 3.2: who owns a changed line that no section or symbol claim covers.
  - "005-coupling-gate"
amends_sections: ["3.2"]
establishes:
  - "crates/spec-spine-cli/tests/judged_changes.rs"
extends:
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-core/src/couple.rs", nature: corrective }
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-cli/src/cmd_couple.rs", nature: corrective }
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-core/src/dep_only.rs", nature: corrective }
  - { spec: "004-codebase-index", unit: "crates/spec-spine-core/src/manifest.rs", nature: corrective }
  - { spec: "001-compile-registry", unit: "crates/spec-spine-core/src/hash.rs", nature: corrective }
  - { spec: "022-index-sharding", unit: "crates/spec-spine-core/src/shard.rs", nature: corrective }
  - { spec: "004-codebase-index", unit: "crates/spec-spine-core/src/index.rs", nature: corrective }
  - { spec: "001-compile-registry", unit: "crates/spec-spine-core/src/compile.rs", nature: corrective }
  - { spec: "043-verify-declared-acceptance", unit: "crates/spec-spine-core/src/verify.rs", nature: corrective }
---

# 246: The gate judges what changed

## 1. Purpose

A verdict is worth what it was read from. Each section names one thing the
coupling gate, the index or `verify` judges, and says exactly what it reads to
do so. The code is corrected to match.

## 2. Territory

- **`crates/spec-spine-cli/tests/judged_changes.rs`** (new): one case or more for each section.
- The files named in `extends`.

## 3. Behavior

### 3.1 A section or symbol claim owns its lines

When a change meets the lines of a section or symbol claim, the owners of the
change are the specs whose claims it meets, and each spec that claims the whole
file. A spec that claims another part of the file MUST NOT clear it.

Section 3.2 of spec 005 gains one sentence, after its two sources: **"A change
that meets the lines of no section or symbol claim, in a file no spec claims
whole, is owned by every spec that claims a part of that file."** Any one of
them clears it, as today (D-1).

### 3.2 The dependency waiver reads what is judged

Under `couple --include-uncommitted` the dependency-only waiver MUST compare the
merge base with the working tree. A path that is absent there, or is a symbolic
link, refuses the waiver.

### 3.3 A dependency table is one cargo reads

In a `Cargo.toml`, the waiver of 027 and the input projection of 192 MUST treat
a table as a dependency table only at the top level, under `[workspace]` and
under `[target.<cfg>]`. A table of that name elsewhere is compared exactly.

### 3.4 A hashed input that is not text is hashed

A file that `extra_hashed_inputs` matches and that is not UTF-8 MUST be recorded
by the digest of its bytes. A repository with such a file regenerates its inputs
record once.

### 3.5 A unit handed over twice has one owner

A spec that took a unit by a partial `supersedes` and whose own successor takes
it in turn MUST stop owning it. When a chain of hand-overs returns to itself and
ends at no spec, its members keep the unit, so that it never has no owner.

### 3.6 A short id in an amendment is resolved

`amends` and `amends_verification` MUST resolve a short id as `depends_on` does,
in the registry and when `verify` chooses the acceptance to run.

## 4. Out of scope

- **`amendment_record`** (005 3.3), which is a separate question.

## 5. Decisions

**D-1 (2026-12-25): a line outside every section keeps today's owners.** Read
literally, 005 3.2 gives such a line no owner, and a change to it would need no
spec edited. By the owner's decision of 2026-12-25 it keeps the owners it has
today, so this spec frees no line.

**D-2 (2026-12-25): a cycle of hand-overs keeps its owners.** Spec 142 does not
say who owns a unit when each spec of a chain hands it to the next and the last
hands it back. Withdrawing every claim would leave it unowned, so 3.5 withdraws
none.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
cargo test -p spec-spine-cli --test judged_changes --locked
```
