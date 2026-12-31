---
id: "258-the-index-carries-the-amendment-record"
title: "The index carries the amendment record"
status: approved
kind: "tooling"
created: "2026-12-31"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  A spec can name, in `amendment_record`, the spec that records its amendments.
  Spec 005 makes that spec an owner of the amended document, and the index never
  carried the value, so no verb that reads the index saw that owner. The index now
  carries it.
depends_on:
  - "004-codebase-index"
  - "005-coupling-gate"
  - "255-an-owner-record-names-its-edge"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/amendment_record.rs" }
extends:
  # 3.1: the value, resolved and written.
  - { spec: "004-codebase-index", unit: "crates/spec-spine-core/src/index.rs", nature: corrective }
---

# 258: The index carries the amendment record

## 1. Purpose

Spec 005 section 3.3 says that a change to a spec's document is also owned by the spec it
names in `amendment_record`. The template says the same to authors. `couple` and `index
owner` both apply the rule to the value in the index.

The index never held one: the indexer wrote every record without it. So an edit to the
named spec did not clear a change to the document, and `index owner` did not list it.

## 2. Territory

- `crates/spec-spine-core/src/index.rs`: the value.
- `crates/spec-spine-cli/tests/amendment_record.rs` (new): its tests.

## 3. Behavior

### 3.1 The value

The index record of a spec that declares `amendment_record` MUST carry it as
`amendmentRecord`. A short id is resolved as `amends` is.

### 3.2 What reads it

`couple` and `index owner` MUST then give the answer that 005 section 3.3 states. An edit
to the named spec clears a change to the document. A document that no spec claims still
gains no owner.

### 3.3 What does not change

A spec that declares no `amendment_record` MUST be written as before, byte for byte. The
member was already part of the record's shape and stays optional, so no schema version
moves.

A repository that uses the key has a stale index after the upgrade, and `index` writes it
again. No spec in this repository uses it, so its own records stay as they are (spec 247
section 3.3).

## 4. Out of scope

- **A record that names no spec.** `L-004` reports an unknown target of an edge, and this
  key is not one. It gives an owner that no edit can satisfy, and clears nothing.
- **The registry.** It keeps the id as the author wrote it.

## 5. Resolved decisions

**D-1 (2026-12-31): the index is corrected, not the rule.** 005 is approved and the
template teaches the key. Removing the rule would need an amendment, and would take away
what authors were told.

**D-2 (2026-12-31): this lets some changes through that were refused.** They are the ones
005 section 3.3 names. No change that passed before is refused now, because the owners of
a document only grow and only when it has one.

**2026-12-31: ratification.** Pull request #676 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

Three of the four tests in the first command fail before the build.

```verify:cli
cargo test -p spec-spine-cli --test amendment_record --locked
cargo test -p spec-spine-cli --test owner_edge --locked
```
