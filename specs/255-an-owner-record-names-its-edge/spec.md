---
id: "255-an-owner-record-names-its-edge"
title: "An owner record names its edge"
status: draft
kind: "tooling"
created: "2026-12-30"
implementation: pending
owner: "The spec-spine Authors"
risk: low
summary: >
  `index owner --json` says which edge makes a spec an owner only inside
  `claim`, a sentence for people. A gate that must tell `extends` from
  `establishes` reads the end of that sentence. Each record now carries `edge`,
  the edge's own name, and leaves it out when there is no name to give.
depends_on:
  - "048-the-ledger-answers-what-consumers-rebuild"
  - "254-each-read-document-has-its-own-version"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/owner_edge.rs", planned: true }
---

# 255: An owner record names its edge

## 1. Purpose

`index owner --json` answers with one record for each claim:

```json
{ "claim": "src/lint.rs (extends)", "kind": "unit", "specId": "036-declared-state-dir" }
```

`kind` says how the claim is made: a unit, a package's floor, a `// Spec:` header, or
inherited. It does not say which edge. That stands only in `claim`, which spec 048 wrote
for a person to read.

A consumer needs the edge. The Statecraft gate refuses a change to a path that a draft
`establishes`, and lets one through that a draft only `extends`, unless the change edits
that draft. It reads the word at the end of `claim`, so a rewording here would change
what it admits. Its owner decided on 2026-12-13 to ask for a typed member
(statecraft-cli spec 158, section 5), and the gate already reads one when it is present.

## 2. Territory

- **`crates/spec-spine-cli/tests/owner_edge.rs`** (new): the tests.

The build also changes the owner query in the core index module, the recorded shape and
version of spec 254, and the documentation. Those edges come with the build.

## 3. Behavior

### 3.1 The member

Each record of `index owner --json` gains `edge`:

| `kind` | `edge` |
|---|---|
| `unit` | the edge that carries the claim: `establishes`, `extends`, `refines`, `supersedes`, `amends`, `co_authority` or `constrains` |
| `floor` | `establishes` |
| `header` | `establishes` |
| `inherited`, by supersession | `supersedes` |
| `inherited`, by an amendment or an amendment record | `amends` |
| `inherited`, with no relation to name | absent |

- The words MUST be the front matter's own keys.
- `extends` MUST appear only on a record whose own claim is a direct `extends`. A spec
  that inherits a unit its predecessor extended is `supersedes`.
- When a spec has several claims on the path, each record MUST carry its own edge, as
  each has its own `claim` today.
- An absent `edge` means that the engine has no edge to name. A consumer MUST NOT read it
  as any particular one.

### 3.2 What does not change

`claim`, `kind`, `specId`, the set of owners, their order and the text form stay as they
are. No verdict of `couple` or `index coverage` reads `edge`.

### 3.3 The version

It is a new member that changes the meaning of no other, so the `documentVersion` of
`index owner` takes a MINOR, and so does the shared `schemaVersion` (spec 254 3.3, spec
074 3.4). A later spec that adds a word to 3.1 says so and moves the version by 254 3.3.

## 4. Out of scope

- **`index overlap`.** Its claims already name their edge in `source` (spec 244).
- **The text form.** It shows `claim`.
- **What a consumer does with an edge.** That is its own rule.

## 5. Resolved decisions

**D-1 (2026-12-30): the real word, not only two.** The request named `establishes` and
`extends`. A `refines` claim is neither, and this corpus has three. Calling it
`establishes` would be false. The consumer that asked treats every word but those two as
one it cannot read, and refuses as it would for `establishes`, so its result does not
change.

**D-2 (2026-12-30): a floor and a header are `establishes`.** Neither is an edge in the
front matter. Both claim the file outright and add to no other spec, which is what
`establishes` says. The same consumer already reads a floor that way.

**D-3 (2026-12-30): absent, not a word for "unknown".** An owner with no relation to name
has no edge, and a word for that would look like one.

## Verification

The test target does not exist before the build, so the first command fails there. The
second asks the built engine about a file with a floor, an `establishes` and an `extends`.

```verify:cli
cargo test -p spec-spine-cli --test owner_edge --locked
sh -c 'target/release/spec-spine index owner crates/spec-spine-core/src/lint.rs --json | python3 -c "import json,sys; e={(o[\"kind\"],o.get(\"edge\")) for o in json.load(sys.stdin)[\"owners\"]}; assert {(\"floor\",\"establishes\"),(\"unit\",\"establishes\"),(\"unit\",\"extends\")} <= e, e"'
```
