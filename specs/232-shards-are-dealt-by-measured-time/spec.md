---
id: "232-shards-are-dealt-by-measured-time"
title: "Shards are dealt by measured time"
status: approved
kind: "process"
created: "2026-12-23"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  `verify-sweep.sh --shard` splits a selection by position, so a shard's load is
  whatever falls on every fourth ordinal. The first whole-corpus run in four
  shards took 62 minutes for one shard and 15 for another, and the merge queue,
  which uses the same split, allows about 60. This deals the selection by
  measured time from a table in the repository, and makes the sweep refuse a
  deal that does not cover the selection exactly once.
amends:
  # 157 3.2 fixes the split by position; 3.1 below replaces that rule.
  - "157-the-affected-sweep-runs-in-the-merge-queue"
  # 226 3.2 restates 157's rule.
  - "226-the-nightly-sweep-runs-in-shards"
amends_sections: ["3"]
depends_on:
  - "157-the-affected-sweep-runs-in-the-merge-queue"
  - "226-the-nightly-sweep-runs-in-shards"
establishes:
  - { kind: file, path: "scripts/acceptance-deal.py" }
extends:
  # 3.1, 3.3: --shard asks for the deal and checks it.
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/verify-sweep.sh" }, nature: corrective }
  # 3.4: the regressions sit beside the sweep's own.
  - { spec: "089-nothing-reruns-a-merged-acceptance", unit: { kind: file, path: "scripts/test-verify-sweep.py" }, nature: additive }
references:
  - { unit: { kind: file, path: "scripts/acceptance-join.py" }, role: "the nightly's proof of coverage, called unchanged" }
  - { unit: { kind: file, path: ".github/workflows/acceptance.yml" }, role: "the nightly's four shards, unchanged" }
  - { unit: { kind: file, path: ".github/workflows/affected-acceptance.yml" }, role: "the merge queue's four shards, unchanged" }
---

# 232: Shards are dealt by measured time

## 1. Purpose

Spec 157 3.2 gives shard `i` the specs whose position is `i - 1` modulo `n`.
Specs differ in cost from under a second to about six minutes, and the
expensive ones do not fall evenly. On 2026-12-22 the first whole-corpus run in
shards (51105780599, at `25386459`) spent these minutes inside `verify`:

| Shard | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| 2026-12-22, four runners | 60.2 | 13.7 | 31.2 | 34.9 |
| The same split, times from one runner | 34.2 | 10.2 | 26.7 | 29.9 |

The second row takes each spec's time from the sequential run 50299885442
(2026-12-18), so it holds runner speed still. Two causes are visible. The split
gives shard 1 over three times shard 2's work. And shard 1's runner was about
1.75 times slower than that run's, on nearly every spec it ran, which no split
can prevent. That run's four slowest specs (056, 064, 092, 120) were all in
shard 1.

A change to engine source or the lock selects the whole corpus in the merge
queue, which allows about 60 minutes. A slow runner on the heaviest shard uses
all of it.

## 2. Territory

- **`scripts/acceptance-deal.py`** (new): the timing table and the deal.
- **`scripts/verify-sweep.sh`** (089's): `--shard` asks for the deal and checks
  it.
- **`scripts/test-verify-sweep.py`** (089's): the regressions.

No workflow changes. Both call `--shard <i>/<n>` as before.

## 3. Behavior

### 3.1 The deal

`--shard <i>/<n>` MUST run the specs `acceptance-deal.py` assigns to shard `i`.
This replaces the position rule of 157 3.2 and its restatement in 226 3.2; the
rest of both sections stands: the selection is computed exactly as it would be
without the flag, a shard runs its specs in corpus order, the report records
the shard, and the usage refusals are unchanged.

The deal takes specs from the slowest to the fastest and gives each to the shard
with the least time so far. A tie goes to the spec earlier in the corpus and to
the lower shard, so specs of equal time are dealt by position, as before. It
MUST be a pure function of the selection, `n` and the table, because each
shard's job computes it alone.

### 3.2 The table

The times MUST be data in the repository, never fetched. A spec with no row
MUST be dealt as a slow one (120 seconds). A stale or missing row can cost
balance; it cannot change which specs are asked.

### 3.3 The sweep refuses a bad deal

Before it runs anything, `verify-sweep.sh` MUST compare the deal with the
selection it computed, and MUST exit 3 when a selected spec is missing, is dealt
twice, was not selected, or goes to a shard outside `1..n`, or when the deal
script fails. Every shard makes this check on the whole deal. The merge queue
has no join job (226 3.3 is the nightly's), so there it is the only one.

The nightly's join stays as it is and remains the check that every shard
reported.

### 3.4 Regressions

`scripts/test-verify-sweep.py` MUST carry:

- `test_the_deal_spreads_the_slow_specs`;
- `test_an_untimed_spec_is_dealt_as_slow`;
- `test_shard_refuses_a_bad_deal`.

157's `test_shards_partition_the_selection` MUST pass unedited.

## 4. Out of scope

- Runner speed. A slow runner still takes up to 1.75 times as long, on a smaller
  heaviest shard.
- Making any block faster, and the number of shards.
- Refreshing the table automatically. New specs are dealt as slow until someone
  adds a row.

## 5. Resolved decisions

**D-1 (2026-12-23): what the deal is expected to give.** By the table, the
whole corpus at `dad276b7` comes to 26.6 minutes in each of four shards, against
34.2 for the longest under the position rule. At the slowest runner speed seen
(1.75) that is about 47 minutes. Both are models: they leave out what a shard
pays before its first spec and for builds an earlier spec would have warmed.
The first whole-corpus run after the merge is the evidence.

**D-2 (2026-12-23): one runner's times.** The rows come from the sequential run,
because times from four runners of different speeds are not comparable. The four
specs it predates are scaled from 51105780599 by their shard's speed against it.
Specs 230 and 231 have no row: 230 was timed before its build, 231 not at all.

**D-3 (2026-12-23): time does not depend on the split.** The concern was that a
spec is slow because of what ran before it. Across five merge-queue runs and the
nightly, the specs of one shard are slow or fast together, by the runner, and
the fastest runs stay close to the sequential times.

**D-4 (2026-12-23): the table is in the script.** A separate data file would
need a new entry in `spec-spine.toml` to be hashed, and the policy guard keeps
that file out of a pull request that changes anything else.

**2026-12-24: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

Every line fails without this change except the last, whose suite existed and
gains the three regressions.

```verify:cli
# 3.1, 3.3: every spec in the corpus is dealt once, in corpus order.
test "$(ls specs | python3 scripts/acceptance-deal.py --shards 4 | cut -f2)" = "$(ls specs)"
# 3.1: the sweep uses the deal.
grep -qF 'acceptance-deal.py" --shards "$shard_n"' scripts/verify-sweep.sh
# 3.4: the regressions exist by name, and the suite passes.
grep -qF 'def test_the_deal_spreads_the_slow_specs(' scripts/test-verify-sweep.py
grep -qF 'def test_an_untimed_spec_is_dealt_as_slow(' scripts/test-verify-sweep.py
grep -qF 'def test_shard_refuses_a_bad_deal(' scripts/test-verify-sweep.py
python3 scripts/test-verify-sweep.py
```
