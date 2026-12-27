---
id: "245-four-reports-match-their-specs"
title: "Four reports match the specs that define them"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  Four approved sentences about what a command reports are not met by the code:
  `verify --json` does not say which spec's acceptance ran, `summary` can span
  several lines, a failed write to standard output exits 3 and not 4, and the
  text form of `couple` does not say which snapshot judged a deleted path. This
  spec brings the code to those sentences. No verdict changes.
depends_on:
  - "082-an-amended-acceptance-is-the-one-that-runs"
  - "100-a-deleted-path-is-judged-where-it-lived"
  - "132-one-exit-contract-for-the-family"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/reports_match.rs" }
extends:
  # 3.1
  - { spec: "043-verify-declared-acceptance", unit: "crates/spec-spine-cli/src/cmd_verify.rs", nature: corrective }
  - { spec: "043-verify-declared-acceptance", unit: "crates/spec-spine-types/src/verify.rs", nature: additive }
  # 3.2
  - { spec: "034-machine-readable-verdicts", unit: "crates/spec-spine-types/src/verdict.rs", nature: corrective }
  # 3.3
  - { spec: "032-stdout-closed-reader", unit: "crates/spec-spine-cli/src/out.rs", nature: corrective }
  # 3.4
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-cli/src/cmd_couple.rs", nature: additive }
  # The verdict axis takes a MINOR (D-1), with its history and its pins.
  - { spec: "034-machine-readable-verdicts", unit: "crates/spec-spine-types/src/version.rs", nature: additive }
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/schema-versioning.md", nature: additive }
  - { spec: "074-a-governed-read-names-its-version", unit: "crates/spec-spine-types/tests/dtos.rs", nature: additive }
  - { spec: "034-machine-readable-verdicts", unit: "crates/spec-spine-cli/tests/cli.rs", nature: additive }
  - { spec: "132-one-exit-contract-for-the-family", unit: "crates/spec-spine-cli/tests/exit_contract.rs", nature: additive }
  - { spec: "152-a-refusal-says-what-it-is-in-every-form", unit: "crates/spec-spine-cli/tests/refusal_envelopes.rs", nature: additive }
  - { spec: "113-a-waiver-has-a-declared-lifecycle", unit: "crates/spec-spine-cli/tests/waiver.rs", nature: additive }
  # The command reference.
  - { spec: "155-selected-content-accessor", unit: "docs/cli-reference.md", nature: additive }
amends:
  # 3.3: a failed write exits 4, as 132 3.1 maps I/O.
  - "032-stdout-closed-reader"
---

# 245: Four reports match the specs that define them

## 1. Purpose

Four sentences of approved specs about what a command reports are not met by the
code, as of 0.33.0. Each concerns what a reader is told. None changes what is
decided, so the same change passes and the same change is refused before and
after.

| Sentence | What 0.33.0 does |
|---|---|
| 082 3.4: "`verify` MUST print, before the first command, which spec's block it is running when that is not the spec named on the command line" | the text form does; `verify --json` names only the spec asked for, and `verify --plan` in text names neither |
| 132 3.4: "`summary` is one line of human text" | a `spec-spine.toml` that does not parse gives a `summary` of five lines |
| 132 3.1: I/O is exit 4, "the tool could not do its work" | a failed write to standard output exits 3, the code for a wrong invocation |
| 100 3.7: a reader of the report, "prose or `--json`, MUST be able to tell a path judged at a prior snapshot from one judged at head" | `--json` says so; the text form does not |

## 2. Territory

- **`crates/spec-spine-cli/tests/reports_match.rs`** (new, planned by this
  draft).

The build adds `extends` edges for the files other specs own: `cmd_verify.rs`,
`cmd_couple.rs` and `out.rs` in the CLI crate, and `verify.rs` and `verdict.rs`
in the types crate.

## 3. Behavior

### 3.1 `verify` names the acceptance it ran in every form

When the block that runs belongs to another spec:

- The report of `verify --json` MUST carry `acceptanceFrom`, the full id of that
  spec. When the spec's own block runs, the member MUST be absent. It is the
  name and meaning the `--plan --json` document already has.
- `verify --plan` in text MUST say it on standard error. Standard output keeps
  the commands alone, one per line.

The text form of a run stays as it is.

### 3.2 `summary` is one line

The `summary` of every envelope MUST hold no line break. When the error message
has more than one line, `summary` is its first line. `error.message` keeps the
whole message.

### 3.3 A failed write exits 4 (amends 032)

A write to standard output that fails for any reason except a reader that went
away MUST exit 4, and MUST still report the reason on standard error. 032's table
says `3`, which was the code for I/O before 132. A reader that went away still
exits 0.

### 3.4 `couple` says in text which snapshot judged a deletion

For each deleted path in the report, the text form MUST name the path and the
snapshot that resolved its owners, in the words 100 3.7 defines (`merge-base`,
`head-commit`, `head-tree`), and MUST say when the path was absent from that
snapshot. It does so whether the change passes, is refused or is waived. A report
without a deletion MUST keep its present text.

## 4. Out of scope

- **Any verdict.** What passes and what is refused does not move.
- **The rest of the text forms.** They carry no promise of stability, and this
  spec adds none.

## 5. Resolved decisions

**D-1 (2026-12-25): additive in JSON.** `acceptanceFrom` is optional, so the
verdict schema takes a MINOR and no consumer has to change.

**D-2 (2026-12-25): the first line, not the lines joined.** The parser's later
lines draw a pointer under a column, which means nothing on one line.

**2026-12-26: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the command fails there. The
case of 3.3 needs a device that refuses writes (`/dev/full`), so it runs on
Linux; elsewhere the classification test in `out.rs` holds the code.

```verify:cli
cargo test -p spec-spine-cli --test reports_match --locked
cargo test -p spec-spine-cli --bin spec-spine --locked out::
```
