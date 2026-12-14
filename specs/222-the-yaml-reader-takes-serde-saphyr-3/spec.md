---
id: "222-the-yaml-reader-takes-serde-saphyr-3"
title: "The YAML reader takes serde-saphyr 3"
status: approved
kind: "tooling"
created: "2026-12-14"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
depends_on:
  - "213-the-cargo-group-moves-the-vet-records"
summary: >
  Dependabot's cargo group (#558) moves `serde-saphyr` to 3.0.0, a major
  release that changes how tags, quoted scalars and radix prefixes are read,
  with `granit-parser` 3.0.1 and `sha2` 0.11.3. Read through spec 196's
  reader, 3.0.0 departs from the `serde_yaml` 0.9 baseline in one place: an
  uppercase radix prefix (`0XFF`) becomes an integer. The reader sets the
  option that keeps it a string. In five other places 3.0.0 returns to the
  baseline 2.2.0 had silently left: an integer past 64 bits, the local tags
  `!int` and `!str`, and `!!null` on a value are refused again. Six parity
  rows pin both, and the three `cargo vet` exemptions follow the lock.
amends:
  # 213 3.1 recorded the pin at 2.2.0; 3.1 below records it at 3.0.0.
  - "213-the-cargo-group-moves-the-vet-records"
amends_sections: ["3"]
extends:
  # 3.2: the reader keeps a radix prefix lowercase.
  - { spec: "196-yaml-parsing-moves-off-unsafe-libyaml", unit: { kind: file, path: "crates/spec-spine-types/src/yaml.rs" }, nature: corrective }
  # 3.3: six parity rows, each with its serde_yaml column.
  - { spec: "196-yaml-parsing-moves-off-unsafe-libyaml", unit: { kind: file, path: "crates/spec-spine-types/tests/yaml_parity.rs" }, nature: additive }
  # 3.4: the three exemptions move to the locked versions.
  - { spec: "200-the-dependency-policy-has-an-owner-and-records", unit: { kind: file, path: "supply-chain/config.toml" }, nature: additive }
references:
  - { unit: { kind: file, path: "Cargo.toml" }, role: "the workspace dependency pin" }
  - { unit: { kind: file, path: "Cargo.lock" }, role: "the locked tree the pin resolves to" }
---

# 222: The YAML reader takes serde-saphyr 3

## 1. Purpose

Dependabot's #558 moves the exact `serde-saphyr` pin from 2.2.0 to 3.0.0,
`granit-parser` from 2.2.0 to 3.0.1 and `sha2` from 0.11.1 to 0.11.3. It
builds, every existing parity row holds, and the determinism job's shard
trees are byte-identical on all four triples. It still fails two required
jobs: `supply-chain`, because `cargo vet` has no exemption for the three new
versions, and so `ci-gate`.

The build passing says little. 3.0.0's changelog changes how tags, quoted
scalars, mapping keys and radix prefixes are read, and the parity table had
no row for any of them. Sixty-one inputs taken from that changelog were run
through spec 196's reader options under both versions; eleven answered
differently. The same inputs were run through `serde_yaml` 0.9.34, the
reader spec 196 D-6 takes as the baseline:

| Input | `serde_yaml` 0.9.34 | 2.2.0 | 3.0.0 |
|---|---|---|---|
| `0XFF`, `0O17`, `0B11` | string | string | integer |
| an integer past `u64`, either sign | refused | float | refused |
| `!int 16`, `!str x`, `!str` on a key | local tag | core tag applied | refused |
| `!!null foo` | refused | null | refused |

Only the first row is a regression. In the other three 3.0.0 is the version
that agrees with the baseline, and 2.2.0 had departed from it without a
decision or a row recording it.

## 2. Territory

- **`Cargo.toml`, `Cargo.lock`**: the pin and the locked tree (#558's
  change, carried unchanged).
- **`crates/spec-spine-types/src/yaml.rs`** (196's): one option line and one
  line of the module comment.
- **`crates/spec-spine-types/tests/yaml_parity.rs`** (196's): six rows.
- **`supply-chain/config.toml`** (200's): three exemption versions.

## 3. Behavior

### 3.1 The pin is 3.0.0 (amends 213 3.1)

The workspace pins `serde-saphyr = "=3.0.0"`, default features off and
`deserialize` on, with `granit-parser` 3.0.1 under it. Both crates still
declare `#![forbid(unsafe_code)]`. No option 196's reader sets was renamed
or removed in 3.0.0, so the reader compiles unchanged apart from 3.2.

### 3.2 A radix prefix is lowercase only

The reader sets `options.lowercase_radix_prefixes_only = true`. `0x1F`,
`0o17` and `0b11` are still integers; `0XFF`, `0O17` and `0B11` are strings,
as `serde_yaml` and 2.2.0 read them. 3.0.0's default reads them as integers,
which would turn a string-valued extra key into a number in the registry.

### 3.3 The parity table pins the changelog's cases

`yaml_parity.rs` gains six rows. Each row's `serde_yaml` and `now` columns
agree, so the list of decided divergences does not change:

| Row | Outcome |
|---|---|
| uppercase radix prefixes | the three strings |
| past u64 | `V-002` |
| past i64 negative | `V-002` |
| local tag !int | `V-002` |
| local tag !str | `V-002` |
| a core null tag on a value | `V-002` |

Under 2.2.0 every row except the first fails; under 3.0.0 without 3.2's
option, the first fails. Both were run for this spec.

### 3.4 The vet exemptions follow the version (amends 213 3.2)

`supply-chain/config.toml` exempts `granit-parser` 3.0.1, `serde-saphyr`
3.0.0 and `sha2` 0.11.3, each as one entry at the unchanged
`safe-to-deploy` criteria. `cargo vet --locked` reports 51 crates fully
audited and 124 exempted, the counts before.

## 4. Out of scope

- Replacing any of the three exemptions with an audit (200 section 4).
- The options 3.0.0 adds that 196's reader does not need
  (`local_tags_as_maps`, `block_scalar_indent_at_least_one`,
  `reject_tagged_field_names`): their defaults change nothing a row pins.
- `yaml_workflow_parity.rs`: every workflow it reads holds unchanged.

## 5. Resolved decisions

**D-1 (2026-12-14): the `serde_yaml` column of the new rows is derived, not
captured from the removed reader.** 196 D-6 captured its columns by running
the table against the pre-196 frontmatter reader, which no longer exists.
The new rows' column comes from `serde_yaml` 0.9.34's `Value` parse of each
input, run for this spec: the past-`u64` integers and `!!null foo` are
errors, which that reader reported as `V-002`; `!int` and `!str` parse as a
tagged value, which on an extra key it refused as `V-002`, exactly as the
existing `custom tag` row records for `!custom`. The uppercase prefixes
parse as strings.

**D-2 (2026-12-14): 3.0.0's new refusals are kept, not undone.** Turning
`!int 16` back into `16`, or an integer past `u64` back into a float, would
take a visitor change that restores 2.2.0's departure from the baseline,
not the baseline. 196 D-5 refuses an unknown tag everywhere; `!int` and
`!str` are local tags under YAML 1.2, so they now fall under D-5 as
`!custom` does.

**D-3 (2026-12-14): the exemptions move rather than audits being added.**
205 section 3.3, 213 D-1 and 221 D-1 are the precedent. A major version of
the YAML reader is the case that most warrants an audit; this spec keeps the
crate at the trust it already had and leaves the audit to 200 section 4.

**D-4 (2026-12-14): 213's acceptance is not carried.** 213 D-3 made its
block assert agreement between the pin, the lock and each exemption rather
than a version, so it holds at 3.0.0 unchanged, and this spec does not
restate it.

**D-5 (2026-12-14): the change lands as two pull requests.** The
`governance` job's policy-isolation guard refuses a pull request that changes
the dependency and vet records (`Cargo.toml`, `Cargo.lock`,
`supply-chain/config.toml`) together with code. The first pull request
carries the pin, the lock, the exemptions and this spec at
`implementation: in-progress`; the second, stacked on it, carries 3.2 and
3.3 and flips the spec to `complete`. Between the two merges `main` reads
an uppercase radix prefix as an integer. No release is cut in that window.
The 3.2 option cannot land first, because 2.2.0 has no such option.

**2026-12-14: ratification.** This pull request flips the spec from
`draft` to `approved`. The flip takes effect only through the owner's
approval of the `review-exception` environment on this pull request's run,
which the gate enforces and which is the ratification of record.
This entry records that mechanism; it is not itself evidence of the
approval.

## Verification

```verify:cli
# 3.1: the pin is exact, and the locked tree carries that version only.
grep -qE '^serde-saphyr = \{ version = "=[0-9]+\.[0-9]+\.[0-9]+", default-features = false, features = \["deserialize"\] \}$' Cargo.toml
test "$(grep -c '^name = "serde-saphyr"$' Cargo.lock)" = 1
sh -c 'test "version = \"$(sed -n '\''s/^serde-saphyr = { version = "=\([0-9.]*\)".*/\1/p'\'' Cargo.toml)\"" = "$(grep -A1 '\''^name = "serde-saphyr"$'\'' Cargo.lock | sed -n 2p)"'
# 3.2: the reader keeps a radix prefix lowercase.
grep -qxF '    options.lowercase_radix_prefixes_only = true;' crates/spec-spine-types/src/yaml.rs
# 3.3: the new rows are in the table, and the table holds.
grep -qF '"uppercase radix prefixes",' crates/spec-spine-types/tests/yaml_parity.rs
grep -qF '"past u64",' crates/spec-spine-types/tests/yaml_parity.rs
grep -qF '"local tag !int",' crates/spec-spine-types/tests/yaml_parity.rs
grep -qF '"a core null tag on a value",' crates/spec-spine-types/tests/yaml_parity.rs
cargo test -p spec-spine-types --locked --test yaml_parity
# 3.4: each exemption is one entry, at a version the lock carries, at unchanged criteria.
sh -c 'for c in granit-parser serde-saphyr sha2; do test "$(grep -c "^\[\[exemptions\.$c\]\]\$" supply-chain/config.toml)" = 1 || exit 1; test "$(grep -A1 "^name = \"$c\"\$" Cargo.lock | sed -n 2p)" = "$(grep -A1 "^\[\[exemptions\.$c\]\]\$" supply-chain/config.toml | sed -n 2p)" || exit 1; grep -A2 "^\[\[exemptions\.$c\]\]\$" supply-chain/config.toml | grep -qxF "criteria = \"safe-to-deploy\"" || exit 1; done'
```
