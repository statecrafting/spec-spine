---
id: "260-system-files-are-never-hashed"
title: "System files are never hashed"
status: draft
kind: "tooling"
created: "2027-01-01"
summary: >
  `[index] extra_hashed_inputs` hashes every file on disk that a pattern matches, tracked
  by git or not. On macOS and Windows the system writes files of its own into folders
  that people open, so a wide pattern makes a fresh index read as stale on one machine
  and not on another. This spec keeps three fixed file names out of the hashes those
  patterns feed: `.DS_Store`, `Thumbs.db` and `desktop.ini`.
implementation: pending
owner: "The spec-spine Authors"
risk: high
depends_on:
  - "004-codebase-index"
  - "011-index-hash-slices"
  - "050-claimed-but-unwitnessed"
  - "070-an-authority-snapshot-says-what-it-read"
  - "071-a-change-is-classified-under-the-bases-rules"
  - "141-a-governance-edit-rewrites-one-file"
amends:
  # 3.5: the content hash covers every file that `extra_hashed_inputs` matches.
  - "004-codebase-index"
  # 3.2: a slice's hash covers every file that its patterns match.
  - "011-index-hash-slices"
  # 3.2: the `L-008` message names a pattern as one of two remedies, for every path.
  - "050-claimed-but-unwitnessed"
  # 3.2: `governanceInputs` lists every match.
  - "070-an-authority-snapshot-says-what-it-read"
  # 3.3: a path is `policy` when a pattern matches it.
  - "071-a-change-is-classified-under-the-bases-rules"
  # 3.2: the inputs record has one entry for each match.
  - "141-a-governance-edit-rewrites-one-file"
amends_sections: ["3.2", "3.3", "3.5"]
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/system_files.rs", planned: true }
---

# 260: System files are never hashed

## 1. Purpose

`[index] extra_hashed_inputs` names governance files by pattern. Each file on disk that a
pattern matches gets an entry in `codebase-index/inputs.json` (spec 141), whether git
tracks the file or not. The library cannot ask git, because it reads only the
configuration and the files.

macOS writes `.DS_Store` into a folder when someone opens it in the Finder. Windows
writes `Thumbs.db` and `desktop.ini`. Nobody authors these files, and most repositories
ignore them in git. With the pattern `docs/**/*`, opening `docs/` in the Finder is
enough. With 0.36.0, on a small repository whose index is fresh:

| Step | `spec-spine check` |
|---|---|
| `docs/.DS_Store` appears | exit 1, `modified inputs.json (docs/.DS_Store added)` |
| `index` is run and its result committed; the file is absent on the next machine | exit 1, `modified inputs.json (docs/.DS_Store removed)` |

The second case is the worse one. The author sees a fresh tree, and CI refuses it.
rustev has such a pattern, `docs/**/*`, and such a file.

Spec 050 tells adopters to keep their patterns narrow. That stays good advice. It does
not help a repository that wants every file under `docs/` recorded.

## 2. Territory

- **`crates/spec-spine-cli/tests/system_files.rs`** (new, planned): the tests.
- The build also changes the five places in the core that read these patterns to decide
  what is hashed (`shard.rs`, `index.rs` twice, `snapshot.rs`, `delta.rs`), the `L-008`
  message in `lint.rs`, and the documentation. The build adds those edges. A draft that
  claimed shared files would hold up other changes to them.

## 3. Behavior

### 3.1 The list

A **system file** is a file whose own name, the last part of its path, is one of these
three. ASCII letter case is ignored.

- `.DS_Store`
- `Thumbs.db`
- `desktop.ini`

The list is fixed in the library. No configuration key adds to it or takes from it. A
change to it is a change to what is hashed, so it needs a spec.

### 3.2 What they are left out of

A system file MUST NOT contribute to any hash or record that is built from the files a
configured pattern matches:

1. `codebase-index/inputs.json`, and through it the aggregate `contentHash` (amends 004
   3.5 and 141 3.2);
2. the hash of an `[index.slices]` slice (amends 011 3.2);
3. `governanceInputs` in a snapshot, both `paths` and `hash` (amends 070 3.2);
4. the `policy` class of `delta`, which holds exactly the paths whose edit moves the
   ledger (amends 071 3.3).

This holds when git tracks the file, and when a pattern names it exactly.

### 3.3 A claimed system file (amends 050 3.2)

A spec can claim a system file by name. No hash covers such a claim, so spec 050's
predicate MUST report it as unwitnessed, and `L-008` follows from that. Spec 050 3.2 has
the message name a pattern as one of its remedies. For a system file the message MUST NOT
suggest a pattern in `extra_hashed_inputs`, which would change nothing. It MUST say that
the file is never hashed, and that the remedies are to drop the claim or to list the path
in `[lint] unwitnessed_allowed`.

### 3.4 What does not change

- **Matching.** What a pattern matches is the same. `[coverage] governed_scope` uses the
  same patterns to decide what is judged, not what is hashed, so a system file inside it
  is still judged.
- **An attestation of a claimed folder** still covers every file in it, as spec 066 D-2
  decided. That record is made on demand and never committed, and it answers what the
  folder holds.
- **`L-010`** reads the form of a pattern and not its matches.
- **Schema versions.** No record gains, loses or renames a member.

## 4. What an upgrade changes

**A repository whose committed `inputs.json` has no system file sees no difference.**
Every emitted byte is the same. This is the ordinary case, because CI checks out a tree
without them.

**A repository that did commit such an entry sees it go once.** After it moves its pin:

1. `check` reports the index as stale, exit 1, and names the entry as removed:
   `modified inputs.json (docs/.DS_Store removed)`. A slice that had hashed one is stale
   in the same way.
2. `spec-spine index` rewrites `inputs.json` without the entry, and `slices.json` when a
   slice is affected. No shard changes. Both belong in the commit that moves the pin,
   where `index` runs anyway.
3. The aggregate `contentHash` changes, because it folds that record. An attestation or a
   snapshot made before the upgrade records the old value, so comparing it with the new
   tree reports a difference. It remains a true record of what it read. Make a new one
   after the upgrade.

**A repository where a spec claims one of the three files by name gets an `L-008`
warning**, if a pattern hashed that file before. `lint --fail-on-warn` then refuses. The
two remedies are those of 3.3: drop the claim, or list the path in `[lint]
unwitnessed_allowed`.

The release notes MUST say all of this. So MUST `docs/adoption-guide.md`, in a section of
its own with the heading `Upgrading: system files are never hashed`, which names the three
files and both remedies. `docs/configuration.md` MUST name the three files where it
explains `extra_hashed_inputs`.

While two machines run different releases, they can still disagree about such a file. An
exact `required_version` prevents that.

## 5. Out of scope

- **Asking git.** A file's ignored or tracked state is not in the configuration or the
  files, and the library reads nothing else.
- **A configurable list.** A repository that must leave out a file of its own writes a
  narrower pattern.
- **Files that editors and tools leave behind**, such as swap files and caches. No short
  list of names covers them, and some are authored in other repositories.
- **AppleDouble files** (`._name`). They are a family of names, not a fixed name.
- **Removing the files**, or warning about them.

## 6. Resolved decisions

**D-1 (2027-01-01): a fixed list, not a key.** A key would have to be set in every
repository that has the problem, and most learn of it from a refusal in CI. What is
hashed must also follow from the release and the configuration alone, so a reader of
either can tell.

**D-2 (2027-01-01): letter case is ignored.** Windows and, by default, macOS treat
`desktop.ini` and `Desktop.ini` as one file, and both spellings occur.

**D-3 (2027-01-01): also when the file is tracked or named exactly.** An exception would
need git, or would make the answer depend on how a pattern is written. Nothing these
three files hold is governance.

**D-4 (2027-01-01): this does not reverse spec 066 D-2.** That decision refused to leave
such files out of an attestation of a claimed folder. It gave its reason in the same
place: the warning about machine dependence concerns `extra_hashed_inputs`, whose hashes
are committed. This spec acts on that list only.

## Verification

```verify:cli
# 3.2: a system file changes no record, slice, snapshot or delta class; an ordinary file still does.
sh -c 'cargo test -p spec-spine-cli --locked --test system_files -- --exact a_system_file_leaves_the_index_fresh a_system_file_leaves_a_slice_fresh a_system_file_is_not_a_governance_input a_system_file_is_not_policy a_tracked_or_exactly_named_system_file_is_left_out_too letter_case_is_ignored a_file_with_a_similar_name_is_still_hashed 2>&1 | grep -q "test result: ok. 7 passed; 0 failed"'
# 3.3, 3.4 and 4: the L-008 remedy, the governed scope, the attestation, and the upgrade of a record that holds an entry.
sh -c 'cargo test -p spec-spine-cli --locked --test system_files -- --exact l008_offers_no_pattern_for_a_system_file a_system_file_in_the_governed_scope_is_still_judged an_attested_folder_still_covers_a_system_file a_committed_entry_is_reported_as_removed_and_goes_once 2>&1 | grep -q "test result: ok. 4 passed; 0 failed"'
# 4: the configuration page names the three files; the guide's section names them and both remedies.
sh -c 'for f in .DS_Store Thumbs.db desktop.ini; do grep -qF "$f" docs/configuration.md || exit 1; done'
sh -c 'S=$(awk "/^#+ /{p=0} /^#+ Upgrading: system files are never hashed\$/{p=1} p" docs/adoption-guide.md); for w in .DS_Store Thumbs.db desktop.ini L-008 "drop the claim" unwitnessed_allowed; do printf "%s\n" "$S" | grep -qF "$w" || { echo "missing: $w"; exit 1; }; done'
```
