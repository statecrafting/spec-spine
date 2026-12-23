---
id: "228-a-gate-names-what-it-left-out"
title: "A gate names what it left out"
status: approved
kind: "tooling"
created: "2026-12-22"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  Two messages cost adopter sessions time because each left out the fact that
  explained it. An unflagged `couple` over uncommitted work prints "OK: 0
  path(s) checked" and never says the work was not judged. A stale inputs
  record prints "modified inputs.json" and never says which file moved it.
  Both now say so. No verdict, exit code or document shape changes.
depends_on:
  - "081-coupling-sees-the-change-being-committed"
  - "141-a-governance-edit-rewrites-one-file"
amends:
  - "081-coupling-sees-the-change-being-committed"
  - "141-a-governance-edit-rewrites-one-file"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/gate_messages.rs" }
extends:
  # 3.1: the note.
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-cli/src/cmd_couple.rs", nature: additive }
  # 3.2: the drift line.
  - { spec: "004-codebase-index", unit: "crates/spec-spine-core/src/index.rs", nature: additive }
  # 3.2: 141's test of the line this amends.
  - { spec: "141-a-governance-edit-rewrites-one-file", unit: "crates/spec-spine-core/tests/governance_inputs.rs", nature: additive }
---

# 228: A gate names what it left out

## 1. Purpose

Both cases come from sessions working in adopter repositories, and both were
reproduced on `main` before this was written.

**`couple` over uncommitted work.** Spec 081 added `--include-uncommitted` and
kept the unflagged form byte for byte, so that a runner's working tree can
never move a CI verdict. That is right for the verdict. It also left the form
people type by hand printing `OK: 0 path(s) checked, no drift.` over a tree
full of edits. A rahi handoff of 2026-12-07 lists it as a trap, and an earlier
rahi note records a session whose gate passed and whose commit hook, which
passes the flag, then refused.

**A stale inputs record.** Spec 141 folded every governance input into one
file. A drift report then names that file, `modified inputs.json`, and not the
input. When the cause is a file the reader just edited, they can guess. When it
is an untracked draft that a glob matches, or a permission edit to a settings
file, they cannot, and CI does not reproduce it. A
statecraft session recorded each case as a false red it had to work out.

## 2. Territory

- **`crates/spec-spine-cli/src/cmd_couple.rs`** (005's): the note.
- **`crates/spec-spine-core/src/index.rs`** (004's): the drift line.
- **`crates/spec-spine-cli/tests/gate_messages.rs`** (new): the tests.

## 3. Behavior

### 3.1 `couple` says when it left uncommitted paths out (amends 081 3.4)

When `couple` runs without `--include-uncommitted` and without `--paths-from`,
in its text form, over a `--head` that is the checked-out commit, and tracked
paths differ from `HEAD`, it MUST write one line to stderr after its report:

```
spec-spine couple: note: 3 uncommitted path(s) were not judged; --include-uncommitted judges them too.
```

The count is of tracked paths, staged or not, as 081 3.2 defines the working
tree. An untracked file is not counted, because the flag would not judge it.

081 3.4 said the unflagged form does not change "byte for byte in its output".
It now reads: byte for byte on **stdout**, and identically in its exit code.
Its reason, that the verdict must not depend on the runner's working tree,
stands unchanged.

If git does not answer while the note is prepared, there is no note. A note
MUST NOT turn a verdict already reached into a failure.

### 3.2 A stale inputs record names the files that moved it (amends 141 3.3)

The `modified inputs.json` drift line MUST be followed by the entries that
differ, in path order, each with what happened to it:

```
  modified inputs.json (AGENTS.md changed, rules/one.md removed, rules/two.md added)
```

- At most ten are named, then `and N more`.
- When no entry differs, as after a schema restamp, or when the committed
  record does not parse, the line stays `modified inputs.json`.
- It is still one line for one file, so the count of stale shards means what it
  meant. The comparison of bytes still decides freshness on its own.

Every reader that prints the report shows it, because the line is rendered in
one place. The library's `IndexFreshnessReport.stale` keeps its lines as they
were, a class and a file name, which callers read as data. The entries are a
new `moved_inputs` member beside it.

## 4. Out of scope

- **Judging the working tree by default.** 081 4 settled that.
- **Saying whether a moved input is tracked.** The library runs no git. The
  path is enough to look.
- **A field in the `--json` report.** Drift lines are strings there already,
  and the string carries the same text.

## 5. Resolved decisions

**D-1 (2026-12-22): one spec for two messages.** They are one defect: a report
that is true and leaves out the part the reader needs. Two specs would ask the
owner for two ratifications of two sentences.

**D-2 (2026-12-22): the note is not in the JSON form.** Its envelope is the
gate's verdict, and what the caller chose not to ask is not part of it.

**D-3 (2026-12-22): the note follows a refusal too.** A run that found drift
in committed paths can still have left others out.

**D-4 (2026-12-22, build): the names are rendered, not stored in the line.**
The first build put them in `stale`, which `resolve-derived` and other callers
read as data. 141's test caught it. That test reads the printed report, whose
line 3.2 changes on purpose, so it now asserts the new line and that `stale`
is unchanged.

**2026-12-22: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

The test target does not exist before the build, so the first command fails
there. The second is 081's own suite, which holds the unflagged verdict. The
third is 141's, which holds the drift line and the data behind it.

```verify:cli
cargo test -p spec-spine-cli --test gate_messages --locked
cargo test -p spec-spine-cli --test cli --locked spec102_
cargo test -p spec-spine-core --test governance_inputs --locked
```
