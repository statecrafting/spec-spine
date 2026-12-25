---
id: "237-an-unbuilt-amendment-reopens-a-spec"
title: "An unbuilt amendment made in place reopens a complete spec"
status: approved
kind: "governance"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "035-registry-plan-ready-set"
  - "037-amendment-authoring"
  - "056-the-contract-records-the-lifecycle-table"
extends:
  - { spec: "056-the-contract-records-the-lifecycle-table", unit: "standards/spec/contract.md", nature: additive }
summary: >
  A spec says `implementation: complete` when what it requires is built. When its
  own text gains a requirement that is not built, that statement is false until
  the build lands, and nothing said what to do. The contract now says it: the same
  change moves the spec back to `in-progress`, and specs that depend on it wait. An
  amendment made by a separate spec does not reopen the amended one, because the
  amending spec carries its own state.
---
# 237: An unbuilt amendment made in place reopens a complete spec

## 1. Purpose

`implementation: complete` is a claim that a spec's requirements are built. A
later edit can add a requirement to that same spec before anyone builds it. The
key then says `complete` about something that does not exist, `registry plan` does
not offer the work, and a spec that depends on it looks ready.

The contract's lifecycle section (spec 056) says what each value means and not
what an amendment does to it.

## 2. Territory

One paragraph group in `standards/spec/contract.md`, section "Lifecycle as
scheduling", which spec 056 added. No engine code changes: `registry plan` already
offers an `in-progress` spec and already blocks its dependents.

## 3. Behavior

### 3.1 An in-place amendment that is not built reopens the spec

When a change adds to a spec's own text a requirement that the same change does
not build, and the spec is `implementation: complete`, that change MUST also move
it to `implementation: in-progress`. The change that builds the requirement moves
it back to `complete`. `status` does not move: the spec stays ratified or draft as
it was.

A dated decision, a correction or a claim that requires nothing unbuilt does not
reopen the spec.

### 3.2 A separate amending spec does not reopen the amended one

An `amends` edge leaves the amended spec's `implementation` as it is. The amending
spec carries its own `implementation`, which already says that the new requirement
is not built. This is the ordinary way to change an approved spec (spec 037), and
3.1 gives no new permission to edit one.

### 3.3 Dependents wait for the build

A spec that is not built yet and depends on a reopened spec waits until that spec
is `complete` again. `registry plan` reports it as blocked by the reopened spec,
as for any unfinished dependency. A dependent that is already `complete` does not
move.

### 3.4 The contract states it

The lifecycle section of `standards/spec/contract.md` MUST state 3.1 to 3.3.

## 4. Out of scope

- A lint. Whether a sentence adds an unbuilt requirement is a judgment about its
  meaning, which the engine cannot make.
- The contract the scaffold writes for a new adopter
  (`crates/spec-spine-core/src/scaffold.rs`). Changing it is a change to what the
  engine emits.
- Any spec's present state. This spec reopens none.

## 5. Decisions

**D-1 (2026-12-24, owner).** When an amendment to a complete spec adds something
not yet built, its implementation goes back to in-progress until the build lands.

**D-2 (2026-12-24, owner).** The rule reaches in-place amendments only, and
dependents wait for the build. Had it reached `amends` edges too, a spec and its
amender could wait for each other: an amender that depends on the spec it amends
would be blocked by the state its own filing caused.

**D-3 (2026-12-25): the cost while a spec is reopened.** An `in-progress` spec's
unresolved units warn instead of refusing (spec 041), and the acceptance sweep
reports a failure of its block without refusing the change (spec 157). The parts
already built are held less strictly until the build lands, which is a reason to
keep that time short or to use a separate amending spec.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval. The same pull request
regenerates and commits this spec's registry and index shards.

## Verification

```verify:cli
grep -q 'An unbuilt amendment made in place reopens the spec' standards/spec/contract.md
grep -q 'does not reopen the amended spec' standards/spec/contract.md
grep -q 'spec waits until that spec is' standards/spec/contract.md
```
