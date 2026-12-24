---
id: "235-front-matter-has-one-plain-form"
title: "Front matter has one plain form"
status: approved
kind: "tooling"
created: "2026-12-23"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  YAML can write one value many ways, and the engine accepts them all. A script
  or a reviewer that reads the lines of a `spec.md` can then get another value
  than the engine does. `lint` now reports front matter that is not in one plain
  form, as `L-020`: a note by default, and an error where
  `[lint] require_plain_front_matter` is on. Both spec templates move to the
  plain form.
depends_on:
  - "003-conformance-lint"
  - "046-depends-on-ordinal-monotonicity"
  - "088-the-template-teaches-the-whole-grammar"
establishes:
  - { kind: file, path: "crates/spec-spine-core/src/plain_front_matter.rs" }
extends:
  # 3.2: the diagnostic and its knob.
  - { spec: "003-conformance-lint", unit: "crates/spec-spine-core/src/lint.rs", nature: additive }
  - { spec: "046-depends-on-ordinal-monotonicity", unit: "crates/spec-spine-types/src/config.rs", nature: additive }
  - { spec: "046-depends-on-ordinal-monotonicity", unit: "crates/spec-spine-core/tests/lint.rs", nature: additive }
  # 3.3: the two templates, and the configuration a new corpus starts from.
  - { spec: "088-the-template-teaches-the-whole-grammar", unit: "standards/spec/templates/spec-template.md", nature: corrective }
  - { spec: "054-the-scaffold-ships-what-adopters-wrote", unit: "crates/spec-spine-core/src/scaffold.rs", nature: corrective }
  - { spec: "040-governance-document-gaps", unit: "crates/spec-spine-core/tests/scaffold.rs", nature: additive }
  # The module declaration.
  - { spec: "001-compile-registry", unit: "crates/spec-spine-core/src/lib.rs", nature: additive }
---

# 235: Front matter has one plain form

## 1. Purpose

`status: approved`, `status: "approved"` and `status: approved  # since May` are
one value to the engine. They are three to a script that compares a line, and
people write such scripts: a commit hook, a release checklist, a search over a
tree. The engine offers better reads (`registry show`, `registry list`), but it
is not always at hand, and a corpus should not say two things.

This adds a rule about writing, not about meaning. YAML stays the grammar, and
every spec that is valid today stays valid.

## 2. Territory

- **`crates/spec-spine-core/src/plain_front_matter.rs`** (new).
- The lint, its configuration table and tests, the two spec templates, and the
  `[lint]` section of `docs/configuration.md` (extended).

## 3. Behavior

### 3.1 The plain form

The front matter of a `spec.md` is in the plain form when all of these hold:

- its first line, and the line that closes it, are exactly `---`;
- each line that starts at the margin is `key: value` or `key:` with an unquoted
  key, a list item, a comment, or blank;
- no key at the margin is repeated;
- `status`, and `implementation` where it is given, are each one bare word on
  the line of their key, with one space before it and nothing after it, and it
  is the value the engine read;
- neither `spec.md` nor its directory is a symbolic link.

Lines that are indented are part of the key above them and are free. A BOM,
CRLF and CR are accepted and read as spec 001 reads them.

`implementation: n/a` is plain. Spec 014 accepts it as another spelling of `n-a`
and has it change nothing else.

### 3.2 `L-020`

`lint` MUST report each spec that is not in the plain form once, as `L-020`,
with every departure and its line number.

- By default the severity is `info`. No gate that passes today may fail because
  the engine was upgraded.
- With `[lint] require_plain_front_matter = true` the severity is `error`, so
  `lint` exits 1 without any flag.

A spec whose front matter does not parse is reported by `V-002` alone.

### 3.3 The templates are plain

`standards/spec/templates/spec-template.md` and the template that
`scaffold_init_json` produces wrote the allowed values as a comment after
`status` and `implementation`. The comment MUST move to the line above, so a
spec started from either is plain. The configuration that the scaffold produces
names the new key.

## 4. Out of scope

- Any change to what the engine accepts or how it reads a value.
- Turning the rule on in this repository. The gate runs the pinned release,
  which refuses a key it does not know, so that follows a release. A test holds
  this corpus to the rule until then.
- Rewriting a spec into the plain form.

## 5. Decisions

**D-1 (2026-12-23): a note, not a warning.** Many gates run `lint
--fail-on-warn`. A warning would stop them on upgrade over a spec that is valid.

**D-2 (2026-12-23): only the two lifecycle keys must be bare words.** They are the
ones read by line. A title or a summary needs quotes and blocks.

**D-3 (2026-12-23): refusal is a setting, not a change to the grammar.** Refusing
another spelling at compile would make specs invalid that approved specs accept.

**2026-12-23: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

```verify:cli
cargo test -p spec-spine-core --locked --lib plain_front_matter
cargo test -p spec-spine-core --locked --test lint l020
grep -q '^fn l020_finds_nothing_in_this_corpus' crates/spec-spine-core/tests/lint.rs
grep -q 'require_plain_front_matter' docs/configuration.md
```
