---
id: "224-a-later-read-minor-keeps-163s-acceptance"
title: "A later read MINOR keeps 163's acceptance"
status: approved
kind: "test"
created: "2026-12-17"
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "163-measured-resolver-expansion"
amends:
  - "163-measured-resolver-expansion"
amends_verification:
  - "163-measured-resolver-expansion"
summary: >
  Spec 163's acceptance pins `READ_SCHEMA_VERSION` to the literal `0.12.0`, the
  value its build moved the read axis to. Spec 219 moves that axis one MINOR
  for the `planned` member of a scope evaluation, and every later additive read
  document will move it again, so the line fails on a change 163 has nothing to
  do with. This spec holds 163's block, carries it byte-identical, and restates
  that one line as what 163 required: a read axis at `0.12.0` or a later MINOR
  of the same MAJOR.
---

# 224: A later read MINOR keeps 163's acceptance

## 1. Purpose

Spec 163 section 3.8 moved `READ_SCHEMA_VERSION` one MINOR, and its D-16 named
the value the move landed on: `0.12.0`. Its `## Verification` block asserts the
move with

```
grep -q 'READ_SCHEMA_VERSION: &str = "0.12.0"' crates/spec-spine-types/src/version.rs
```

which holds only until the next read MINOR. Spec 219 section 3.5 requires that
move (to `0.13.0`), and `verify --affected-by` selects every spec for a change
to `crates/`, so the merge queue's affected-acceptance sweep runs 163's block
against 219's build and refuses it. Measured on 2026-12-17 on the 219 build
tree: every other line of 163's block passes, and this one exits 1.

What 163 required is that the axis moved past `0.11.0` and stayed on the `0.x`
line. A later additive MINOR keeps every member 163 added, by the MINOR rule in
`docs/schema-versioning.md`, so a later MINOR satisfies what 163 asserted.

## 2. Territory

This spec establishes nothing. It edits 163 only to add spec 082 section 3.4's
superseded-acceptance note above 163's block, and leaves the block unchanged
below it.

## 3. Behavior

### 3.1 163's block is carried

`spec-spine verify 163` MUST run this spec's block, which carries 163's block
in one section, every command and comment byte-identical except the line 3.2
names.

### 3.2 The read-axis line states the requirement

The `READ_SCHEMA_VERSION` line becomes one command that reads the constant's
value from `crates/spec-spine-types/src/version.rs` and passes when its MAJOR
is `0` and its MINOR is `12` or greater. It fails on `0.11.x`, on a `1.x`
value, and when the constant cannot be read.

The `INDEX_SCHEMA_VERSION` line is carried unchanged: no change in flight moves
the index axis, and restating it is a separate change when one does.

### 3.3 163 says so

163 carries spec 082 section 3.4's note naming this spec above its block, and
keeps the block unchanged below it.

## 4. Out of scope

- Spec 219's build, which this unblocks and does not contain.
- Any other block that pins a schema axis by literal.

## 5. Resolved decisions

**D-1 (2026-12-17): filed and built together.** An `amends_verification` edge
replaces 163's plan the moment it merges, so the carried block lands with it
and this spec is filed `complete`, as 172 was (153 D-3).

**D-2 (2026-12-17): a floor, not an exact value.** Pinning `0.13.0` instead
would repeat the defect at the next read MINOR. An agreement between two files,
as spec 218 states its moving values, has no second file to agree with here:
the read axis's value is stated only in `version.rs` and in documentation.

**2026-12-22: ratification.** This pull request flips the spec from
`draft` to `approved`, under the owner's decision of 2026-12-22. The flip
takes effect only through the owner's approval of the `review-exception`
environment on this pull request's run, which the gate enforces and which is
the ratification of record. This entry records that mechanism; it is not
itself evidence of the approval.

Spec 163's acceptance has been judged by this spec since before this
ratification, from the merge of #568 on 2026-12-17. `spec-spine verify 163`
runs the block below, not 163's own. The build of spec 219 (#569, merged
2026-12-19) moved the read axis to `0.13.0` and passed 163's acceptance
through it. Ratifying changes the status of that arrangement, not what runs.

## Verification

```verify:cli
# ---- carried for 163-measured-resolver-expansion (amends_verification); the read-axis line admits a later MINOR (224 3.2) ----
cargo test -p spec-spine-core --test resolver_matrix --locked
cargo test -p spec-spine-core --no-default-features --test resolver_matrix --locked
cargo test -p spec-spine-cli --test resolver_matrix --locked
grep -q 'INDEX_SCHEMA_VERSION: &str = "1.3.0"' crates/spec-spine-types/src/version.rs
sh -c 'm=$(sed -n "s/^pub const READ_SCHEMA_VERSION: &str = \"0\.\([0-9][0-9]*\)\.[0-9][0-9]*\";$/\1/p" crates/spec-spine-types/src/version.rs); test -n "$m" && test "$m" -ge 12'
grep -q 'resolver_matrix' .github/workflows/determinism.yml
cargo test --workspace --locked
# ---- 224's own: 163's file is not edited (spec 037 3.1); its block still carries the exact line ----
grep -qF "grep -q 'READ_SCHEMA_VERSION: &str = \"0.12.0\"' crates/spec-spine-types/src/version.rs" specs/163-measured-resolver-expansion/spec.md
```
