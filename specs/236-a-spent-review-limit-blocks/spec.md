---
id: "236-a-spent-review-limit-blocks"
title: "A spent review limit blocks, and a skipped review does not pass alone"
status: approved
kind: "governance"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  Spec 091 section 3.6 reads a reviewer that ran out of its account limit as a
  passing outage: the review is skipped, a notice is posted, and the job passes.
  A spent limit lasts hours and stops every review in that time, so pull requests
  could merge unread one after another. Under revision 49 of the managed
  profile it blocks. An outage of the provider stays a visible skip, but the
  merge gate no longer passes a skipped review without the owner's exception.
  This amends 3.6 for both.
depends_on:
  - "091-an-unclassified-review-failure-blocks-the-merge"
  - "156-statecraft-profile-10-governs-this-repository"
  - "211-profile-29-governs-this-repository"
amends:
  # 3.6: the spent-limit signals leave the transient list, and a skip is no
  # longer enough to merge.
  - "091-an-unclassified-review-failure-blocks-the-merge"
amends_sections:
  - "3-6-class-5-recognized-transient"
extends:
  - { spec: "091-an-unclassified-review-failure-blocks-the-merge", unit: { kind: file, path: "crates/spec-spine-core/tests/ai_review_policy.rs" }, nature: corrective }
---

# 236: A spent review limit blocks, and a skipped review does not pass alone

## 1. Purpose

A skip is for a review that could not run and soon will: the provider had an
error, and a re-run in minutes reads the change. A spent account limit is not
that. It lasts until the limit resets, a re-run before then fails the same way,
and it stops every review in every repository that shares the account. As a skip
it turns the review off for hours, with a notice on each pull request and a
passing check beside it.

A skip for an outage had a smaller form of the same fault: the change merged
unread, and the notice was all that said so.

## 2. Territory

The review policy test, `crates/spec-spine-core/tests/ai_review_policy.rs`
(extended). `scripts/statecraft/ai-review.sh` is rendered by the managed profile
(spec 156) and is not edited here.

## 3. Behavior

### 3.1 The rule

A reviewer that reports a spent account limit MUST fail the review job, exit 2,
and say that the limit is reached and when it resets, if the provider said so.
It MUST NOT be recorded or announced as a skip.

### 3.2 Which signals move, and which stay

| Signal | Under 091 | Now |
|---|---|---|
| `API Error: 429` | skip | **blocks** |
| the error type `rate_limit_error` | skip | **blocks** |
| a rejected `rate_limit_event`, `error: "rate_limit"` or `api_error_status` 429 in the event stream | not named, so blocks as unclassified | blocks, and names the limit |
| the text `hit your ... limit` | not named, so blocks as unclassified | blocks, and names the limit |
| `API Error: 500`, `502`, `503`, `504`, `529` | skip | skip |
| the error types `overloaded_error` and `api_error` | skip | skip |
| a network error in the form 091 3.6 requires | skip | skip |
| a call that stalls twice | not named | skip |

A refusal by the provider (091 3.5) is read first, then a spent limit, then an
outage. So a spent limit reported beside an outage blocks.

The rest of 091 3.6 stands: the forms a signal must take, and that a skip whose
notice cannot be posted fails.

### 3.3 A skip does not pass alone

`skipped:transient` still ends the review job without a failure, with its notice.
`ci-gate` MUST then refuse the pull request unless the owner's signed exception
admits that head. In the merge queue, the exception recorded for the head is
needed. The first remedy is to re-run the review job; the exception is for a
review that keeps failing.

### 3.4 How a pull request with a spent limit recovers

The failed job is re-run after the limit resets, on the same head and with no
push. The re-run reads the change and gives its verdict. There is no other way:
`ci-gate` requires the job to succeed, so
no waiver, and not the owner's exception either, lets the head through unread.

### 3.5 What it costs

While the limit is spent, nothing that needs a review merges in any repository
that uses this gate and this account, urgent fixes included. During an outage of the
provider, a merge needs the owner.

## 4. Out of scope

- How large the limit is, and which account the reviewer uses.
- A review skipped because the change is too large. The managed profile treats
  it as 3.3 does; 091 3.6 does not speak of it.

## 5. Decisions

**D-1 (2026-12-25): intended by the profile.** The maintainers of the managed profile
answered on 2026-12-23: "It is intended. Revision 49 treats a spent account
limit, or any other 429 from the provider, as a refusal that blocks the review
and names the reset time where the provider gives one; it is never a skip." The
other signals "remain a visible `skipped:transient`". Of recovery: "A re-run of
the failed review job after the limit resets is the only way forward." It is not
a side effect of where the reviewer is installed.

**D-2 (2026-12-25): the owner's ratification, not a reading of 156.** Spec 156 replaced
the mechanics of 091's review and amends its sections 3.3, 3.6.1 and 3.8. It does
not name 3.6, whose list of passing signals is a rule about what may merge.

## Verification

```verify:cli
cargo test -p spec-spine-core --locked --test ai_review_policy
grep -q '^fn a_spent_account_limit_blocks' crates/spec-spine-core/tests/ai_review_policy.rs
grep -q '^fn transient_failures_are_visible_skips' crates/spec-spine-core/tests/ai_review_policy.rs
# 3.3: the gate asks for the exception on an unread review.
grep -q 'skipped:oversized | skipped:transient)' scripts/statecraft/ci-gate.sh
```
