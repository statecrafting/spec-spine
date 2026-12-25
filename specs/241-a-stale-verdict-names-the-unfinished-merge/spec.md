---
id: "241-a-stale-verdict-names-the-unfinished-merge"
title: "A stale verdict names the unfinished merge behind it"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  `resolve-derived` has settled shard conflicts since 0.32.0, and nothing tells
  anyone. Two adopter sessions resolved the same conflicts by hand every day
  and asked for the verb that already existed. The freshness reads now say when
  a stale tree is an unfinished merge and name the verb, and the documentation
  covers it. No verdict, exit code or document shape changes.
depends_on:
  - "062-one-name-one-freshness-verb"
  - "206-a-stopped-merge-regenerates-its-derived-tree"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/unfinished_merge_note.rs" }
extends:
  # 3.1: the note, beside the verb it names.
  - { spec: "206-a-stopped-merge-regenerates-its-derived-tree", unit: "crates/spec-spine-cli/src/cmd_resolve_derived.rs", nature: additive }
  # 3.1: the three reads that print it.
  - { spec: "062-one-name-one-freshness-verb", unit: "crates/spec-spine-cli/src/cmd_check.rs", nature: additive }
  - { spec: "001-compile-registry", unit: "crates/spec-spine-cli/src/cmd_compile.rs", nature: additive }
  - { spec: "004-codebase-index", unit: "crates/spec-spine-cli/src/cmd_index.rs", nature: additive }
  # 3.2: the documentation.
  - { spec: "162-capability-catalog", unit: "docs/cli-reference.md", nature: additive }
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/adoption-guide.md", nature: additive }
---

# 241: A stale verdict names the unfinished merge behind it

## 1. Purpose

When two branches edit one spec, git stops on that spec's shards even where the
`spec.md` merges cleanly. Spec 206 added `resolve-derived` for exactly this, and
it shipped in 0.32.0.

On 2026-12-25 sessions working in aicortex and in statecraft, both on 0.32.0,
each reported these conflicts as their most frequent friction. Each took either
side by hand, recompiled, staged and continued, and each asked for a verb that
does it. Neither knew the verb existed. The reason is not theirs: no message
names it, and neither the command reference nor the adoption guide mentions it.
It appears only in `--help`.

The place a person looks is the freshness read. Over a stopped rebase,
engine 0.33.0 says:

```
spec-registry: STALE
1 stale shard(s):
  modified 001-a.json
codebase-index: STALE (run `spec-spine index`)
```

The remedy it names rewrites the files and stages nothing, so git still calls
them conflicted.

## 2. Territory

- **`crates/spec-spine-cli/src/cmd_resolve_derived.rs`** (206's): the note.
- **`cmd_check.rs`**, **`cmd_compile.rs`**, **`cmd_index.rs`**: one call each.
- **`crates/spec-spine-cli/tests/unfinished_merge_note.rs`** (new): the tests.
- **`docs/cli-reference.md`** and **`docs/adoption-guide.md`**.

## 3. Behavior

### 3.1 The freshness reads name the cause

When `check`, `compile --check` or `index check`, in its text form, reports a
stale tree, and git's index holds unmerged entries under the derived root, the
verb MUST write one line to stderr after its report. The line MUST give the
number of those files and name `spec-spine resolve-derived`, and MUST say that
authored files are resolved and staged first, because the verb refuses before
that (206 3.4).

There MUST be no note in the `--json` form, when the tree is fresh, when git
does not answer, or when the repository root is not the top of the working tree,
where `resolve-derived` refuses.

The exit code, stdout and the lines already printed MUST NOT change.

### 3.2 The documentation covers the verb

`docs/cli-reference.md` MUST have a section for `resolve-derived`: what it does,
the three steps around it, and when it refuses. `docs/adoption-guide.md` MUST
name it where it explains why the derived tree is committed.

## 4. Out of scope

- **Running the verb automatically.** 206 left the act to the person, and a
  freshness read never writes (062).
- **A note from `couple` or `lint`.** Neither reports on the derived tree's
  state for its own sake. `check` is what a person runs next.
- **The merge driver** of 094. It is optional and registered per clone.

## 5. Resolved decisions

**D-1 (2026-12-25): git is asked only when the tree is already stale.** The
passing path, which is what CI runs, spawns nothing new. The library still never
runs git: the note is the CLI's.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the first command fails
there. The second is 206's own suite, which holds the verb the note names.

```verify:cli
cargo test -p spec-spine-cli --test unfinished_merge_note --locked
cargo test -p spec-spine-cli --test resolve_derived --locked
grep -q '^## resolve-derived$' docs/cli-reference.md
grep -q 'spec-spine resolve-derived' docs/adoption-guide.md
```
