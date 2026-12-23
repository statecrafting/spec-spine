---
id: "226-the-nightly-sweep-runs-in-shards"
title: "The nightly sweep runs in shards"
status: approved
kind: "process"
created: "2026-12-22"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  The scheduled whole-corpus acceptance sweep (spec 099 3.3) is one
  sequential job with a 120-minute limit. It finishes in 100 to 116 minutes on
  a fast runner and is cut off on a slower one: 20 of the 30 scheduled runs
  from 2026-11-21 to 2026-12-21 were cancelled, each leaving the end of the
  corpus unasked. This spec runs the whole-corpus sweep as four shards, with
  the `--shard` partition the merge queue already uses (spec 157), and adds a
  job that fails unless the four reports together cover every spec exactly
  once. What is swept does not change. The push leg is untouched.
depends_on:
  - "099-a-merged-acceptance-is-asked-again"
  - "121-the-acceptance-workflow-judges-what-was-built"
  - "157-the-affected-sweep-runs-in-the-merge-queue"
establishes:
  - { kind: file, path: "scripts/acceptance-join.py" }
extends:
  # 3.1, 3.3: the whole-corpus leg becomes a matrix, and the join job follows it.
  - { spec: "099-a-merged-acceptance-is-asked-again", unit: { kind: file, path: ".github/workflows/acceptance.yml" }, nature: additive }
  # 3.4: the join's regressions sit beside the sweep's own.
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/test-verify-sweep.py" }, nature: additive }
references:
  - { unit: { kind: file, path: "scripts/verify-sweep.sh" }, role: "the partition, called unchanged" }
  - { unit: { kind: file, path: "scripts/acceptance-report.py" }, role: "each shard's report step, called unchanged" }
  - { unit: { kind: file, path: ".github/workflows/affected-acceptance.yml" }, role: "the merge queue's four shards" }
---

# 226: The nightly sweep runs in shards

## 1. Purpose

### 1.1 The nightly leg mostly does not finish

Spec 099 section 3.3 gives the scheduled run one task: sweep the whole corpus,
because the push leg cannot select a spec that owns none of the changed paths.
The job runs every block in sequence under `timeout-minutes: 120`.

Measured on 2026-12-22 over the last 30 scheduled runs of
`.github/workflows/acceptance.yml` (2026-11-21 to 2026-12-21), run creation to
last update:

| Result | Runs | Minutes |
|---|---|---|
| success | 10 | 100 to 116 |
| cancelled | 20 | 120 to 127, except one at 113 |

The two most recent runs of each kind show a slower runner, not a hung block:

- Run 50299885442 (2026-12-18, `5045d1a6`) passed. The sweep step took 102
  minutes, and its report sums 101.0 minutes over 224 specs. The longest
  single spec was 353 seconds.
- Run 50836844818 (2026-12-21, `3c28202a`) was cancelled after 118 minutes in
  the sweep step. It reached spec 148 at 95 minutes, where the passing run
  reached it at 72. Spec 171 had just passed and 172 was running when it was
  cut.

A cancelled run says nothing about the specs it did not reach. They are always
the highest ordinals, which are the newest specs. No other trigger asks them
unless a change selects them.

### 1.2 The partition exists and has been measured

Spec 157 gave `verify-sweep.sh` a `--shard <i>/<n>` flag that splits one
selection into `n` disjoint parts, and the merge queue runs four. When engine
source or the lock changes, the queue's selection is the whole corpus, so its
shard times are this spec's measurement. Job minutes for shards 1 to 4:

| Merge-group run | 1 | 2 | 3 | 4 | Longest |
|---|---|---|---|---|---|
| #562, 2026-12-16 | 61.7 | 16.0 | 33.8 | 31.6 | 61.7 |
| #560, 2026-12-14 | 50.8 | 12.4 | 38.6 | 62.3 | 62.3 |
| #559, 2026-12-14 | 15.2 | 41.9 | 51.2 | 36.0 | 51.2 |
| #569, 2026-12-19 | 30.6 | 40.6 | 12.1 | 47.7 | 47.7 |
| #566, 2026-12-20 | 40.1 | 35.8 | 12.2 | 38.3 | 40.1 |

The longest is 62.3 minutes, about half the limit.

## 2. Territory

- **`.github/workflows/acceptance.yml`** (099's): the whole-corpus leg becomes
  a matrix of four, followed by the join job.
- **`scripts/acceptance-join.py`** (new): the coverage check over the shard
  reports.
- **`scripts/test-verify-sweep.py`** (089's): the join's regressions.

`scripts/verify-sweep.sh` and `scripts/acceptance-report.py` are called as they
are.

## 3. Behavior

### 3.1 The whole-corpus leg is four shards

When the workflow sweeps the whole corpus (`schedule`, or `workflow_dispatch`
with no narrowed selection), the sweep MUST run as a job matrix of four, each
passing `--shard <i>/4` and no `--only`. The matrix MUST set `fail-fast: false`,
so one red shard does not cancel the evidence of the others.

Each shard MUST keep what the single job does today: `--release` on the line
that names the script (121), `--trusted-ref origin/main` (099 3.5), the sweep's
exit code as the step's status, the report step, and an uploaded report. The
artifact name MUST carry the shard, because two uploads in one run cannot
share a name. `timeout-minutes` stays 120 per shard.

The push leg, and a dispatch with a narrowed selection, MUST stay one unsharded
job: `--shard` refuses an `--only` list (157 3.2).

The triggers, the `contents: read` permission and the absence of any secret
(099 3.1 and 3.4) are unchanged.

### 3.2 Coverage is unchanged

Sharding MUST NOT change which specs are asked. `verify-sweep.sh` computes the
whole selection first and then takes the positions congruent to `i - 1` modulo
`n`, so the four parts are disjoint and their union is the selection. A shard
that is cancelled or loses its report breaks that union, and nothing in the
workflow would say so. Section 3.3 is what says so.

### 3.3 A join job proves the coverage

One job MUST run after the matrix whether or not a shard failed (`always()`),
on the whole-corpus leg only. It downloads the shard reports and runs
`scripts/acceptance-join.py`, which MUST exit 1, naming what is wrong, unless
all of these hold:

1. there is exactly one readable report for each shard index from 1 to `n`;
2. every report names the same revision, the same shard count and the same
   selection size, and a selection of the whole corpus;
3. no spec id appears in two reports;
4. the union of the reports' spec ids equals the spec directories at the swept
   revision, read from git and not from the reports.

On success it MUST exit 0 and print the revision, the size of the union, and
each shard's spec count and minutes. It judges coverage only: a shard's own
verdict stays that shard's status, so a red spec is reported once.

Condition 4 is the independent half. The first three could all hold for a
selection that every shard computed wrongly in the same way.

### 3.4 The join has regressions

`scripts/test-verify-sweep.py` MUST carry:

- `test_join_accepts_a_complete_partition`;
- `test_join_refuses_a_missing_shard`;
- `test_join_refuses_a_spec_in_two_shards`;
- `test_join_refuses_a_union_short_of_the_corpus`;
- `test_join_refuses_reports_that_disagree`.

### 3.5 How a reader checks coverage

From one run id, with no trust in the join job:

```sh
run=<run id>
dir="$(mktemp -d)"
gh run download "$run" --dir "$dir"
rev="$(gh run view "$run" --json headSha --jq .headSha)"
find "$dir" -name sweep.json -exec jq -r '.shard.specs[]' {} + | sort > "$dir/asked"
git ls-tree -d --name-only "$rev" specs/ | sed 's,^specs/,,' | sort > "$dir/corpus"
diff "$dir/asked" "$dir/corpus" && echo "every spec asked exactly once"
```

`sort` without `-u` is deliberate: a spec asked twice shows as a difference.
The reports are the sweep's, not files under the derived directory, so reading
them with `jq` is not an ad-hoc read of a governed artifact.

Run on 2026-12-22 against the merge queue's four-shard run for #566
(50631736991, `3c28202a`), with its `affected-acceptance-*` artifacts, the
recipe found 225 ids asked, 225 spec directories and no difference.

## 4. Out of scope

- Raising `timeout-minutes`. It would move the cutoff and keep a sequential run
  that grows with the corpus.
- Balancing shards by measured time. The partition is 157's and is by position.
- Making the sweep a required check, or notifying outside the run's own status
  (099 section 4).
- The merge queue's sweep and its four shards.
- Making any block faster.

## 5. Resolved decisions

**D-1 (2026-12-22, the owner's decision of 2026-12-22): four shards.** Applying the partition to the
2026-12-18 report gives these minutes inside `verify`:

| Shards | Minutes per shard | Longest |
|---|---|---|
| 2 | 60.9, 40.1 | 60.9 |
| 3 | 32.0, 34.0, 34.9 | 34.9 |
| 4 | 34.2, 10.2, 26.7, 29.9 | 34.2 |

On this model three shards are as fast as four. The model omits what each shard
pays again: its own builds, and the warm `target/` it no longer inherits from
earlier specs. The queue's measured longest shard (1.2) is up to 62.3 minutes
against the model's 34.2. The owner was offered four, which is the count with
measurements behind it and splits the two sweeps the same way, or three, which
is cheaper on the model and unmeasured, and chose four.

**D-2 (2026-12-22): the cost is runner time.** The five queue runs in
1.2 total between 126 and 164 job minutes, against 100 to 116 for a sequential
run that finishes. The extra is the repeated builds.

**D-3 (2026-12-22): a join job rather than trust in the partition.**
`test_shards_partition_the_selection` already proves the arithmetic. It cannot
see a shard that was cancelled, which is the failure this spec exists for.

**D-4 (2026-12-22): filed without its build.** The change is to a workflow and
to how acceptance is judged, which `AGENTS.md` reserves to the owner. The
owner's decision of 2026-12-22 is to build it with four shards. The build is
its own pull request, and 3.3's join job lands in the same one as 3.1's
shards, never after them: shards without the join would lose coverage silently
when one is cancelled.

**D-5 (2026-12-22, review): filed as a draft, ratified after the build.** An
earlier head of this pull request filed the spec as `approved`. The owner's
decision is to build it, and says nothing of ratifying it; `AGENTS.md`
"Working the backlog" files a draft, builds it, then ratifies it in its own
pull request, and this spec follows that order.

**D-6 (2026-12-22, build): only a push builds the scope's binary.** The job
built `spec-spine` before computing the scope, on every event. Only a push has
a scope to compute, and the sweep builds its own binary in its worktree (120),
so on the sharded leg that build would run four times for nothing. The step
now runs on `push` only.

**D-7 (2026-12-22, build): what was and was not run.** The join was run over
the real shard reports of 50631736991 (3.5), with `selection` rewritten from
that run's `affected-by` to `all`: it proved 225 specs asked once, and refused
with 56 named when one shard's report was removed. The workflow itself cannot
run before it merges, because the sweep refuses a revision that is not on
`main` (099 3.5). The first whole-corpus run after the merge is its evidence.

**2026-12-22: the first whole-corpus run (D-7).** Run 51105780599, dispatched
at `25386459`, passed: four shards and the join job, in 62 minutes. The join
reported 229 specs, each asked exactly once. The recipe in 3.5, run on its
reports without the join job, found 229 ids, 229 spec directories and no
difference.

**2026-12-22: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

Written to fail on the tree it is filed on: `acceptance.yml` names no shard and
`scripts/acceptance-join.py` does not exist.

```verify:cli
# 3.1: the whole-corpus leg is sharded in four, and one red shard cancels none.
grep -v '^[[:space:]]*#' .github/workflows/acceptance.yml | grep -qF -- '--shard "$SHARD/$SHARDS"'
grep -qE '^[[:space:]]*SHARDS: "?4"?$' .github/workflows/acceptance.yml
grep -qE '^[[:space:]]*fail-fast: false$' .github/workflows/acceptance.yml
# 3.1: every sweep line still asks for the release verdict and names the trusted ref.
test -z "$(grep 'scripts/verify-sweep.sh' .github/workflows/acceptance.yml | grep -v -- '--release')"
grep -qF -- '--trusted-ref origin/main' .github/workflows/acceptance.yml
# 3.1: no pull-request or merge-queue trigger, and no secret (099 3.1, 3.4).
test -f .github/workflows/acceptance.yml && ! grep -qE '^[[:space:]]*(pull_request|pull_request_target|merge_group):' .github/workflows/acceptance.yml
test -f .github/workflows/acceptance.yml && ! grep -v '^[[:space:]]*#' .github/workflows/acceptance.yml | grep -qE 'secrets:|secrets\.'
# 3.3: the join runs in the workflow.
grep -v '^[[:space:]]*#' .github/workflows/acceptance.yml | grep -qF 'scripts/acceptance-join.py'
python3 -m py_compile scripts/acceptance-join.py
# 3.4: the regressions exist by name, and the suite passes.
grep -qF 'def test_join_accepts_a_complete_partition(' scripts/test-verify-sweep.py
grep -qF 'def test_join_refuses_a_missing_shard(' scripts/test-verify-sweep.py
grep -qF 'def test_join_refuses_a_spec_in_two_shards(' scripts/test-verify-sweep.py
grep -qF 'def test_join_refuses_a_union_short_of_the_corpus(' scripts/test-verify-sweep.py
grep -qF 'def test_join_refuses_reports_that_disagree(' scripts/test-verify-sweep.py
python3 scripts/test-verify-sweep.py
```
