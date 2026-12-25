---
id: "239-a-pin-moves-forward-to-clear"
title: "A pin clears the gate only when its version moves forward"
status: approved
kind: "tooling"
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
depends_on:
  - "214-a-pin-move-is-mechanical"
amends:
  # 214 3.1 to 3.3 let each pin change from any string to any string.
  - "214-a-pin-move-is-mechanical"
amends_sections: ["3.1", "3.2", "3.3"]
extends:
  # 3.1 to 3.4 the comparison, inside 214's three checkers.
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-core/src/dep_only.rs", nature: corrective }
  # 3.6 the end-to-end cases.
  - { spec: "005-coupling-gate", unit: "crates/spec-spine-cli/tests/couple.rs", nature: additive }
  # 3.5 the option's description.
  - { spec: "057-the-docs-name-what-adopters-derived", unit: "docs/adoption-guide.md", nature: corrective }
summary: >
  Spec 214 lets a change through the coupling gate without a spec edit when it only
  moves a pin: the toolchain channel, the engine's `required_version` or the version
  of a cargo-vet exemption. It compares strings, so a move to `nightly`, to an older
  version or from an exact engine pin to a range clears too. This spec narrows it to
  an ordinary move: a plain release version on both sides, and the new one higher.
  Everything else needs the owning spec, as it did before 214.
---

# 239: A pin clears the gate only when its version moves forward

## 1. Purpose

Spec 214 called a pin move mechanical because it is the same kind of change as a
dependency bump. Its three checkers then accept any string in place of any other.
Measured with the 0.33.0 engine on a scratch copy of an adopter whose spec owns
both files, each of these clears with no spec edit:

- `channel = "nightly"` in place of a release;
- `channel = "1.85.0"` in place of a newer release;
- `required_version = ">=0.1.0"` in place of `"=0.33.0"`.

None of them is an ordinary upgrade. The first changes what the compiler promises,
the second gives up fixes, and the third stops pinning.

## 2. Territory

- **`crates/spec-spine-core/src/dep_only.rs`**: the comparison inside the three
  checkers spec 214 added.
- **`crates/spec-spine-cli/tests/couple.rs`**: the end-to-end cases.
- **`docs/adoption-guide.md`**: the description of the option.

## 3. Behavior

A pin that did not change is equal and stays allowed. A pin that did change clears
only when both sides are plain release versions in the form its file uses, and the
head's is higher. Numbers are compared as numbers, left to right: `1.100.1` is higher
than `1.92.0`. A number has no leading zero, and one too large to read refuses.

### 3.1 The toolchain channel (amends 214 3.1)

Both sides MUST be `X.Y.Z`, or both `X.Y`. Refused:

- a named channel on either side: `stable`, `beta`, `nightly`, with or without a
  date or a target;
- a change between `X.Y` and `X.Y.Z`: it changes how tightly the compiler is
  pinned, not only its version.

### 3.2 The engine pin (amends 214 3.2)

Both sides MUST be `=X.Y.Z`. A range, a bare version and a list of requirements
refuse on either side.

### 3.3 A vet exemption's version (amends 214 3.3)

Both sides MUST be `X.Y.Z`, optionally followed by build metadata (`+spec-1.1.0`).
A revision (`1.2.3@git:...`) refuses.

An exemption has moved when its version string differs in any way, and every one
that moved MUST have a higher `X.Y.Z`, so a change to the build metadata alone is a
move that is not forward, and refuses. Entries are still matched by position
(214 3.3), so when a crate has several exemptions and an upgrade reorders them, the
change refuses.

### 3.4 What refuses everywhere

A prerelease version (`1.2.0-rc.1`) on either side, an equal version written
differently, a lower version, and a string that is not a version. Leaving a
prerelease, a named channel or a range is a decision like entering one.

### 3.5 What does not change

- A change of comments or formatting only still clears.
- The whole-diff rule (214 3.4): one refused pin sinks the waiver for every path.
- The option, its name and its default. No new key.
- `Cargo.toml`, `package.json` and workflow files: specs 005 and 027 decide what
  clears there, and this spec does not touch them.

`docs/adoption-guide.md` MUST say that a pin clears only when it moves forward.

### 3.6 Tests

Five test functions carry this section, and the acceptance block runs each of them.
A test that covers several inputs is a table: every row has a label, every row is
checked, and a failure names the row.

Unit, in `dep_only.rs`, one test per file:
`toolchain_channel_clears_only_forward`, `engine_pin_clears_only_forward` and
`vet_exemption_clears_only_forward`. Each MUST have a row for a forward move at each
position of the version, which clears, and a row for every refusal in 3.1 to 3.4
that applies to its file, on the base side and on the head side where both exist.

End to end, in `couple.rs`, on a repository whose three pin files are claimed by a
spec:

- `a_forward_move_of_every_pin_auto_waives`: a forward move of all three exits 0
  and reports `auto-waived`;
- `a_pin_that_does_not_move_forward_still_drifts`: a row each for a move to
  `nightly`, a lower channel, a lower engine pin, a range and a lower exemption
  version. Each exits 1 and names the file.

## 4. Consequences

A deliberate move back, for example when a new compiler or engine is broken, needs
an edit to the owning spec or the owner's waiver. That is intended: going back is a
decision, and its reason belongs in the spec.

A repository gets the narrower rule with the engine release that carries this spec.
Until it moves its pin, 0.33.0 judges it as 214 says. The change that moves the pin to
that release is itself judged by the new rule, and it is a forward move.

A repository with `auto_waive_dependency_only` off, which is the default, is not
affected: no pin move clears there today, and none will.

## 5. Out of scope

- Whether a higher version is good. Tests, `cargo vet` and review answer that.
- How far a version may move. A major version clears like a patch, as for the
  dependencies in a manifest.

## 6. Decisions

**D-1 (2026-12-25, owner): accept and tighten.** The owner accepted the rule of
0.33.0 as it is and directed that the next release narrow it to an ordinary forward
version move.

**D-2 (2026-12-25): the form is fixed per file, not guessed.** One lenient parser
for all three would have to decide what `1.100`, `stable` or `>=0.33` mean beside a
full version. Requiring the same plain form on both sides leaves nothing to decide.

**D-3 (2026-12-25): build metadata is accepted only for exemptions.** Real crates
publish it (`toml_edit 0.25.15+spec-1.1.0`), and cargo-vet records the version as
published. Compilers and this engine do not.

**D-4 (2026-12-25): spec 214's end-to-end test now pins exactly.** Its forward case
moved `>=0.1.0` to `>=0.2.0`, which 3.2 refuses. The case keeps its name and its
assertion, which 214's acceptance runs, and moves `=0.0.1` to the version under test.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# 3.1 to 3.4: forward clears, everything else refuses, per file.
sh -c 'cargo test -p spec-spine-core --locked --lib -- --exact dep_only::tests::toolchain_channel_clears_only_forward 2>&1 | grep -q "test result: ok. 1 passed; 0 failed"'
sh -c 'cargo test -p spec-spine-core --locked --lib -- --exact dep_only::tests::engine_pin_clears_only_forward 2>&1 | grep -q "test result: ok. 1 passed; 0 failed"'
sh -c 'cargo test -p spec-spine-core --locked --lib -- --exact dep_only::tests::vet_exemption_clears_only_forward 2>&1 | grep -q "test result: ok. 1 passed; 0 failed"'
# 3.6: end to end through the gate.
sh -c 'cargo test -p spec-spine-cli --locked --test couple -- --exact a_forward_move_of_every_pin_auto_waives 2>&1 | grep -q "test result: ok. 1 passed; 0 failed"'
sh -c 'cargo test -p spec-spine-cli --locked --test couple -- --exact a_pin_that_does_not_move_forward_still_drifts 2>&1 | grep -q "test result: ok. 1 passed; 0 failed"'
# 3.5: the guide says so.
grep -q 'only when it moves forward' docs/adoption-guide.md
```
