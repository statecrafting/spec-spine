---
id: "242-a-refusal-names-shared-owners-once"
title: "A refusal names shared owners once"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  When `couple` refuses several paths that the same specs own, its text form
  repeats the whole owner list for each path. In a repository where twenty
  specs share a crate, the refused paths are lost in it. Paths with the same
  owners are now listed together with the owners named once, and a long owner
  list is cut at eight with the command that prints the rest. The verdict, the
  exit code and the JSON form do not change.
depends_on:
  - "005-coupling-gate"
  - "045-couple-names-the-crossing"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/couple_groups.rs" }
extends:
  # 3.1, 3.2: the rendering.
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-cli/src/cmd_couple.rs", nature: additive }
---

# 242: A refusal names shared owners once

## 1. Purpose

A `C-001` line names every spec that owns the refused path. That is one line's
worth of help for one path. A change to a shared crate refuses many paths at
once, and the same list comes back on every line. A session working in
statecraft reported on 2026-12-25 that one violation there names up to 23 specs,
repeated for each path.

This repository has the same shape: `spec-spine index owner
crates/spec-spine-cli/src/cmd_registry.rs` lists 20 specs with a claim on that
one file.

What the reader needs first is which paths were refused. Which specs own them
comes second, and once is enough.

## 2. Territory

- **`crates/spec-spine-cli/src/cmd_couple.rs`** (005's): the rendering.
- **`crates/spec-spine-cli/tests/couple_groups.rs`** (new): the tests.

## 3. Behavior

### 3.1 Paths with the same owners are listed together

In the text form of a refusal, `C-001` violations whose owner sets are equal
MUST be rendered as one group: a line for each path, then the owners once.

```
  C-001 'src/a.rs'
  C-001 'src/c.rs'
        changed without an authoring edit to any owning spec (001-a, 002-b)
  C-001 'src/b.rs' changed without an authoring edit to any owning spec (002-b)
```

- Each path keeps a line of its own that begins with its code and names it.
- Paths within a group stay in path order, and a group stands where its first
  path would.
- A path that shares its owners with no other MUST render as before, unless 3.2
  applies.
- A `C-002` has no owners (045 3.1) and is never grouped.

### 3.2 A long owner list is cut at eight

When a group has more than eight owners, the line MUST name the first eight in
sorted order, then the number left out and the command that lists them all:

```
(001-a, ..., and 15 more: `spec-spine index owner src/a.rs` lists them)
```

A path refused alone with more than eight owners is rendered in the group form.

### 3.3 What does not change

The verdict, the count in the first line, the exit code, the resolution footer
of 045 and the text of a waived report MUST stay as they are. The `--json` form
MUST keep one violation for each path, with its full message and its whole
`owners` list.

## 4. Out of scope

- **Naming first the owners already edited in the change.** The same report
  asked for it. There are none: an owner whose `spec.md` is in the diff has
  already cleared the path, so it is not refused.
- **Shortening the footer.** It is printed once per run, and 045 3.2 fixes what
  it must say.

## 5. Resolved decisions

**D-1 (2026-12-25): eight.** It holds the owner list of most files here on one
or two terminal lines. The number is a rendering choice and not a contract
beyond this spec.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the first command fails
there. The second is the suite that holds the count of one violation per path.

```verify:cli
cargo test -p spec-spine-cli --test couple_groups --locked
cargo test -p spec-spine-cli --test cli --locked spec102_
```
