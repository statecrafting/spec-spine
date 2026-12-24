---
id: "230-reference-pages-read-as-pages"
title: "Reference pages read as pages"
status: approved
kind: "tooling"
created: "2026-12-22"
implementation: complete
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
  - "227-a-reference-export-has-an-index-page"
amends:
  - "166-deterministic-reference-documentation"
  - "227-a-reference-export-has-an-index-page"
amends_verification:
  # 227's block greps for the page version this moves.
  - "227-a-reference-export-has-an-index-page"
establishes:
  - { kind: file, path: "crates/spec-spine-core/tests/reference_pages_v2.rs" }
extends:
  # 3.1 to 3.3: the renderer, its model and schema.
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-core/src/reference.rs" }, nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-types/src/reference.rs" }, nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: { kind: file, path: "crates/spec-spine-types/schemas/reference-page.schema.json" }, nature: additive }
  # 3.4: the MAJOR.
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-types/src/version.rs", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "docs/schema-versioning.md", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: { kind: section, file: "docs/reference-documentation.md", anchor: "reference-documentation" }, nature: additive }
  # The tests that hold a page's bytes, and the requests that name the axis.
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-core/tests/reference.rs", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-core/tests/fixtures/reference/", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-cli/tests/reference.rs", nature: additive }
  - { spec: "166-deterministic-reference-documentation", unit: "crates/spec-spine-cli/tests/reference_examples.rs", nature: additive }
  - { spec: "227-a-reference-export-has-an-index-page", unit: "crates/spec-spine-core/tests/reference_index.rs", nature: additive }
  - { spec: "223-a-stale-reference-ledger-names-its-drift", unit: "crates/spec-spine-cli/tests/reference_stale.rs", nature: additive }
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
- 166's renderer, page model, schema, fixtures and documentation, 227's index
  test, and the axis constant (extended).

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

The summary now opens a line of its own, so a leading Markdown block marker in
it (`# `, `- `, `1. `, a thematic break or a fence) MUST be escaped. An open
fence would otherwise hide the region's closing delimiter. An empty summary
reads `None declared.`.

### 3.2 Ownership units read as what they are

| Unit | Rendered |
|---|---|
| `file` | `` `path` `` (file) |
| `directory` | `` `path/` `` (directory) |
| `section` | `` `file` `` (section `anchor`) |
| `symbol` | `` `id` `` (symbol) |
| any other kind | its kind and value, in the same form |

A `file` unit whose path ends in `/` is a directory. The non-owning references
below the table read the same way and are not linked, because the index does not
resolve them.

`planned` stays its own column. The model behind the page keeps the unit as
data, so a consumer that reads JSON loses nothing.

### 3.3 Links

- A related spec MUST link to `<spec-id>.md` when that spec is in the same
  export, and stay plain when it is not. A link to a page this export does not
  write would be broken. This holds in `changes`, for an `extends` edge's
  target, and for `superseded_by`. The page model lists the linked ids as
  `linkedSpecs`, because the page may carry no fact the model lacks (166 3.3).
- A `file` or `directory` unit MUST link to its path when the index resolves
  it, and stay plain otherwise.
- Every link is relative to `outputDir`, computed from the request alone, so
  equal inputs still give equal bytes.
- Link targets are percent-encoded where Markdown needs it.

### 3.4 Upgrading

Region ids, their order and the authored `notes` region do not change, so a
2.0.0 engine reads a 1.x page, carries its notes forward, and rewrites the
rest. An adopter sets the request's `schemaVersion` to `2.0.0` and runs
`reference generate` once. Until the pages are rewritten, `reference check`
reports them as `page-changed`.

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

**D-3 (2026-12-22, build): `linkedSpecs` is required in the page model.** A
consumer that renders its own page from the model needs the same rule the
Markdown follows, and an absent member would read as "nothing is linked".

**D-4 (2026-12-22, build): a 1.x request is refused, not served.** 166 already
serves only its own MAJOR. The request's members did not change, so it could
have been read, but an adopter who upgrades the engine would then see every
page change without having asked. The refusal is exit 3 and names both versions.

**D-5 (2026-12-22, build): 227's acceptance is carried here with one line
changed.** Its last command pins the page version at `1.0.0`, which this spec
moves. 227's file gains only the note that its block no longer runs (082 3.4).

**2026-12-22: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

The first command fails before the build, because the test target does not
exist.

```verify:cli
cargo test -p spec-spine-core --test reference_pages_v2 --locked
# ---- carried for 227-a-reference-export-has-an-index-page (amends_verification); the page version is 2.0.0 (D-5) ----
cargo test -p spec-spine-core --test reference_index --locked
cargo test -p spec-spine-core --test reference --locked
cargo test -p spec-spine-cli --test reference --locked
grep -qF 'pub const REFERENCE_SPEC_PAGE_VERSION: &str = "2.0.0";' crates/spec-spine-types/src/reference.rs
# ---- 227's block still carries the line it was written with ----
grep -qF 'pub const REFERENCE_SPEC_PAGE_VERSION: &str = "1.0.0";' specs/227-a-reference-export-has-an-index-page/spec.md
```
