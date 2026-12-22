---
id: "225-the-cargo-group-moves-serde-saphyr-3-1-and-tree-sitter-0-27-3"
title: "The cargo group moves serde-saphyr to 3.1.0 and tree-sitter to 0.27.3"
status: approved
kind: "tooling"
created: "2026-12-20"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  Dependabot's cargo group (#566) moves `serde-saphyr` from 3.0.0 and
  `granit-parser` from 3.0.1 to 3.1.0, and `tree-sitter` from 0.27.2 to
  0.27.3. `cargo vet --locked` refuses all three, because their exemptions
  name the old versions, so the required `supply-chain` job fails. This spec
  moves the three exemptions to the locked version at unchanged criteria, as
  specs 212, 213, 215 and 220 did, and records that the YAML reader reads the
  same under 3.1.0.
extends:
  # 3.1: the three exemptions move to the locked version.
  - { spec: "200-the-dependency-policy-has-an-owner-and-records", unit: { kind: file, path: "supply-chain/config.toml" }, nature: additive }
  # 3.1: the tree-sitter pin moves in the core crate's manifest (D-4).
  - { spec: "001-compile-registry", unit: "crates/spec-spine-core/Cargo.toml", nature: additive }
references:
  - { unit: { kind: file, path: "Cargo.lock" }, role: "the locked tree the records describe" }
  - { unit: { kind: file, path: "crates/spec-spine-types/src/yaml.rs" }, role: "the reader whose options the parity probe used" }
---

# 225: The cargo group moves serde-saphyr to 3.1.0 and tree-sitter to 0.27.3

## 1. Purpose

#566 moves `serde-saphyr` from 3.0.0 to 3.1.0 (and its parser,
`granit-parser`, from 3.0.1 to 3.1.0), and `tree-sitter` from 0.27.2 to
0.27.3, in `Cargo.toml`, `crates/spec-spine-core/Cargo.toml` and
`Cargo.lock`. Spec 200 pins each `cargo vet` exemption to a version, and the
three exemptions named the old locked versions. No imported audit covers the
new versions, so `cargo vet --locked` reported all three as unvetted and the
required `supply-chain` job failed. Every other check on #566 passed.

## 2. Territory

- **`supply-chain/config.toml`** (200's): three exemption versions.
- **`crates/spec-spine-core/Cargo.toml`** (001's): the exact `tree-sitter`
  pin, as Dependabot's commit moved it.

## 3. Behavior

### 3.1 The exemptions follow the version

`supply-chain/config.toml` exempts `serde-saphyr`, `granit-parser` and
`tree-sitter` at the locked version, each as one entry at the same
`safe-to-deploy` criteria. `cargo vet --locked` reports 51 crates fully
audited and 124 exempted.

### 3.2 The YAML reader reads the same

Spec 222 makes `serde_yaml` 0.9.34 the reader's baseline and asks that a
parser move be probed on its changelog's inputs. Under the reader's options
(`crates/spec-spine-types/src/yaml.rs`), 3.0.0 and 3.1.0 return the same
value or the same refusal for each of 24 inputs drawn from the 3.1.0
changelog: `!!timestamp` scalars, the `!time`, `!degrees` and `!radians`
tags, every non-finite float spelling and underflowing literals, tab-led
block scalars, multi-document input and an unterminated quote before `---`,
`!include` and unknown tags, and the existing parity rows for radix,
timestamps, `~`, `!!binary`, `!!set` and `!!omap`. Where the two differ from
`serde_yaml` (nine inputs), they differ identically, so the baseline is
unchanged. No reader code changes.

## 4. Out of scope

- Replacing any exemption with an audit (200 section 4).
- Any other lock movement.
- Adopting 3.1.0's streaming recovery or its new float policies: the reader
  parses one document and keeps `NonFiniteFloatPolicy::Reject`.

## 5. Resolved decisions

**D-1 (2026-12-20): the exemptions move rather than audits being added.** A
minor and two patch releases of crates already trusted by exemption at the
same criteria; 205 section 3.3, 212 D-1, 213 D-1, 215 D-1 and 220 D-1 are the
precedent. No audit of serde-saphyr 3.1.0, granit-parser 3.1.0 or
tree-sitter 0.27.3 was made: the exemptions carry the trust the earlier
versions held, and the changelogs and the parity probe (3.2) are the only
review the new versions received.

**D-2 (2026-12-20): a spec records the move, as 220 D-2 explains.** The
pinned gate engine predates spec 214, so `couple` refuses an exemption move
with no spec as `C-001`.

**D-3 (2026-12-20): the parity probe is evidence, not acceptance.** The probe
needs both reader versions side by side, which one lockfile cannot hold (two
semver-compatible versions of one crate do not resolve together), so it ran
as two scratch builds whose outputs were diffed. The block below asserts what
the tree can show: one lock entry and one exemption per crate, in agreement,
at unchanged criteria. The rejected alternative, adding the 24 inputs as
`yaml_parity.rs` rows, would pin today's identical answers as new
requirements without a change to justify them.

**D-4 (2026-12-20): the core manifest's pin is claimed here.** Alone,
Dependabot's commit is a dependency-only diff, and `couple` waives it. With
this spec in the same diff it is not, and `couple` refuses the `tree-sitter`
pin in `crates/spec-spine-core/Cargo.toml` as `C-001`. An `extends` edge on
001's manifest records the move, as 135 did for that file. The root
`Cargo.toml`'s `serde-saphyr` pin needs no edge, because `couple` reports no
crossing there.

**2026-12-22: ratification.** This pull request flips the spec from
`draft` to `approved`, under the owner's decision of 2026-12-22. The flip
takes effect only through the owner's approval of the `review-exception`
environment on this pull request's run, which the gate enforces and which is
the ratification of record. This entry records that mechanism; it is not
itself evidence of the approval.

## Verification

```verify:cli
# 3.1: serde-saphyr has one lock entry and one exemption, and they agree.
test "$(grep -c '^name = "serde-saphyr"$' Cargo.lock)" = 1
test "$(grep -c '^\[\[exemptions\.serde-saphyr\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "serde-saphyr"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.serde-saphyr\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.serde-saphyr\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
# 3.1: the same for granit-parser.
test "$(grep -c '^name = "granit-parser"$' Cargo.lock)" = 1
test "$(grep -c '^\[\[exemptions\.granit-parser\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "granit-parser"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.granit-parser\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.granit-parser\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
# 3.1: the same for tree-sitter.
test "$(grep -c '^name = "tree-sitter"$' Cargo.lock)" = 1
test "$(grep -c '^\[\[exemptions\.tree-sitter\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "tree-sitter"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.tree-sitter\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.tree-sitter\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
```
