---
id: "221-serde-and-serde-json-move-off-refused-versions"
title: "serde and serde_json move off refused versions"
status: approved
kind: "tooling"
created: "2026-12-12"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  The required `supply-chain` and `cargo-deny` jobs refuse `main`'s locked
  tree: RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659 name
  `serde_json` 1.0.154, and `serde`, `serde_core` and `serde_derive` 1.0.229
  were yanked. This spec moves the lock to `serde_json` 1.0.157 and the three
  serde crates to 1.0.230, and moves the four `cargo vet` exemptions with it
  at unchanged criteria, as spec 215 did for `curve25519-dalek`. Its
  acceptance asserts that the lock and each exemption agree and that the
  refused version is gone, not the literal fixed version.
extends:
  # 3.2: the four exemptions move to the locked version.
  - { spec: "200-the-dependency-policy-has-an-owner-and-records", unit: { kind: file, path: "supply-chain/config.toml" }, nature: additive }
references:
  - { unit: { kind: file, path: "Cargo.lock" }, role: "the locked tree the advisories are read against" }
---

# 221: serde and serde_json move off refused versions

## 1. Purpose

`cargo deny --locked check` refuses `main`'s locked tree on six counts, so
every open pull request fails the required `cargo-deny` and `supply-chain`
jobs (#555 and #556 among them):

- RUSTSEC-2026-0649 (deserializing `RawValue` from a map skips JSON
  validation) and RUSTSEC-2026-0650 (parsing `Value` from untrusted input
  can overflow the stack), both fixed in `serde_json` 1.0.157;
- RUSTSEC-2026-0659 (deserializing `bool` in a map key can produce a
  non-UTF-8 error message), fixed in `serde_json` 1.0.156;
- `serde`, `serde_core` and `serde_derive` 1.0.229 are yanked, which
  `deny.toml` refuses (`yanked = "deny"`).

## 2. Territory

- **`Cargo.lock`**: the `serde`, `serde_core`, `serde_derive` and
  `serde_json` entries.
- **`supply-chain/config.toml`** (200's): four exemption versions.

## 3. Behavior

### 3.1 The lock

`Cargo.lock` carries one `serde_json`, at 1.0.157, the first release all
three advisories list as fixed, and one each of `serde`, `serde_core` and
`serde_derive`, at 1.0.230, the release after the yanked one. No
`Cargo.toml` changes: the existing requirements already admit them, and no
other lock entry moves. `cargo deny --locked check all` reports no advisory
and no yanked crate against the locked tree.

### 3.2 The vet exemptions follow the version

`supply-chain/config.toml` exempts `serde`, `serde_core`, `serde_derive` and
`serde_json` at the locked version, each as one entry at the same
`safe-to-deploy` criteria. `cargo vet --locked` passes.

## 4. Out of scope

- Replacing any of the four exemptions with an audit (200 section 4).
- Any other lock movement. #555 also moves `serde-saphyr` to 3.0.0, a major
  release of the YAML reader, and `sha2`; neither is this spec's.

## 5. Resolved decisions

**D-1 (2026-12-12): the exemptions move rather than audits being added.**
Patch releases of crates already trusted by exemption at the same criteria;
205 section 3.3, 212 D-1, 213 D-1, 215 D-1 and 220 D-1 are the precedent.

**D-2 (2026-12-12): a spec records a move spec 214 would self-clear.** As in
220 D-2: the gate runs the pinned 0.32.0 engine, which predates spec 214,
and `couple` refuses an exemption version move without an edge as `C-001`.

**D-3 (2026-12-12): the acceptance asserts agreement, not the version.** As
in 215 D-2, the block holds for any later version: one lock entry, one
exemption, the two agree, the criteria are unchanged, and the refused
version is absent. The advisory and yanked checks themselves are the
required jobs', which read the live database.

**2026-12-22: ratification.** This pull request flips the spec from
`draft` to `approved`, under the owner's decision of 2026-12-22. The flip
takes effect only through the owner's approval of the `review-exception`
environment on this pull request's run, which the gate enforces and which is
the ratification of record. This entry records that mechanism; it is not
itself evidence of the approval.

## Verification

```verify:cli
# 3.1: serde has one lock entry, and it is not the refused version.
test "$(grep -c '^name = "serde"$' Cargo.lock)" = 1
sh -c '! grep -A1 '\''^name = "serde"$'\'' Cargo.lock | grep -qxF '\''version = "1.0.229"'\'''
# 3.2: serde has one exemption, at the locked version, at the same criteria.
test "$(grep -c '^\[\[exemptions\.serde\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "serde"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.serde\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.serde\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
# 3.1: serde_core has one lock entry, and it is not the refused version.
test "$(grep -c '^name = "serde_core"$' Cargo.lock)" = 1
sh -c '! grep -A1 '\''^name = "serde_core"$'\'' Cargo.lock | grep -qxF '\''version = "1.0.229"'\'''
# 3.2: serde_core has one exemption, at the locked version, at the same criteria.
test "$(grep -c '^\[\[exemptions\.serde_core\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "serde_core"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.serde_core\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.serde_core\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
# 3.1: serde_derive has one lock entry, and it is not the refused version.
test "$(grep -c '^name = "serde_derive"$' Cargo.lock)" = 1
sh -c '! grep -A1 '\''^name = "serde_derive"$'\'' Cargo.lock | grep -qxF '\''version = "1.0.229"'\'''
# 3.2: serde_derive has one exemption, at the locked version, at the same criteria.
test "$(grep -c '^\[\[exemptions\.serde_derive\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "serde_derive"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.serde_derive\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.serde_derive\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
# 3.1: serde_json has one lock entry, and it is not the refused version.
test "$(grep -c '^name = "serde_json"$' Cargo.lock)" = 1
sh -c '! grep -A1 '\''^name = "serde_json"$'\'' Cargo.lock | grep -qxF '\''version = "1.0.154"'\'''
# 3.2: serde_json has one exemption, at the locked version, at the same criteria.
test "$(grep -c '^\[\[exemptions\.serde_json\]\]$' supply-chain/config.toml)" = 1
sh -c 'test "$(grep -A1 '\''^name = "serde_json"$'\'' Cargo.lock | sed -n 2p)" = "$(grep -A1 '\''^\[\[exemptions\.serde_json\]\]$'\'' supply-chain/config.toml | sed -n 2p)"'
grep -A2 '^\[\[exemptions\.serde_json\]\]$' supply-chain/config.toml | grep -qxF 'criteria = "safe-to-deploy"'
```
