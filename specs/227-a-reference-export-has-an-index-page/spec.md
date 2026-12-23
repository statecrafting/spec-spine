---
id: "227-a-reference-export-has-an-index-page"
title: "A reference export has an index page"
status: approved
kind: "tooling"
created: "2026-12-22"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  `reference generate` (spec 166) writes one page per spec and no page that
  lists them, so an adopter hand-writes a README that either goes stale or
  lists nothing (#565, item 1). This spec adds an optional `index` to the
  export request: one page with an authored introduction and a generated table
  of every exported spec, covered by `reference check` like any other page. It
  is off unless asked for, and no existing page changes by a byte.
depends_on:
  - "166-deterministic-reference-documentation"
amends:
  - "166-deterministic-reference-documentation"
establishes:
  - { kind: file, path: "crates/spec-spine-core/tests/reference_index.rs" }
extends:
  # 3.1 to 3.4: the request member, the page, its check and its model.
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-core/src/reference.rs" }, nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-types/src/reference.rs" }, nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-types/schemas/reference-page.schema.json" }, nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: { kind: section, file: "docs/reference-documentation.md", anchor: "reference-documentation" }, nature: additive }
  # 3.5: the axis moves one MINOR.
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-types/src/version.rs", nature: additive }
  # The new names are exported, and the shared references describe them.
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-core/src/lib.rs", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-types/src/lib.rs", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "docs/api.md", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "docs/cli-reference.md", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "docs/schema-versioning.md", nature: additive }
---

# 227: A reference export has an index page

## 1. Purpose

Spec 166 3.1 and its D-1 give an export one page kind and no index, on the
ground that navigation is narrative and belongs to authored documentation. The
first adopter of the export (statecrafting/rustev, #565) found that a table of
specs is not narrative: id, title, status, implementation and summary are
registry facts, and an authored copy of them goes stale without anything
saying so. Its README could list the specs and drift, or list none.

This spec amends 166 3.1, D-1 and section 5 on that one point. The table is
generated and checked. The narrative around it stays authored, in a region the
generator carries forward.

## 2. Territory

- **`crates/spec-spine-core/src/reference.rs`**,
  **`crates/spec-spine-types/src/reference.rs`** and
  **`reference-page.schema.json`** (166's): the request member, the index
  page, its check and its model.
- **`crates/spec-spine-types/src/version.rs`**: the axis (3.5).
- **`docs/reference-documentation.md`** (166's section): the adopter text.
- The two crates' **`lib.rs`** exports, and **`docs/api.md`**,
  **`docs/cli-reference.md`** and **`docs/schema-versioning.md`**: the new
  names and members, where 166's already are.
- **`crates/spec-spine-core/tests/reference_index.rs`** (new): the tests.

## 3. Behavior

### 3.1 The request names the page

An export request MAY carry `index`, a file name such as `"README.md"`. The
page is `<outputDir>/<index>`. The name MUST be one plain file name ending in
`.md`, starting with an ASCII letter or digit and holding only ASCII letters,
digits, `-`, `_` and `.`. It MUST NOT be a spec page's name in any letter case,
exported or not. Any other value is a usage error (exit 3).

Absent or null, the export is exactly what it was: no index page, and no
finding about a file that happens to be there.

### 3.2 The page

The page has two regions, delimited and escaped as 166 3.5 and 3.6 define:

| Region | Kind | Content |
|---|---|---|
| `intro` | authored, first | human text, carried forward verbatim |
| `specs` | generated | `## Specs`, then one row per exported spec in registry order |

A row holds the spec's id as a link to `<spec-id>.md`, its title, `status`,
`implementation` and summary, all from the registry record. An absent
`implementation` reads `None declared.`, as on the spec's own page.

`intro` follows the rules of 166's `notes`: LF-normalized, at most 65536
bytes, no line that reads as a delimiter. The page is subject to
`maxPageBytes`, and does not count toward `maxPages`.

### 3.3 Generation never overwrites authored text

An existing file at the index path that is not a well-formed index page is
malformed: `reference generate` refuses (exit 2), says how to adopt the file,
and writes nothing at all. A symbolic link or a directory there refuses as a
containment failure. When a request stops naming an index, the file is left
where it is, because nothing then says it was this export's.

### 3.4 The check and the model

`reference check` compares the index page as it compares a spec page, with the
same finding kinds: `page-missing`, `page-changed` naming `specs`, and
`page-malformed`. The index is never `page-orphaned`.

`reference model --json` carries the index's model as `index`, absent when the
request names none. `generate` and the pages facade list the index page after
every spec page.

### 3.5 No committed page changes

The `reference-page` axis moves to `1.1.0`, additively. A request that says
`1.0.0` is served as before.

A spec page prints its schema version in its `header` region. That line, and
the page model's `schemaVersion`, MUST state the version of the spec page
itself, which stays `1.0.0`, and MUST NOT move with an addition elsewhere on
the axis. Otherwise this release would turn every adopter's committed pages
`page-changed` for a feature they had not asked for.

## 4. Out of scope

- Items 2 and 5 to 8 of #565. Item 2, reading a declared export in
  `spec-spine check`, changes what a gate verb judges. Items 5 to 7 change the
  bytes of every committed page.
- Grouping, sorting or filtering the table, and custom columns.
- Committing an export in this repository (166 D-9).

## 5. Resolved decisions

**D-1 (2026-12-22): the page carries no `inputs` region.** A digest per spec
would stale the index on every edit to any spec. The check regenerates and
compares, so the page is stale exactly when a field it shows has moved.

**D-2 (2026-12-22): `intro` is first, where `notes` is last.** An index is read
from the top, and an adopter's title and opening belong above the table.

**D-3 (2026-12-22): the summary column is whole.** Truncating it would need a
rule for where, and a cut summary reads as a complete one (166 D-7).

**D-4 (2026-12-22): a `1.0.0` request may name an `index`.** Versions of the
engine before this one refuse the member as unknown whatever the request says,
so requiring `1.1.0` would add a second refusal that protects nobody.

**D-5 (2026-12-22, build): the page's version is not an axis.**
`REFERENCE_SPEC_PAGE_VERSION` sits in `reference.rs` with the page's other
constants, not in `version.rs`: every version constant there is a schema axis
that the compatibility map must name (162), and no consumer negotiates this
one.

**2026-12-22: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

> **Superseded acceptance (2026-12-22).** This block no longer runs.
> `230-reference-pages-read-as-pages` declares this spec in `amends_verification` and carries the
> complete block with the spec page's version at `2.0.0` (spec 230 D-5).
> The commands below remain unchanged.

The test target does not exist before the build, so the first command fails
there. The second is 166's own suite, which holds the spec pages' bytes.

```verify:cli
cargo test -p spec-spine-core --test reference_index --locked
cargo test -p spec-spine-core --test reference --locked
cargo test -p spec-spine-cli --test reference --locked
grep -qF 'pub const REFERENCE_SPEC_PAGE_VERSION: &str = "1.0.0";' crates/spec-spine-types/src/reference.rs
```
