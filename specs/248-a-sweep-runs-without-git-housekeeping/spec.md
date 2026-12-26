---
id: "248-a-sweep-runs-without-git-housekeeping"
title: "A sweep runs without Git's background housekeeping"
status: approved
kind: "process"
created: "2026-12-26"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  After a commit, Git may start its housekeeping in the background, and it goes on
  writing under `.git` for a moment. An acceptance block that commits in a scratch
  repository and then deletes it can meet that writer and fail, though nothing it
  asserts is wrong. The 0.34.0 release sweep lost spec 141 that way. The sweep now
  runs every block with that housekeeping off.
depends_on:
  - "089-nothing-reruns-a-merged-acceptance"
extends:
  # 3.1: the environment the blocks run in.
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/verify-sweep.sh" }, nature: corrective }
  # 3.3: its regressions.
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/test-verify-sweep.py" }, nature: additive }
---

# 248: A sweep runs without Git's background housekeeping

## 1. Purpose

The full release sweep before 0.34.0 ended NOT CLEAN on one implemented spec. Command
8 of spec 141 copies the tree into a scratch repository, commits, runs `index`, and
deletes the copy. The deletion failed with `.git: Directory not empty`. Three
further sweeps of 141 on the same tree and three traced runs of the command passed.

`git commit` starts `git maintenance run --auto --detach`. For a repository of this
size Git 2.54 then repacks. Watching `.git` in a copy of this tree for four seconds
after the commit returned, six times each way:

| Housekeeping | Files created after the commit returned | Last write |
|---|---|---|
| default | 11 to 13 | 0.8 to 1.4 s |
| off | none | none |

So a process is writing where the block deletes. That this is what failed in the
release sweep is inferred: its log has the error and no process list.

Other blocks commit in scratch repositories too, so the sweep is where to fix it.

## 2. Territory

- **`scripts/verify-sweep.sh`** (089's): the two settings.
- **`scripts/test-verify-sweep.py`** (089's): the regressions.

Spec 141's block does not change.

## 3. Behavior

### 3.1 The settings

`verify-sweep.sh` MUST run every block with `gc.auto` at `0` and `maintenance.auto` at
`false`. It passes them through Git's environment (`GIT_CONFIG_COUNT`), after any
settings its caller passes the same way, which stay in force. It writes no
configuration file, in the repository or outside it.

This changes no outcome a block asserts: the two settings govern only when Git
repacks. A block that sets either one for its own command line keeps its own value.

### 3.2 What it does not reach

A block run by `spec-spine verify` alone, outside the sweep, runs as before.

### 3.3 Tests

`scripts/test-verify-sweep.py` MUST show a block that reads both settings, reads a
setting of the caller's, and commits without starting a maintenance process; and that a
`GIT_CONFIG_COUNT` that is not a number stops the sweep before a block runs.

## 4. Out of scope

- The engine: `verify` sets no Git configuration.
- Retrying a failed block. A retry would hide a real failure as well.

## 5. Decisions

**2026-12-26: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
cargo build --release --locked
# 3.1 and 3.3: red before this spec, when no such case or setting exists.
sh -c 'O="${TMPDIR:-/tmp}/ss248.out"; python3 scripts/test-verify-sweep.py > "$O" 2>&1; rc=$?; r=0; for t in test_a_block_runs_without_background_housekeeping test_a_malformed_git_config_count_is_refused; do grep -q "^$t .* ok$" "$O" || { echo "missing or failed: $t"; r=1; }; done; rm -f "$O"; [ "$rc" -eq 0 ] && [ "$r" -eq 0 ]'
```
