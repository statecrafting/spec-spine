---
id: "250-the-superseded-acceptance-note-is-permitted"
title: "The superseded-acceptance note is a permitted edit"
status: approved
kind: "governance"
created: "2026-12-27"
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "037-amendment-authoring"
  - "082-an-amended-acceptance-is-the-one-that-runs"
amends:
  - "037-amendment-authoring"
extends:
  - { spec: "037-amendment-authoring", unit: { kind: section, file: "standards/spec/contract.md", anchor: "amendment-authoring" }, nature: additive }
summary: >
  Spec 037 forbids editing an amended spec to record that it has been amended.
  Spec 082 requires one such edit: a note above an acceptance block that another
  spec has taken over. 082 did not amend 037, so the two rules contradict each
  other. This spec makes the note the one exception to 037 3.1, and the contract
  says so.
---

# 250: The superseded-acceptance note is a permitted edit

## 1. Purpose

Spec 037 3.1 says an amended spec's `spec.md` MUST NOT be edited to record that it
has been amended, and names a forward reference among the forbidden forms. The
contract summarises that rule.

Spec 082 3.4 says that when another spec holds a spec's acceptance through
`amends_verification`, the amended spec's `## Verification` section MUST carry a
note naming the holder. That note is a forward reference. 082 amends spec 074 and
not 037, so both rules stand and they contradict each other. A reader of the
contract alone would call every such note a violation.

## 2. Territory

One sentence in the section "Amendment authoring" of `standards/spec/contract.md`,
which spec 037 established. No engine code changes.

## 3. Behavior

### 3.1 The exception (amends 037 3.1)

The note that spec 082 3.4 requires is permitted. It is the only edit to an amended
spec that may record that the spec has been amended. Every other form that 037 3.1
names stays forbidden, and 037 is otherwise unchanged.

The commands below the note MUST NOT be changed, as 082 3.4 already says.

### 3.2 The contract states it

The section "Amendment authoring" of `standards/spec/contract.md` MUST state the
exception beside the rule, and MUST name `amends_verification` and spec 082.

## 4. Out of scope

- Edits that do not record an amendment, such as a dated decision or a lifecycle
  change. 037 3.1 does not speak about them, and neither does this spec.
- When the note is required and what it says. Spec 082 3.4 decides both.
- The contract the scaffold writes for a new adopter. Changing it is a change to
  what the engine emits.

## 5. Decisions

**D-1 (2026-12-27): a spec of its own.** The contradiction is with 037, and a
decision entry in 082 cannot change what 037 requires.

**D-2 (2026-12-27): the contract's sentence does not call the note the one permitted
change.** Other edits to an amended spec are permitted. The note is the one exception
to the rule against recording the amendment.

**2026-12-27: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# 3.2: the contract states the exception and names its mechanism and its spec.
grep -qF 'One note is the exception: when' standards/spec/contract.md
grep -qF 'another spec takes over its acceptance (`amends_verification`), the amended' standards/spec/contract.md
grep -qF 'themselves stay as they were (spec 082).' standards/spec/contract.md
# 3.1: 037 keeps its rule as written; it is amended here and not edited.
grep -qF 'no forward reference.' specs/037-amendment-authoring/spec.md
```
