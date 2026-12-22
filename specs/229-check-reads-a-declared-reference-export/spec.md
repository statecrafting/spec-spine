---
id: "229-check-reads-a-declared-reference-export"
title: "check reads a declared reference export"
status: draft
kind: "tooling"
created: "2026-12-22"
implementation: pending
owner: "The spec-spine Authors"
risk: medium
summary: >
  A repository that commits generated reference pages must add its own
  `reference check` step, because `spec-spine check` passes over stale pages
  (#565, item 2). This draft lets `spec-spine.toml` declare the export
  requests, and makes `check` compare them. It is off unless declared. It
  changes what a gate verb judges. The owner decided on 2026-12-22 to hold it.
depends_on:
  - "062-one-name-one-freshness-verb"
  - "166-deterministic-reference-documentation"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/check_reference.rs", planned: true }
---

# 229: `check` reads a declared reference export

## 1. Purpose

`spec-spine check` answers "is the committed state current" for the registry
and the index (062). Reference pages are a third committed, generated tree
(166), and `check` says nothing about them. A gate that runs `check` passes
with every page stale, so an adopter has to know about a second verb and wire
it in.

**Who needs it today: nobody found.** On 2026-12-22 no repository under the
owner's workspace commits an export. The report came from rustev, whose owner
decided on 2026-11-10 to write feature pages by hand instead. Section 5 D-1
takes that into account.

## 2. Territory

- **`crates/spec-spine-cli/tests/check_reference.rs`** (new, planned).
- The build also changes the configuration model, `check` and its report, and
  their documentation. Those edges are added by the build. A draft that claimed
  shared files would hold up other changes to them.

## 3. Behavior

### 3.1 The declaration

```toml
[reference]
requests = ["docs/reference/request.json"]
```

Each entry is a normalized repository-relative path to one 166 export request.
The default is empty, and an empty list changes nothing: `check` MUST then
write the bytes and exit with the code it does today.

A path that escapes the repository is refused with exit 2, and so is a
declared request that is missing or malformed. A declaration that cannot be
read is a configuration error, not a stale page.

### 3.2 `check` compares each declared export

With requests declared, `check` MUST run 166 3.10's comparison for each, after
the two trees, and write nothing. Any finding exits 1 and prints its kind and
path, as `reference check` does, under its own heading.

When the registry or index is stale the pages are not judged, and the report
says so. Pages generated from a stale ledger would be reported as changed for
a reason that is not theirs.

### 3.3 The report

`check --json` gains an optional `reference` member with one entry per request,
absent when none is declared. The exit code stays the highest of the parts
(062 3.3, 132).

### 3.4 What does not change

`reference check --request` stays as it is. `couple`, `index coverage` and the
freshness guard in front of them do not read the pages: a stale page says
nothing about who owns a file.

## 4. Out of scope

- Declaring an export in this repository (166 D-9).
- Writing pages from `compile` or `index`.

## 5. Resolved decisions

**D-1 (2026-12-22, the owner's decision of that date): hold the build.** The
design is small and additive, but it widens what every `check` can refuse, and
today it would serve no one. A repository that commits an export is the reason
to ask again.

**D-2 (2026-12-22, proposed): a list, not one path.** An adopter may export
two sets to two directories, and a list costs nothing now.

**D-3 (2026-12-22, proposed): a new `[reference]` table.** An engine older
than the build refuses a configuration it does not know, so an adopter raises
its version pin in the change that adds the table. That is the ordinary cost of
any new key.

## Verification

Written to fail until the build: the test target does not exist.

```verify:cli
cargo test -p spec-spine-cli --test check_reference --locked
cargo test -p spec-spine-cli --test reference --locked
```
