---
id: "261-a-release-may-change-what-the-engine-writes"
title: "A release may change what the engine writes"
status: draft
kind: "process"
created: "2027-01-01"
summary: >
  A change to what `compile` or `index` writes for this repository cannot merge today.
  The pinned release judges the committed files and wants the old form; the engine built
  from the tree wants the new one, and spec 247 refuses the difference. This lets such a
  change declare which derived files it rewrites. The committed files keep the old form
  until the release is out, and the change that moves the pin brings the new one.
implementation: pending
owner: "The spec-spine Authors"
risk: high
depends_on:
  - "150-a-change-runs-the-acceptance-it-can-break"
  - "247-a-version-may-run-ahead-of-its-pin"
amends:
  # 3.1 and 3.3: the raised copy may change three files only, and a release that
  # changes what the engine writes is refused until a spec decides how it moves.
  # 3.5: what only the owner merges.
  - "247-a-version-may-run-ahead-of-its-pin"
amends_sections: ["3.1", "3.3", "3.5"]
references:
  - { unit: { kind: file, path: "scripts/candidate-view.sh" }, role: "the script that raises the pin in a disposable copy; the build changes it" }
  - { unit: { kind: file, path: "scripts/verify-sweep.sh" }, role: "the sweep that runs in the raised copy; the build changes it" }
  - { unit: { kind: file, path: "docs/releasing.md" }, role: "the runbook; the build changes it" }
---

# 261: A release may change what the engine writes

## 1. Purpose

Two engines judge this repository while a release is in flight:

- **the pinned release** judges the committed tree, in the `governance` job;
- **the engine built from the tree** judges a disposable copy whose pin is raised to the
  package version, which `scripts/candidate-view.sh` makes (spec 247).

Spec 247 lets the raised copy differ from the commit in three files only. A change to
what `compile` or `index` writes differs in more. A new schema version restamps every
shard, and a new member can rewrite any of them. Committing the new form does not help:
the pinned release then reports the committed tree as stale.

Spec 247 3.3 refuses this on purpose and leaves the answer to a later spec. Spec 163 D-9
had an answer, to hold the change back until the pin moved. That no longer works. The pin
names an exact release, so that release must already write the new form when the pin
reaches it, and the change must be on `main` before the release is tagged.

No such change is waiting. This spec exists so that the first one is not held up by it.

## 2. Territory

This draft claims no file. The build changes, and declares edges for:

- `scripts/candidate-view.sh` and its cases in `scripts/test-candidate-view.sh`;
- `scripts/verify-sweep.sh` and `scripts/test-verify-sweep.py`;
- `docs/releasing.md` and the owner's list in `AGENTS.md`.

`scripts/candidate-rewrites.json` exists only while a declared change is in flight, so no
spec claims it ahead of time. The change that adds it claims it, and the change that
removes it drops the claim.

## 3. Behavior

### 3.1 The route

1. The version moves, as today. The pin stays on the release before it.
2. The change that alters what the engine writes merges with a declaration (3.2). It does
   **not** commit the rewritten files. The committed tree stays in the form that the
   pinned release writes, and that release goes on judging it.
3. The release is tagged on `main` and published, as today.
4. The change that moves the pin regenerates both trees with the released engine, commits
   every rewritten file, and deletes the declaration.

Several changes of this kind can share one release. They share one declaration.

### 3.2 The declaration

`scripts/candidate-rewrites.json`:

```json
{
  "version": "0.37.0",
  "rewrites": [
    { "path": "spec-registry/by-spec/", "change": "modified", "spec": "NNN-slug" },
    { "path": "codebase-index/new.json", "change": "added", "spec": "NNN-slug" }
  ]
}
```

- `version` is the package version the declaration is for.
- `path` is relative to the derived directory. With a trailing `/` it names every file
  below that folder, otherwise one file.
- `change` is `modified`, `added` or `removed`. `added` and `removed` MUST name one file.
- `spec` is the spec that requires the change.

It MUST NOT name a path outside the derived directory, or the derived directory itself.

### 3.3 What the raised copy accepts (amends 247 3.1 and 3.3)

With a declaration for the package version, `candidate-view.sh` MUST accept, besides the
three files of spec 247, exactly the changes that the declaration covers. Any other
changed file is refused as before: exit 1, with the files named.

Every entry MUST be used. An entry that no changed file matches is refused, exit 1, so a
declaration cannot be wider than the change needs.

The script prints, for each entry, how many files it covered. The sweep's report carries
that statement where it already carries the view's.

It MUST refuse with exit 2, and change nothing, when:

1. the declaration does not parse, has a member not listed in 3.2, or breaks a rule
   there;
2. its `version` is not the package version;
3. it is present while the pin equals the package version. A declaration that outlives
   its release stops the change that moves the pin, and not the next release.

Without a declaration nothing in spec 247 changes.

### 3.4 The sweep

`verify-sweep.sh` records the raised copy as a commit in its own worktree. It MUST record
added and removed files too, which a commit of tracked files would leave out.

The files that raising the pin rewrote MUST NOT widen what `--affected-by` selects. They
are in the sweep's own commit and not in the change under test.

### 3.5 Who merges it (amends 247 3.5)

A change that adds or edits `scripts/candidate-rewrites.json` is merged only by the owner,
like a change to `candidate-view.sh`. `AGENTS.md` MUST list it. Deleting it needs no more
than the change that moves the pin.

### 3.6 The runbook

`docs/releasing.md` says today that such a release cannot take this route and must be
settled first. It MUST describe the four steps of 3.1 instead.

## 4. Consequences

- **A stale shard is caught in one place.** In the raised copy a declared folder can also
  hide a shard that was stale before. The pinned release still refuses it, because the
  `governance` job checks the committed tree on every pull request and in the merge queue.
- **The change that moves the pin is large**, up to two files for each spec. All of it is
  generated, and the gate compares each file with what the released engine writes.
- **Between the merge and the pin, readers of the committed tree see the old form.** That
  is what the pinned release writes, so nothing in the repository disagrees.
- **Adopters are not affected.** They move a pin and regenerate, as for every release.

## 5. Out of scope

- A new configuration key or front matter key. The pinned release refuses one it does not
  know, so this repository can use it only after the pin has moved.
- A change to a schema's MAJOR version. It can use this route for the files, but what an
  old reader does with them needs its own spec.
- A mechanical guard for 3.5. Spec 247 has none for its script either.

## 6. Resolved decisions

**D-1 (2027-01-01): a declaration, not a wider rule.** Accepting every derived change
would be simpler. It would also accept one that nobody meant, and that is the case the
three-file rule was written for.

**D-2 (2027-01-01): the committed tree keeps the old form.** The alternative is to commit
the new form and let the pinned release be wrong for a while. Then no released engine
would judge `main`.

**D-3 (2027-01-01): a file, not front matter.** The view runs before any engine has read
the tree, and it is a shell script. The `spec` member names the reason.

**D-4 (2027-01-01): the declaration goes when the pin moves.** One left behind would
carry its permission into a release nobody looked at.

## Verification

```verify:cli
# 3.3: what a declaration admits, what it does not, and each refusal.
cargo build --release --locked -p spec-spine-cli
sh -c 'O="$(mktemp)" || exit 1; trap "rm -f \"$O\"" EXIT; bash scripts/test-candidate-view.sh "$(cargo metadata --no-deps --format-version 1 | python3 -c "import json,sys; print(json.load(sys.stdin)[\"target_directory\"])")/release/spec-spine" > "$O" 2>&1; rc=$?; r=0; for t in "a declared rewrite is accepted" "a declared new file is accepted" "a declared removal is accepted" "a rewrite beyond the declaration is refused" "an unused entry is refused" "a declaration for another version is refused" "a declaration left after the pin moved is refused" "a declaration that does not parse is refused" "a path outside the derived directory is refused"; do grep -qx "ok   $t" "$O" || { echo "missing or failed: $t"; r=1; }; done; [ "$rc" -eq 0 ] && [ "$r" -eq 0 ]'
# 3.4: added and removed files are in the swept commit, and the rewrite widens no selection.
sh -c 'O="$(mktemp)" || exit 1; trap "rm -f \"$O\"" EXIT; python3 scripts/test-verify-sweep.py > "$O" 2>&1; rc=$?; r=0; for t in test_a_declared_rewrite_is_swept_whole test_a_declared_rewrite_widens_no_selection; do grep -q "^$t .* ok$" "$O" || { echo "missing or failed: $t"; r=1; }; done; [ "$rc" -eq 0 ] && [ "$r" -eq 0 ]'
# 3.5, 3.6: the owner's list and the runbook.
grep -q 'scripts/candidate-rewrites.json' AGENTS.md
grep -q 'scripts/candidate-rewrites.json' docs/releasing.md
```
