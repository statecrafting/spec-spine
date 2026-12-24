---
id: "233-a-launcher-reports-the-trust-it-had"
title: "The launcher reports the trust it had, and runs from inside an engine"
status: approved
kind: "tooling"
created: "2026-12-23"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  Two corrections to the launcher of spec 188. A resolution with no lock
  reports `trust: published-digest` for every rule, including the two that
  compare nothing with a published digest. And a launcher started anywhere
  below an engine it launched refuses, so a `verify` block that calls
  `spec-spine` cannot run. This draft gives the first case its own value and
  replaces the second refusal with a bound that still stops recursion.
depends_on:
  - "188-a-repository-pin-selects-the-engine"
amends:
  # 3.6's refusal on an inherited marker, and 3.7's `trust` values.
  - "188-a-repository-pin-selects-the-engine"
establishes:
  - { kind: file, path: "crates/spec-spine-launcher/tests/trust_and_nesting.rs" }
extends:
  - { spec: "188-a-repository-pin-selects-the-engine", unit: { kind: directory, path: "crates/spec-spine-launcher/" }, nature: corrective }
  - { spec: "188-a-repository-pin-selects-the-engine", unit: { kind: file, path: "docs/launcher.md" }, nature: corrective }
---

# 233: The launcher reports the trust it had, and runs from inside an engine

## 1. Purpose

A review of #417 after its merge found two places where the launcher does what
spec 188 says and the result is wrong.

**The trust it reports.** 188 3.7 gives `trust` two values, `lock` and
`published-digest`. The launcher writes the second whenever there is no lock.
That is true of a store entry, because an install checked its archive against
the release's published digest. It is not true of an override or of the project
tool directory: without a lock their digest is computed and reported, and
compared with nothing. A consumer that records `trust` records a check that did
not happen.

**The refusal inside an engine.** 188 3.6 has the engine's run carry
`SPEC_SPINE_LAUNCHED`, and has a launcher refuse, exit 4, when it is set. The
aim was to stop recursion. Every process below the engine inherits the variable,
so it also stops ordinary use: once `spec-spine` on `PATH` is the launcher,
`spec-spine verify <id>` runs a block whose own `spec-spine` calls all exit 4.
That is the ordinary way for an adopter's acceptance block to read its corpus.

## 2. Territory

- **`crates/spec-spine-launcher/tests/trust_and_nesting.rs`** (new, planned).
- 188's launcher crate and its page `docs/launcher.md` (extended).

No engine crate changes, and no engine reads anything new.

## 3. Behavior

### 3.1 `trust` names what was compared

| Rule | With a lock | Without a lock |
|---|---|---|
| `store` | `lock` | `published-digest` |
| `override` | `lock` | `none` |
| `tool-dir` | `lock` | `none` |

`none` MUST mean that no digest was compared. The engine answered with the
pinned release, and `digest` still identifies the file. The text form of
`launcher resolve` MUST print the same value.

This spec changes what is reported, not which candidates are accepted.

### 3.2 The report's schema moves

`none` is a new value in a closed set, so the launcher's own axis (188 3.7) MUST
move from `0.1.0` to `0.2.0`. Before `1.0.0`, a consumer pins the MINOR.

### 3.3 A launcher may run below an engine

An inherited `SPEC_SPINE_LAUNCHED` MUST NOT refuse by itself. The engine still
receives it, with the launcher's version, as 188 3.6 requires.

Recursion MUST be stopped by two separate means:

- **A question starts no engine.** The two version questions a launcher asks a
  candidate (188 D-17) MUST carry `SPEC_SPINE_LAUNCHER_PROBE`. A launcher that
  finds it set MUST refuse, exit 4, before it reads a repository. A candidate
  that leads back to a launcher therefore still stops at the second start.
- **Runs have a depth.** The engine's run MUST carry `SPEC_SPINE_LAUNCH_DEPTH`,
  one more than the launcher received, or `1`. A launcher that receives `8` or
  more, or a value that is not a number, MUST refuse, exit 4, and name the
  variable.

The probe marker MUST NOT reach an engine's run.

### 3.4 Negative cases

| Case | Required behavior |
|---|---|
| Override or tool directory, no lock | `trust` is `none` |
| Store entry, no lock | `trust` is `published-digest` |
| Any rule, with a lock | `trust` is `lock` |
| An engine that calls the launcher, which runs an engine | The inner engine runs, and its exit status is returned |
| A wrapper that hides the `launcher` verb and leads back to the launcher | Refused after one nested start |
| An engine that calls the launcher on itself without end | Refused once eight launches are nested |

## 4. Out of scope

- Which candidates are accepted, in which order, and when they are run.
- What `spec-spine verify` does about a block that verifies its own spec. The
  engine has its own guard for that.
- Shipping the launcher through any channel (188 section 4).

## 5. Decisions

**D-1 (2026-12-23): `none`, not `unverified`.** `trust` answers "what was this
compared with". `unverified` reads as a warning about the engine, which may be
one the user built and named on purpose.

**D-2 (2026-12-23): two variables instead of one.** With only
`SPEC_SPINE_LAUNCHED`, a launcher cannot tell a question from a run. The
question must stop at once, because each start asks two more. A run is ordinary
until it repeats without end.

**D-3 (2026-12-23): a depth of eight.** One level is a `verify` block, and two
or three are a script that runs one. Eight leaves room above any nesting seen
here and ends a loop quickly. A setting for it would be one more thing to
inherit.

**D-4 (2026-12-24, build): the two verbs that only describe the launcher still
answer.** `launcher --version` and `launcher --help` read no repository and start
nothing, so 3.3 leaves them open. The first must answer a probe: it is how a
launcher is recognized, and 188 3.6 refuses one with exit 4. The probe marker and
the depth are checked for everything else, `launcher resolve`, `install` and
`lock` included, because each of them asks a candidate its version.

**D-5 (2026-12-24, build): a probe carries both variables.** It keeps
`SPEC_SPINE_LAUNCHED` (188 D-17), which a launcher built before this change
refuses on.

**2026-12-23: ratification of the design.** This pull request flips the spec from
`draft` to `approved` before it is built. The flip takes effect only through the
owner's approval of the `review-exception` environment on this pull request's
run, which the gate enforces and which is the ratification of record. This entry
records that mechanism; it is not itself evidence of the approval. The build is
a separate change and moves `implementation`.

## Verification

```verify:cli
cargo test -p spec-spine-launcher --locked
cargo test -p spec-spine-launcher --locked --test trust_and_nesting
grep -q 'SPEC_SPINE_LAUNCH_DEPTH' docs/launcher.md
grep -q 'SPEC_SPINE_LAUNCHER_PROBE' docs/launcher.md
```
