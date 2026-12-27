---
id: "243-created-is-a-date"
title: "`created` is a date"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  Spec 000 says `created` is an ISO date. Nothing checks it, so the starter
  spec's placeholder, REPLACE-WITH-DATE, passes every gate. `lint` now reports
  a `created` that is not a date as a warning, `L-021`.
depends_on:
  - "000-spec-spine-bootstrap"
  - "003-conformance-lint"
  - "092-the-engine-ships-governance-not-an-environment"
establishes:
  - { kind: file, path: "crates/spec-spine-core/tests/created_date.rs" }
extends:
  # 3.1: the rule.
  - { spec: "003-conformance-lint", unit: "crates/spec-spine-core/src/lint.rs", nature: additive }
  # 3.1: the date test a waiver already uses, shared instead of copied.
  - { spec: "113-a-waiver-has-a-declared-lifecycle", unit: "crates/spec-spine-core/src/waiver.rs", nature: additive }
---

# 243: `created` is a date

## 1. Purpose

Spec 000 requires `created` and says it is an ISO date, `YYYY-MM-DD`. The
compiler checks only that the key is there.

On 2026-12-25 the session adopting spec-spine in statecraft-host reported that
its starter spec still said `created: "REPLACE-WITH-DATE"` after a setup that
compiled, indexed and checked it. It was reproduced with engine 0.33.0: that
value, an empty one, `2026-13-45` and `25 Dec` all compile, and `lint
--fail-on-warn` says nothing about any of them.

The placeholder is this repository's own. `scaffold_init` writes it, because a
pure function of its input cannot know the day.

## 2. Territory

- **`crates/spec-spine-core/src/lint.rs`** (003's): the rule.
- **`crates/spec-spine-core/src/waiver.rs`** (113's): its date test becomes
  visible inside the crate.
- **`crates/spec-spine-core/tests/created_date.rs`** (new): the tests.

## 3. Behavior

### 3.1 `L-021`

`lint` MUST report, once and as a warning, each spec whose `created` is not
`YYYY-MM-DD` with a month from 01 to 12 and a day from 01 to 31. The message
MUST name the spec, the value found and the form wanted.

The test is the one a waiver's `-Until:` date gets (spec 113). It does not know
how long a month is, so `2026-02-31` passes.

### 3.2 The starter spec

An unfilled scaffold MUST be reported, and a filled one MUST NOT. The scaffold's
bytes do not change. Whoever writes the files fills the date: spec 092 gives
that to the caller.

## 4. Out of scope

- **A compile violation.** An invalid corpus is refused by every verb. A wrong
  date misleads a reader and breaks no derivation, so a repository chooses
  whether it refuses, with `--fail-on-warn`.
- **Checking the date against history.** The library reads no clock and no git.

## 5. Resolved decisions

**D-1 (2026-12-25): a warning, and it lands after the caller fills the date.**
The owner's decision of 2026-12-25 accepted the warning on that condition: a new
project would otherwise fail its first strict lint. The corpora of
the maintainers' own repositories were read on that day, and no spec in them has
a value this reports.

**D-2 (2026-12-26): the condition of D-1 is met.** statecraft-cli 0.4.0, released on
2026-12-26, writes the day it ran as the starter spec's `created`
(statecrafting/statecraft-cli#971).

**2026-12-27: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the first command fails
there. The second is the lint's own suite.

```verify:cli
cargo test -p spec-spine-core --test created_date --locked
cargo test -p spec-spine-core --test lint --locked
```
