---
id: "251-the-launcher-runs-no-tracked-engine"
title: "The launcher runs no engine that Git tracks"
status: approved
kind: "tooling"
created: "2026-12-27"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  The launcher of spec 188 uses the engine at `.bin/spec-spine` when the
  repository has one. That directory is for an engine installed on this machine,
  which Git does not track. This spec makes that the rule: the launcher never
  runs a `.bin` engine that Git tracks, for any verb and with or without a lock.
depends_on:
  - "188-a-repository-pin-selects-the-engine"
  - "233-a-launcher-reports-the-trust-it-had"
amends:
  # 3.4 rule 2, the conditions on the project tool directory.
  - "188-a-repository-pin-selects-the-engine"
establishes:
  - { kind: file, path: "crates/spec-spine-launcher/tests/tracked_engine.rs" }
extends:
  - { spec: "188-a-repository-pin-selects-the-engine", unit: { kind: directory, path: "crates/spec-spine-launcher/" }, nature: corrective }
  - { spec: "188-a-repository-pin-selects-the-engine", unit: { kind: file, path: "docs/launcher.md" }, nature: corrective }
---

# 251: The launcher runs no engine that Git tracks

## 1. Purpose

Spec 188 3.4 gives the launcher three places to find the pinned engine. The second
is the project tool directory, `.bin/spec-spine`. It holds an engine that someone
installed on this machine, for example with Statecraft's setup profile, and Git
does not track it.

188 does not say that. It states two conditions on the file, the pinned release and
the lock's digest, and nothing about where the file came from. The owner's decision
of 2026-12-27 adds the missing one.

## 2. Territory

- `crates/spec-spine-launcher/`: the check, and a new test file, `tracked_engine.rs`.
- `docs/launcher.md`: the rule, beside the resolution order.

## 3. Behavior

### 3.1 The rule (amends 188 3.4, rule 2)

The launcher MUST NOT run the engine at `.bin/spec-spine` when Git tracks it. It is
tracked when the repository's index holds any of these:

- the file itself;
- a directory link or a submodule on the way to it, `.bin` included;
- where `.bin` or the file is a link, the file it leads to, or a link on the way
  there, inside the same repository.

Names MUST be compared without regard to case.

A file that Git does not track is accepted under 188's conditions as before, whether
or not it is ignored.

### 3.2 When Git cannot say

The launcher MUST treat the file as tracked when it cannot establish that it is not:
Git is not installed, the directory is not in a Git work tree, or the question fails.

### 3.3 What the launcher does

It MUST refuse, exit 2, and MUST NOT go on to the store. The message MUST name the
file, say that Git tracks it or that Git could not be asked, and name the ways on:
stop tracking the file, or remove it and run `spec-spine launcher install`.

The check comes before the file is run for any purpose, its version included. It
applies to every verb that resolves an engine, `launcher resolve` and
`launcher install` included, and a lock does not change it.

Asking Git MUST NOT start any program that the repository's configuration names.

### 3.4 What does not change

- `SPEC_SPINE_ENGINE`. The person named that file.
- The user store, and the order of the three places.
- `launcher --version` and `launcher --help`, which resolve nothing.
- A repository with no `.bin/spec-spine`. It needs no Git.
- The report of `launcher resolve --json`. The refusal is an `error` of kind
  `refused`, as for 188's other refusals.

### 3.5 Cases

| `.bin/spec-spine` | Required behavior |
|---|---|
| Untracked, ignored or not | Runs, under 188's conditions |
| Tracked | Refused, exit 2; the file is not run |
| Tracked, and it matches the lock | Refused, exit 2; the file is not run |
| Tracked under another case of the name | Refused, exit 2 |
| `.bin` is a tracked link | Refused, exit 2 |
| An untracked link to a tracked file of the repository | Refused, exit 2 |
| Present, outside a Git work tree | Refused, exit 2; the message says Git could not be asked |
| Tracked, and `SPEC_SPINE_ENGINE` is set | The override runs |
| Tracked, and the store holds the pinned release | Refused, exit 2 |

## 4. Out of scope

- Shipping the launcher through any channel (188 section 4).
- The engine, the managed gate and this repository's hooks.

## 5. Decisions

**D-1 (2026-12-27, owner): the rule.** The launcher never runs a `.bin` engine that
Git tracks. The launcher stays unpublished.

**D-2 (2026-12-27): refused, not skipped.** 188 D-13 (a) refuses a tool directory
engine that fails its conditions, because a wrong file there is worth hearing about.
This is one more condition on the same file.

**D-3 (2026-12-27): outside a Git work tree the file is refused.** An unpacked
archive cannot show which of its files were installed on this machine. Its user can
name the engine with `SPEC_SPINE_ENGINE` or use the store. The cost is that a
checkout without Git can no longer use `.bin`.

**D-4 (2026-12-27): a lock does not lift the rule.** The lock is a file of the same
repository, so it says nothing about who installed the engine.

**D-5 (2026-12-27): names are compared by the launcher.** Git ignores case for ASCII
letters only, and a file system can treat other letters as equal too. So the launcher
reads the names in the index and compares them itself. The cost is one listing of the
index, and only in a repository that has `.bin/spec-spine`.

**D-6 (2026-12-27): a name that cannot be compared is refused.** Where a link leads
through a name of the repository that is not plain ASCII, the index may hold the same
name in another Unicode form. That is 3.2's case, Git cannot say. A repository that
itself lies under such a name is not affected.

**2026-12-27: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The first command fails before the build, because its test file does not exist.

```verify:cli
cargo test -p spec-spine-launcher --locked --test tracked_engine
cargo test -p spec-spine-launcher --locked
grep -qF 'Git tracks' docs/launcher.md
```
