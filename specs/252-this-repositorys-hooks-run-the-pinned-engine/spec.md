---
id: "252-this-repositorys-hooks-run-the-pinned-engine"
title: "This repository's hooks run the pinned engine"
status: approved
kind: "tooling"
created: "2026-12-27"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  The four session hooks and the commit hook take the first engine they find: an
  override, the repository's own build, then `PATH`. None compares it with the
  release the repository pins, so a machine whose `PATH` holds another release
  has its commits and pull requests refused. Where the pin is exact, the hooks
  take the first engine that reports it, look in `.bin/` as well, and name
  each one they pass over.
depends_on:
  - "093-the-harness-this-repository-runs"
  - "094-one-gate-and-the-boundaries-it-holds"
  - "247-a-version-may-run-ahead-of-its-pin"
amends:
  # 093 3.12 and 094 4.2: the order in which a hook looks for the engine.
  - "093-the-harness-this-repository-runs"
  - "094-one-gate-and-the-boundaries-it-holds"
establishes:
  - { kind: file, path: ".githooks/pinned-engine.sh" }
  - { kind: file, path: "crates/spec-spine-core/tests/hook_engine.rs" }
extends:
  - { spec: "093-the-harness-this-repository-runs", unit: { kind: file, path: ".claude/settings.json" }, nature: corrective }
  - { spec: "093-the-harness-this-repository-runs", unit: { kind: file, path: "crates/spec-spine-core/tests/harness_hooks.rs" }, nature: corrective }
  - { spec: "094-one-gate-and-the-boundaries-it-holds", unit: { kind: file, path: ".githooks/pre-commit" }, nature: corrective }
---

# 252: This repository's hooks run the pinned engine

## 1. Purpose

A hook that judges this repository runs `spec-spine check` with an engine it finds
itself. Specs 093 3.12 and 094 4.2 give the order: `$SPEC_SPINE_BIN`, the
repository's own release build, then `PATH`. Nothing compares what it finds with
`[meta] required_version`.

The engine compares it, after it has started, and refuses. A commit or a pull
request is then stopped because of the machine and not because of the change. It
happens to anyone whose `PATH` holds another release. Since spec 247 it also happens
to anyone who has built the tree, because the version of `main` can be ahead of its
pin for a whole cycle. The pinned engine is in `.bin/` by then, and no hook looks
there.

The owner decided on 2026-12-27 that the hooks use the pinned version.

## 2. Territory

- `.githooks/pinned-engine.sh`, new: the choice, in one place.
- `.githooks/pre-commit` and the four hooks of `.claude/settings.json`: they ask it.
- `crates/spec-spine-core/tests/hook_engine.rs`, new, and one line of
  `harness_hooks.rs` (D-3).

## 3. Behavior

### 3.1 The order for an exact pin (amends 093 3.12 and 094 4.2)

`$SPEC_SPINE_BIN` stays first and is used as given. After it, where
`required_version` is `=X.Y.Z`, a hook MUST take the first of these that reports
`X.Y.Z`:

1. `<root>/target/release/spec-spine`;
2. `<root>/.bin/spec-spine`;
3. `spec-spine` on `PATH`.

Each one it passes over MUST be named on stderr with the reason. Where the pin is
absent or not exact, the order of 093 3.12 is unchanged.

### 3.2 No engine reports the pin

The hook runs the first one that may run, as it did before. That engine refuses the
pin, and the hook reports the refusal. The message names the pinned release and
where to install it.

### 3.3 An engine Git tracks is not run

An engine at either place inside the repository MUST NOT be run, not even for its
version, when Git tracks it or cannot say. Names are compared without regard to
case, and links are followed. Spec 251 states the same rule for the
launcher.

When only such engines are found, the pull request hook and the commit hook MUST
refuse and say that nothing was judged. The hooks that only advise say that no engine
was found.

### 3.4 What does not change

What each hook does with the engine's answer, and what the hooks do when no engine
exists at all.

## 4. Out of scope

- The managed gate and its installer, which Statecraft renders.
- Other repositories. The hooks they hold are Statecraft's to deliver (spec 092).
- Keeping several releases side by side (spec 188).

## 5. Decisions

**D-1 (2026-12-27): a script, not a fifth copy.** The five hooks each hold the old
order as text. The new rule is longer, so it is one file that all five run. The old
order stays in each as what happens without an exact pin.

**D-2 (2026-12-27): the repository's own build stays before `.bin/`.** 093 3.12 says
a repository that builds its engine is governed by the one it builds. That holds
whenever the build reports the pin.

**D-3 (2026-12-27): the script is found through the session's project.** The pull
request hook acts on the repository the command names, which may be another checkout.
It runs the script of the project whose hooks it belongs to, and passes the other
repository as an argument. The test that kept `CLAUDE_PROJECT_DIR` out of that hook
will allow this one use.

**D-4 (2026-12-27): a name that cannot be compared is not run.** Where a link leads
through a name of the repository that is not plain ASCII, the index may hold the same
name in another Unicode form. That is "cannot say" of 3.3.

**D-5 (2026-12-27): the advisory hooks add the reason.** With the statement that 3.3
asks for, they say that Git tracks the only engine there is, because the way on is
then another than for a missing one.

**2026-12-27: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The first command fails before the build, because its test file does not exist.

```verify:cli
cargo test -p spec-spine-core --locked --test hook_engine
cargo test -p spec-spine-core --locked --test harness_hooks
cargo test -p spec-spine-core --locked --test commit_boundary --test reader_identity
sh -n .githooks/pinned-engine.sh
```
