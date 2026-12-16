---
id: "223-a-stale-reference-ledger-names-its-drift"
title: "A stale reference ledger names its drift and the remedy"
status: approved
kind: "tooling"
created: "2026-12-16"
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "166-deterministic-reference-documentation"
summary: >
  `reference generate` and `reference model` refuse a stale ledger with
  `index is stale: expected content-hash a fresh committed registry and
  index, got a stale ledger`, and `reference check` reports `ledger-stale`
  with "the committed registry or index is not fresh". Neither says which
  tree drifted, which shards, or what to run. An adopter (#532, items 3 and
  4) hit this on first adoption, where committing the request under a hashed
  `docs/` path stales the index. This spec makes the refusal and the finding
  name each drifted tree with its shards, as `check` lists them, and end with
  the remedy, and documents the refresh order compile, index, reference
  generate, index. Exit codes, finding kinds and every freshness decision are
  unchanged.
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/reference_stale.rs" }
extends:
  # 3.1: the refusal and finding text; the freshness decision is unchanged.
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-core/src/reference.rs" }, nature: additive }
  # 3.2: the refresh order, in the adopter documentation.
  - { spec: "166-deterministic-reference-documentation", unit: { kind: section, file: "docs/reference-documentation.md", anchor: "reference-documentation" }, nature: additive }
references:
  - { unit: { kind: file, path: "crates/spec-spine-types/src/error.rs" }, role: "the shared Error::Stale rendering, unchanged" }
---

# 223: A stale reference ledger names its drift and the remedy

## 1. Purpose

Spec 166 3.9 requires a fresh ledger before `reference generate` writes, and
3.10 reports a stale one as `ledger-stale`. Both say only that something is
stale. At 0.32.0 the refusal reads:

```text
spec-spine: index is stale: expected content-hash a fresh committed registry and index, got a stale ledger
```

The sentence fills the two halves of `Error::Stale`, which every other
freshness-guarded verb fills with a shard count and the drifted shards, so it
renders as a hash mismatch between two phrases. It does not say whether the
registry or the index drifted, which shard, or what to run. Issue #532
(items 3 and 4) records an adopter meeting it on a first adoption: the request
file was committed under `docs/`, a hashed input, which staled the index
before the first `generate`.

## 2. Territory

- **`crates/spec-spine-core/src/reference.rs`** (166's): the text of the
  stale-ledger refusal and the `ledger-stale` finding detail.
- **`docs/reference-documentation.md`** (166's section): the refusal's content
  and the refresh order.
- **`crates/spec-spine-cli/tests/reference_stale.rs`** (new): the CLI-level
  test.

## 3. Behavior

### 3.1 The refusal names the drift and the remedy

When the ledger is stale, `reference generate` and `reference model` MUST
refuse with `Error::Stale` (exit 1, unchanged) whose `actual` half names each
committed tree that drifted, `a committed spec registry with N stale
shard(s)` and `a committed codebase index with N stale shard(s)`, each
followed by its drifted shards in the form and cap `check` uses, and MUST end
with the remedy: run `spec-spine compile`, then `spec-spine index`, commit
both, and run `index` again after `reference generate` when `outputDir` sits
under a hashed input. The `expected` half names the committed registry and
index that match the corpus.

The `ledger-stale` finding of `reference check` MUST carry the same text as
its `detail`. Findings still name paths and never page content (166 3.10):
the shard names are derived paths.

A tree is stale exactly when it was before this spec: the registry by
`check_registry_freshness`, the index by its drifted shards, blocked or not,
with an unresolved claim alone not staleness (spec 079). `ledger_is_fresh`
answers as before.

`reference_export` called with caller-built inputs that say the ledger is
stale has no drift to name; it MUST still end its refusal with the remedy.

The shared `Error::Stale` rendering (`index is stale: expected content-hash
..., got ...`) is unchanged: carried acceptance of other specs (151, 145)
asserts it at other verbs.

### 3.2 The refresh order is documented

`docs/reference-documentation.md` MUST state the order `compile`, `index`,
`reference generate`, `index`, why the second `index` is needed when the
pages or the request sit under a hashed input, and that committing the request
there on a first adoption stales the index before the first `generate`.

## 4. Acceptance criteria

1. On the reference fixture corpus with an edited `spec.md`, `reference
   generate` exits 1 and its stderr, and `reference model --json`'s output,
   name the committed spec registry, the drifted `002-beta.json` shard and the
   remedy, and do not contain `a stale ledger`.
2. On the same tree, `reference check --json` exits 1 with one `ledger-stale`
   finding whose `detail` names the registry, the shard and the remedy.
3. With only a committed index shard removed, `reference generate` names the
   codebase index and the shard, not the registry, and gives the remedy.
4. The existing 166 reference tests pass unchanged.
5. `docs/reference-documentation.md` has a `Refresh order` section stating the
   four-step order.

## 5. Out of scope

- The rest of #532: an index page (item 1), `check` covering reference pages
  (item 2), and page presentation (items 5 to 8). They have no current user;
  a feature-pages follow-up issue holds them.
- Changing the shared `Error::Stale` rendering, or a `refresh` verb.

## 6. Resolved decisions

**D-1 (2026-12-16): the text changes, the shared rendering does not.** The
awkward `expected content-hash` prefix comes from `Error::Stale`'s
`Display`, which every freshness-guarded verb shares and which carried
acceptance greps (151, 145). Reference fills the two halves the way its peers
do, with the drift, and adds the remedy, so the change stays inside 166's
territory.

**D-2 (2026-12-16): no new field on `ReferenceInputs`.** The drift is
carried from the freshness read to the refusal inside the module;
`ReferenceInputs` is a public struct with public fields, and a new field would
break a caller that builds it.

**2026-12-16: ratification.** This pull request flips the spec from
`draft` to `approved`. The flip takes effect only through the owner's
approval of the `review-exception` environment on this pull request's run,
which the gate enforces and which is the ratification of record.
This entry records that mechanism; it is not itself evidence of the
approval.

## Verification

The test target does not exist before the build, so the first command fails
there.

```verify:cli
cargo test -p spec-spine-cli --test reference_stale --locked
cargo test -p spec-spine-core --test reference --locked
cargo test -p spec-spine-cli --test reference --locked
grep -qx '### Refresh order' docs/reference-documentation.md
```
