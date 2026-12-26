---
id: "247-a-version-may-run-ahead-of-its-pin"
title: "A version may run one release ahead of its pin"
status: approved
kind: "process"
created: "2026-12-26"
implementation: complete
owner: "The spec-spine Authors"
risk: high
summary: >
  A release moved the package version and the engine pin in one change, so the gate
  needed the release before that change could merge. The gate now accepts a released
  engine only when it was built from a commit on `main`, so that change can never
  pass. This lets the version merge first and the pin follow once the release is
  published. While the two differ, checks that run the engine built from the tree
  judge a disposable copy with the pin raised, within fixed limits, and the pinned
  release still judges the committed tree.
depends_on:
  - "156-statecraft-profile-10-governs-this-repository"
  - "208-the-0-32-0-release-moves-the-pin"
  - "218-the-carried-block-asserts-agreement"
amends:
  # 156 3.3: a version bump MUST update the pin in the same change.
  - "156-statecraft-profile-10-governs-this-repository"
  # 208 3.1 and 3.2: one version and one pin, and the release before the merge.
  - "208-the-0-32-0-release-moves-the-pin"
  # 218 3.1 and 3.3: the pin and its record equal the package version.
  - "218-the-carried-block-asserts-agreement"
amends_sections: ["3.1", "3.2", "3.3"]
establishes:
  - { kind: file, path: "scripts/candidate-view.sh" }
  - { kind: file, path: "scripts/test-candidate-view.sh" }
extends:
  # 3.4: where the built engine runs.
  - { spec: "156-statecraft-profile-10-governs-this-repository", unit: { kind: file, path: ".github/workflows/spec-spine-required.yml" }, nature: corrective }
  - { spec: "156-statecraft-profile-10-governs-this-repository", unit: { kind: section, file: ".github/workflows/determinism.yml", anchor: "jobs.emit" }, nature: corrective }
  - { spec: "099-a-merged-acceptance-is-asked-again", unit: { kind: file, path: ".github/workflows/acceptance.yml" }, nature: corrective }
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/verify-sweep.sh" }, nature: corrective }
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/test-verify-sweep.py" }, nature: additive }
  # 3.5 and 3.6: who merges the script, and what a session does meanwhile.
  - { spec: "093-the-harness-this-repository-runs", unit: { kind: file, path: "AGENTS.md" }, nature: additive }
  - { spec: "105-governed-scope-is-enabled-here", unit: { kind: file, path: "CLAUDE.md" }, nature: corrective }
  - { spec: "006-distribution", unit: "docs/releasing.md", nature: corrective }
references:
  - { unit: { kind: file, path: "scripts/statecraft/install-spec-spine.sh" }, role: "the managed installer whose check on the build commit this answers, unchanged" }
  - { unit: { kind: file, path: ".github/workflows/affected-acceptance.yml" }, role: "the merge queue's sweep, which reaches the view through verify-sweep.sh, unchanged" }
  - { unit: { kind: file, path: "CODEOWNERS" }, role: "already names the owner for scripts/, unchanged" }
---

# 247: A version may run one release ahead of its pin

## 1. Purpose

Spec 208 3.2 tags a release at the head of the change that moves the version and the
pin, publishes it, and merges that change afterwards. The gate installs the pinned
release, so the release had to exist first.

Since setup profile revision 49 the managed installer also asks where a released
engine was built: its build commit must be on spec-spine's `main`. A release tagged
on an unmerged change is not, until that change merges, and that change cannot merge
until the gate has used the release. 0.34.0 met this on 2026-12-25. It is published
on every channel, and the change that carries it cannot pass.

The installer's rule is right. The order is what has to change: the version merges,
the release is tagged on `main`, and the pin follows.

## 2. Territory

- **`scripts/candidate-view.sh`**, new: raises the pin in a disposable checkout.
- **`scripts/test-candidate-view.sh`**, new: its cases.
- **`scripts/verify-sweep.sh`** and **`scripts/test-verify-sweep.py`**: the sweep uses
  it.
- **`spec-spine-required.yml`**, **`determinism.yml`**, **`acceptance.yml`**: the jobs
  that run the engine built from the tree use it.
- **`docs/releasing.md`**, **`AGENTS.md`**, **`CLAUDE.md`**: the order of a release, and
  what a session does while one is in flight.

No engine source, managed script or configuration changes.

## 3. Behavior

### 3.1 The rule (amends 156 3.3, 208 3.1 and 3.2, 218 3.1 and 3.3)

The package version and the exact engine pin agree, except while one release is in
flight. Then the pin names the release immediately before the package version, and
nothing else. The version change merges first; the pin moves in its own change after
that release is published on every channel. While they differ, a check that runs the
engine built from the tree judges a disposable copy whose pin is raised to the package
version, and refuses if raising it changes any file beyond the pin, its environment
record and the governed-input record. The pinned released engine judges the committed
tree throughout.

`pins.spec_spine` in `.statecraft/environment.json` moves with the pin, not with the
version.

### 3.2 The view

`scripts/candidate-view.sh <engine>` runs in a checkout nobody works in. It commits
and pushes nothing.

It does nothing, and exits 0, when `spec-spine.toml` states no exact pin or the pin
equals the root `Cargo.toml` version. The engine's own pin check then stands.

Otherwise it raises `required_version` and `pins.spec_spine` to the package version
and runs the engine's `compile` and `index`.

### 3.3 What it refuses

Exit 2, with the tree untouched:

1. the pin is not the release immediately before the version. A pin ahead of the
   version and a pin two or more releases behind it are both this case. Releases are
   read from the `vX.Y.Z` tags, so a checkout without tags refuses;
2. the engine does not report the package version, or does not answer;
3. the tree has a change that is not committed, an untracked file included;
4. the package version is not `X.Y.Z`;
5. `.statecraft/environment.json` is missing, or does not record the pin as
   `pins.spec_spine`.

Exit 1, when the engine fails to compile or index the raised tree, or when it then
changes anything but exactly these three files:
`spec-spine.toml`, `.statecraft/environment.json` and
`.statecraft/derived/codebase-index/inputs.json`. A stale committed shard is this case,
so the view cannot repair a tree on its way to being judged.

A release that changes what the engine writes for this repository, a schema version
included, is also this case, and it is refused on purpose. No such release is in
flight. How one moves is decided when it comes, by a spec.

### 3.4 Where it runs

| Check | What the view covers |
|---|---|
| `spec-spine-required`, self-governance | `gate.sh governance` and `couple` with the built engine |
| `determinism`, all four triples | the trees that are digested: the ones this version writes with its own pin |
| `verify-sweep.sh`, in the merge queue and nightly | the isolated worktree the blocks run in |
| `acceptance`, on a push | the read that computes the scope |

The sweep records the raised pin as a commit in its own worktree, which no branch
names. The `--affected-by` selection reads that commit, and a block that leaves the
tree dirty is restored to it. The report states the revision asked for and, when the
pin was raised, `candidateView` with the statement the view printed and the commit
swept (report schema 1.4.0, additive).

The `governance` and `preflight` jobs do not change. They run the pinned release on
the committed tree.

### 3.5 Who merges it

A change to `scripts/candidate-view.sh` is merged only by the owner, like a change to a
workflow file: it decides what the checks above look at, and it is read from the change
under test. `AGENTS.md` MUST list it among the owner's decisions.

### 3.6 Working while a release is in flight

An engine built from the tree refuses the repository, so a session uses the pinned one
in `.bin/`. `AGENTS.md` and `docs/releasing.md` MUST say so. The hooks and the
`Makefile` do not change.

### 3.7 Tests

`scripts/test-candidate-view.sh <engine>` builds its repositories with the engine it is
given. It MUST have a case for each refusal in 3.3, for both ways of 3.2 doing nothing,
and for the raised tree being, byte for byte, the tree at the version. `determinism`
MUST run it on every triple before using the view, because a change whose pin equals its
version exercises nothing else.

`scripts/test-verify-sweep.py` MUST cover a revision one release ahead (swept in the
view, restored to it, reported), its `--affected-by` selection, a revision the view
refuses (exit 3, no block run) and a pin equal to the version (no `candidateView`).

## 4. Consequences

- `main` can hold a version one release ahead of its pin, between two merges. Spec
  218's equality is then proved in the view and not on the committed tree.
- A second bump cannot pass until the pin has moved.
- Other changes can merge in that window. Their checks use the view too.
- The digests `determinism` compares in that window are of the view's trees.
- A tag shows that a release was cut, not that it was published. The pinned engine is
  installed by its own checks, which do establish that.

## 5. Out of scope

- The installer and its rule about the build commit.
- A mechanical guard for 3.5. `CODEOWNERS` already names the owner for `scripts/`, as it
  does for workflows. The managed gate has no class for either.
- The local hooks and the `Makefile`.

## 6. Decisions

**D-1 (2026-12-25, owner): CI accepts a version one release ahead of its pin.** Chosen
over widening the installer's rule, with the design confirmed before it was built.

**D-2 (2026-12-26): spec 156 3.3 is amended too.** It says a version bump MUST update
the pin in the same change, which 3.1 contradicts as plainly as it does 208.

**D-3 (2026-12-26): no exact pin means nothing to do.** The sweep runs on fixtures and
on revisions from before the pin was exact. The view has nothing to raise there, and
refusing would take from the sweep something it can do.

**D-4 (2026-12-26): the view compares what git reports, not a diff.** A file the engine
adds is untracked, and a diff of tracked files would not show it.

**D-5 (2026-12-26): the cases run in `determinism`.** It is the one job that already
builds the engine on Linux, macOS and Windows, and the view runs on all of them.

**2026-12-26: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# 3.2, 3.3: every refusal, both ways of doing nothing, and the raised tree.
cargo build --release --locked -p spec-spine-cli
bash scripts/test-candidate-view.sh "$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/release/spec-spine"
# 3.4: the sweep judges, selects, restores and reports in the view.
sh -c 'O="${TMPDIR:-/tmp}/ss247.out"; python3 scripts/test-verify-sweep.py > "$O" 2>&1; rc=$?; r=0; for t in test_a_version_one_release_ahead_is_swept_in_the_candidate_view test_affected_by_selects_in_the_candidate_view test_a_revision_the_view_refuses_is_not_swept test_a_pin_equal_to_the_version_reports_no_view; do grep -q "^$t .* ok$" "$O" || { echo "missing or failed: $t"; r=1; }; done; rm -f "$O"; [ "$rc" -eq 0 ] && [ "$r" -eq 0 ]'
# 3.4, 3.7: each job that runs the built engine asks for the view first.
grep -q 'sh scripts/candidate-view.sh .bin/spec-spine' .github/workflows/spec-spine-required.yml
grep -q 'bash scripts/test-candidate-view.sh "$BIN"' .github/workflows/determinism.yml
grep -q 'sh scripts/candidate-view.sh "$BIN"' .github/workflows/determinism.yml
grep -q 'sh scripts/candidate-view.sh "$PWD/target/release/spec-spine"' .github/workflows/acceptance.yml
# 3.5, 3.6: the working agreement and the runbook say so.
grep -q 'merging a change to `scripts/candidate-view.sh`' AGENTS.md
grep -q 'A version ahead of its pin (spec 247)' AGENTS.md
grep -q 'The version moves first, without the pin' docs/releasing.md
```
