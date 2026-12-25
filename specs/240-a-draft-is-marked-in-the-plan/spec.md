---
id: "240-a-draft-is-marked-in-the-plan"
title: "A draft is marked in the plan"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  `registry plan` offers a draft beside an approved spec, by design. Its JSON
  form says which is which. Its text form does not, so a person reading the
  list opens each spec's front matter to learn whether anyone approved it. The
  text form now marks a draft, in the list and in the `--next` pick. Selection,
  order, exit codes and the JSON form do not change.
depends_on:
  - "053-plan-answers-the-whole-question"
  - "102-a-ready-spec-carries-its-status"
amends:
  - "053-plan-answers-the-whole-question"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/plan_status.rs" }
extends:
  # 3.1: the mark.
  - { spec: "002-registry-query", unit: "crates/spec-spine-cli/src/cmd_registry.rs", nature: additive }
---

# 240: A draft is marked in the plan

## 1. Purpose

Spec 101 settled that readiness is scheduling and not approval, so `ready`
holds drafts and approved specs alike. Spec 102 then put `status` on each ready
entry of the JSON form, so that a consumer could apply its own approval rule.
The text form was left as it was.

On 2026-12-25 a session working in rustev reported the cost: `registry plan`
printed `ready (3)`, one of the three was approved and two were drafts, and
nothing in the output said so. It read three files to find out. The same output
was reproduced on this repository's `main` with engine 0.33.0, where the only
ready spec is a draft on hold and is offered as plain work.

## 2. Territory

- **`crates/spec-spine-cli/src/cmd_registry.rs`** (002's): the mark.
- **`crates/spec-spine-cli/tests/plan_status.rs`** (new): the tests.

## 3. Behavior

### 3.1 The text form marks a draft (amends 053 3.1 and 3.2)

In the text form of `registry plan`, and of `registry plan --next`, a ready
spec whose `status` is `draft` MUST be followed, after its title, by
` (draft: not approved)`:

```
ready (2):
  001-a  First thing
  002-b  Second thing (draft: not approved)
```

A ready spec of any other status MUST render exactly as before.

### 3.2 What does not change

Which specs are ready, their order, the pick `--next` makes, the exit codes and
the `--json` form MUST stay as they are. The mark reports a status and decides
nothing, as 102 3.1 requires of the JSON member.

## 4. Out of scope

- **A filter for approved specs only.** The report asked for the status or a
  filter. The mark answers the question; a filter would add a flag, and a
  second meaning of "nothing ready", for what `grep -v` or the JSON does.
- **Marking blocked specs.** 102 3.4 decided that a blocked entry is not a
  candidate to approve.

## 5. Resolved decisions

**D-1 (2026-12-25): the exception is marked, not the rule.** Printing a status
on every line would make the common case longer to say nothing, and would change
the lines existing readers match.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The test target does not exist before the build, so the first command fails
there. The second is 035's end-to-end test, which holds the approved line.

```verify:cli
cargo test -p spec-spine-cli --test plan_status --locked
cargo test -p spec-spine-cli --test cli --locked registry_plan_partitions_the_corpus
```
