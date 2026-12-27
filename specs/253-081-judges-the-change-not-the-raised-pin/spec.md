---
id: "253-081-judges-the-change-not-the-raised-pin"
title: "081's acceptance judges the change, not the raised pin"
status: approved
kind: "test"
created: "2026-12-27"
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "081-coupling-sees-the-change-being-committed"
  - "247-a-version-may-run-ahead-of-its-pin"
amends:
  - "081-coupling-sees-the-change-being-committed"
amends_verification:
  - "081-coupling-sees-the-change-being-committed"
summary: >
  The first command of spec 081's acceptance runs `couple` from the default branch
  to `HEAD`. While a release is in flight, the sweep raises the pin in its own
  worktree and commits that (spec 247 3.4), so `HEAD` holds a pin change that is in
  no pull request and the command refuses it. This spec carries 081's block with
  that command stopping at the commit the sweep was asked for.
---

# 253: 081's acceptance judges the change, not the raised pin

## 1. Purpose

Spec 247 lets the version run one release ahead of the pin. The sweep then raises
the pin in its own worktree and records that as a commit no branch names. The first
command of 081's acceptance judges everything from the default branch to `HEAD`, that
commit included, and finds `spec-spine.toml` and `.statecraft/environment.json`
changed without their owning specs.

Measured on 2026-12-27: with the pin raised, the command exits 1 on `main` alone,
where nothing else has changed. The merge queue removed a change for it that has
nothing to do with 081. The pull request that moved the version passed only because
it edits a spec that owns both files.

## 2. Territory

This spec establishes nothing. It edits 081 only to add spec 082 section 3.4's note
above its block.

## 3. Behavior

### 3.1 081's block is carried

`spec-spine verify 081` MUST run this spec's block, which carries 081's commands
unchanged except the first.

### 3.2 The first command stops at the revision under test

When `HEAD` is the commit the sweep makes for the raised pin, the command MUST judge
the range that ends at its parent, which is the revision the sweep was asked for. In
every other case it MUST judge the range that ends at `HEAD`, as before.

`HEAD` is that commit only when its content is the raise and nothing else. Compared
with its parent it MUST change exactly:

- in `spec-spine.toml`, the one `required_version` line, from the parent's pin to the
  parent's package version;
- in `.statecraft/environment.json`, the one `spec_spine` line, the same way;
- at most one file more, the derived record
  `.statecraft/derived/codebase-index/inputs.json`, which `couple` does not judge.

Its subject MUST also be the one `scripts/verify-sweep.sh` writes, with the full id
of its parent. The subject alone is never enough. It only keeps a pull request that
raises the pin for good from being taken for the sweep's commit.

### 3.3 Drift is still refused

- **Before that commit:** the judged range ends at its parent, so every change of the
  revision under test is in it.
- **In that commit:** any other line, file or mode change makes the content differ,
  and the whole range, that commit included, is judged as before.

### 3.4 The cases

| `HEAD` | Required result |
|---|---|
| The default branch, pin raised | passes |
| A change without drift, pin raised | passes, and its paths are judged |
| A change with drift, pin raised | refused |
| Drift in a source file, inside a commit with the sweep's subject | refused |
| Another line of `spec-spine.toml`, inside a commit with the sweep's subject | refused |
| The raise itself, under another subject | refused |

## 4. Out of scope

- The sweep and `scripts/candidate-view.sh`. They do what spec 247 says.
- The required `couple` checks of a pull request. They judge the committed change
  and are not affected.

## 5. Decisions

**D-1 (2026-12-27): filed and built together.** An `amends_verification` edge
replaces 081's block the moment it merges, so the carried block lands with it and
this spec is filed `complete`, as 249 was (its D-1).

**D-2 (2026-12-27): the raised pin is recognised, not waived.** The command could
have judged an empty range, which can never fail. It keeps judging the real change.
A commit that only borrows the subject is judged in full (3.3).

**D-3 (2026-12-27): corrected here, not in the sweep.** The sweep records the raise as
a commit on purpose: its selection reads that commit, and a block that leaves the
tree dirty is restored to it (247 3.4). Leaving the raise uncommitted takes both away.
Naming the raised commit as the default branch would hide the change under test. The
sweep is right about what it does; one command took `HEAD` for the change.

**2026-12-27: ratification.** Pull request #661 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# ---- carried for 081-coupling-sees-the-change-being-committed (amends_verification); the first command stops before the sweep's own commit (253 3.2) ----
sh -c 'H=HEAD; E=.statecraft/environment.json; C=spec-spine.toml; if P=$(git rev-parse --verify --quiet HEAD^) && test "$(git log -1 --format=%s)" = "candidate view of $P (not a revision of any branch)"; then O=$(git show "$P:$C" | sed -n "s/^required_version = \"=\(.*\)\"\$/\1/p"); V=$(git show "$P:Cargo.toml" | sed -n "s/^version = \"\(.*\)\"\$/\1/p" | head -n 1); want=$(printf "%s\n" "diff --git a/$E b/$E" "--- a/$E" "+++ b/$E" "-    \"spec_spine\": \"$O\"," "+    \"spec_spine\": \"$V\"," "diff --git a/$C b/$C" "--- a/$C" "+++ b/$C" "-required_version = \"=$O\"" "+required_version = \"=$V\""); got=$(git diff -U0 --no-color --no-ext-diff --no-textconv --no-renames --src-prefix=a/ --dst-prefix=b/ "$P" HEAD -- . ":(exclude).statecraft/derived/codebase-index/inputs.json" | grep -v -e "^index " -e "^@@ "); test "$got" != "$want" || H=$P; fi; target/release/spec-spine couple --base "$(git symbolic-ref --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/main)" --head "$H"'
sh -c 'n=$(cargo test -p spec-spine-cli --test cli --locked spec102_ 2>&1 | grep -c "^test spec102_"); test "$n" -ge 6 || { echo "expected at least 6 spec102_ tests, ran $n"; exit 1; }'
cargo test -p spec-spine-cli --test cli --locked spec102_
# ---- 253's own ----
# The subject above is the one the sweep writes, and 081's block still holds its line (spec 037 3.1).
grep -qF 'commit -qam "candidate view of $sha (not a revision of any branch)"' scripts/verify-sweep.sh
grep -qF -- '|| echo origin/main)" --head HEAD' specs/081-coupling-sees-the-change-being-committed/spec.md
```
