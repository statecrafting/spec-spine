---
id: "230-reference-pages-read-as-pages"
title: "Reference pages read as pages"
status: draft
kind: "tooling"
created: "2026-12-22"
implementation: pending
owner: "The spec-spine Authors"
risk: medium
summary: >
  A generated reference page shows ownership units as raw JSON, names related
  specs without linking them, and opens with the full id before the title
  (#565, items 5 to 7). Each fix changes the bytes of every committed page,
  which spec 166 makes a MAJOR. This draft makes the three changes together,
  once, as `reference-page` 2.0.0.
depends_on:
  - "166-deterministic-reference-documentation"
establishes:
  - { kind: file, path: "crates/spec-spine-core/tests/reference_pages_v2.rs", planned: true }
---

# 230: Reference pages read as pages

## 1. Purpose

A page carries the right facts in a form meant for a parser. The ownership
table prints `{"kind":"directory","path":"crates/rustev-core/"}`. The changes
table lists `amended by` ids that have a page beside this one and does not link
them. The heading is a full slug in a code span, followed by the title.

166 3.13 makes any change to page bytes a MAJOR, because each adopter then
regenerates every page. Three changes in three releases would cost that three
times.

**Now is when it costs least.** On 2026-12-22 no repository under the owner's
workspace commits an export, so the MAJOR has no known page to move.

## 2. Territory

- **`crates/spec-spine-core/tests/reference_pages_v2.rs`** (new, planned).
- The build also changes 166's renderer, its fixtures, the page model's version
  and the documentation. Those edges, and the `amends` edge onto 166, are added
  by the build.

## 3. Behavior

### 3.1 The heading leads with the title

The `header` region MUST open with the ordinal and title, then the full id,
then the summary as a paragraph:

```markdown
# 071: Generated spec reference pages

`071-generated-spec-reference-pages`, from [`specs/071-generated-spec-reference-pages/spec.md`](../../specs/071-generated-spec-reference-pages/spec.md)

The summary, as one paragraph.

- Reference page schema: `2.0.0`
```

An id with no numeric prefix uses the whole id in the ordinal's place.

### 3.2 Ownership units read as what they are

| Unit | Rendered |
|---|---|
| `file` | `` `path` `` (file) |
| `directory` | `` `path/` `` (directory) |
| `section` | `` `file` `` (section `anchor`) |
| `symbol` | `` `id` `` (symbol) |
| any other kind | its kind and value, in the same form |

`planned` stays its own column. The model behind the page keeps the unit as
data, so a consumer that reads JSON loses nothing.

### 3.3 Links

- A related spec MUST link to `<spec-id>.md` when that spec is in the same
  export, and stay plain when it is not. A link to a page this export does not
  write would be broken.
- A `file` or `directory` unit MUST link to its path when the index resolves
  it, and stay plain otherwise.
- Every link is relative to `outputDir`, computed from the request alone, so
  equal inputs still give equal bytes.
- Link targets are percent-encoded where Markdown needs it.

### 3.4 Upgrading

Region ids, their order and the authored `notes` region do not change, so a
2.0.0 engine reads a 1.x page, carries its notes forward, and rewrites the
rest. An adopter runs `reference generate` once. `reference check` reports the
pages as `page-changed` until then.

## 4. Out of scope

- Item 8 of #565, deriving `tested-by` from test filters. A command that names
  a test does not declare which obligation it tests, and 166 acceptance 6
  forbids inferring a relation. Spec 169 already lets an adopter declare one;
  the documentation should say how.
- Templates or per-adopter layout.

## 5. Resolved decisions

**D-1 (2026-12-22, the owner's decision of that date): build all three in one
release.** The MAJOR is free while no one commits pages, and dearer with each
adopter.

**D-2 (2026-12-22, proposed): the index page moves with it.** An index page
shares the axis. Its table already links and needs no other change.

## Verification

Written to fail until the build: the test target does not exist.

```verify:cli
cargo test -p spec-spine-core --test reference_pages_v2 --locked
cargo test -p spec-spine-core --test reference --locked
```
