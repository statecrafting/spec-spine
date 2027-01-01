---
id: "259-the-yaml-reader-keeps-its-node-limit"
title: "The YAML reader keeps its node limit"
status: approved
kind: "tooling"
created: "2026-12-31"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  Dependabot's cargo group (#673) moves `serde-saphyr` to 3.2.0 and
  `granit-parser` to 3.1.1. The new version raises the default limit on the size
  of a document from 250,000 nodes to 1,000,000. The reader now sets the limit
  itself, at the old value, before the version moves. The two `cargo vet`
  exemptions then follow the lock.
depends_on:
  - "196-yaml-parsing-moves-off-unsafe-libyaml"
  - "222-the-yaml-reader-takes-serde-saphyr-3"
  - "225-the-cargo-group-moves-serde-saphyr-3-1-and-tree-sitter-0-27-3"
establishes:
  # 3.1: the test of the limit.
  - "crates/spec-spine-types/tests/yaml_limits.rs"
extends:
  # 3.1: the limit.
  - { spec: "196-yaml-parsing-moves-off-unsafe-libyaml", unit: { kind: file, path: "crates/spec-spine-types/src/yaml.rs" }, nature: additive }
  # 3.2: two exemptions move to the locked versions.
  - { spec: "200-the-dependency-policy-has-an-owner-and-records", unit: { kind: file, path: "supply-chain/config.toml" }, nature: additive }
references:
  - { unit: { kind: file, path: "Cargo.toml" }, role: "the workspace dependency pin" }
  - { unit: { kind: file, path: "Cargo.lock" }, role: "the locked tree the pin resolves to" }
---

# 259: The YAML reader keeps its node limit

## 1. Purpose

#673 moves `serde-saphyr` from 3.1.0 to 3.2.0, and its parser, `granit-parser`, from
3.1.0 to 3.1.1. `cargo vet --locked` refuses both, because their exemptions name the old
versions.

Its changelog also changes defaults. Our reader was run under both versions (section
3.3), and one of its answers gets looser: a document of more than 250,000 nodes was
refused and is now read, up to 1,000,000. The reader relied on the default and never
stated a limit.

## 2. Territory

- `crates/spec-spine-types/src/yaml.rs` (196's): the limit.
- `crates/spec-spine-types/tests/yaml_limits.rs`: its test, a new file.
- `supply-chain/config.toml` (200's): two exemption versions.
- `Cargo.toml` and `Cargo.lock`: #673's change, carried unchanged.

## 3. Behavior

### 3.1 The limit is the reader's own

The reader MUST refuse a document of more than 250,000 nodes, whatever the parser's
default is. A node is a sequence, a mapping or a scalar. In front matter the refusal is
`V-002`, as before.

Under 3.1.0 this changes nothing. It merges before the version moves, so no commit on
`main` reads a larger document.

### 3.2 The version moves

The workspace pins `serde-saphyr = "=3.2.0"`, with `granit-parser` 3.1.1 under it. Each
has one exemption, at the locked version and the unchanged `safe-to-deploy` criteria.
`arraydeque` leaves the lock. `cargo vet --locked` reports 50 crates fully audited and 124
exempted.

### 3.3 What else reads differently

Our reader, with its options and features, gave these answers under 3.1.0 and 3.2.0:

| Change in 3.2.0 or 3.1.1 | Our answers |
|---|---|
| Node limit raised | looser; 3.1 keeps the old one |
| Empty and comment-only input gives one null | the same |
| Non-finite floats accepted in ignored fields | the same: the reader reads every value, so none is ignored |
| A document iterator can go on after an alias or indentation error | the same: the reader reads one document and refuses at the first error |
| An entry with an empty key in a flow sequence, `[? :]`, is read | read, where 3.1.0 refused it |

The last one has no option. The entry becomes a mapping with a null key, which front
matter still refuses: `V-002`, or `V-013` under a declared key, where it was `V-002`.
`serde_yaml` 0.9.34, the baseline of 196, reads `[? :]` too, and refuses `[? : v]`.

The text of some refusals changes, in its spacing and in how it gives a position. Which
documents are refused does not.

## 4. Out of scope

- Replacing either exemption with an audit (200 section 4).
- The options that 3.2.0 adds. Their defaults keep today's answers.

## 5. Resolved decisions

**D-1 (2026-12-31): the old limit is kept, not the new one.** No spec needs a front matter
of 250,000 nodes, and a dependency should not decide how much input the gate accepts. The
event limit has the same default in both versions and stays with the parser.

**D-2 (2026-12-31): the evidence for 3.3 is a comparison, not a test.** One lock file
cannot hold both versions, as 225 D-3 says, so two builds of the reader read the same
inputs: 76 written for the changelog, 21 large ones, the 269 front matters and workflow
files of this repository, and about 1.37 million generated ones. Apart from the limit, the
only inputs whose answers differed were those with an empty key in a flow sequence.

**D-3 (2026-12-31): the exemptions move rather than audits being added**, as in 225 D-1.
The changelogs, the source changes on the paths our reader uses and the comparison are the
review these versions received.

**D-4 (2026-12-31): two pull requests.** The policy guard refuses a change to the
dependency policy together with code. The limit merges first, and the version second.

**D-5 (2026-12-31): the test has a file of its own.** 196's acceptance requires exactly three
tests in `yaml_parity.rs`, and a fourth there fails it.

**2026-12-31: ratification.** Pull request #678 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

Under 3.2.0 the first command fails without the limit of 3.1.

```verify:cli
cargo test -p spec-spine-types --test yaml_limits --locked
sh -c 'for c in serde-saphyr granit-parser; do test "$(grep -A1 "^name = \"$c\"$" Cargo.lock | sed -n 2p)" = "$(grep -A1 "^\[\[exemptions\.$c\]\]$" supply-chain/config.toml | sed -n 2p)" || exit 1; done'
```
