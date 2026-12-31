---
id: "256-a-dependency-names-an-earlier-spec-here"
title: "A dependency names an earlier spec here"
status: approved
kind: "tooling"
created: "2026-12-30"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  This repository's acceptance already refuses a `depends_on` that names a later
  spec, but only in the merge queue, where the refusal stops other changes. This
  turns on the existing lint setting, so the pull request that writes the edge
  is refused itself. It changes this repository's configuration and nothing for
  an adopter.
depends_on:
  - "046-depends-on-ordinal-monotonicity"
extends:
  # 3.1: one setting under `[lint]`.
  - { spec: "061-shipped-is-not-the-same-as-working", unit: "spec-spine.toml", nature: additive }
---

# 256: A dependency names an earlier spec here

## 1. Purpose

Spec 046 added `[lint] require_ordinal_monotonic_depends_on`. When it is on, `lint`
refuses a `depends_on` that names a later spec, with `L-007`. It is off by default, and
046 section 4 left turning it on in this repository as a separate decision.

This corpus is held to the rule all the same. 046's acceptance runs `lint` over a copy of
the corpus with the setting on. The merge queue runs that acceptance only for a change
that can affect it, and a change that files a spec is not one. So such a pull request
merges, and the next engine change in the queue is refused for a fault it did not make.

It happened three times on 2026-10-10. The edges were in 162, 165, 166 and 167, and #449,
#452 and #453 removed them.

## 2. Territory

One line of `spec-spine.toml`, in the `[lint]` table that spec 050 already uses. No code
changes and no file is new.

## 3. Behavior

### 3.1 The setting

`spec-spine.toml` MUST set `require_ordinal_monotonic_depends_on = true` under `[lint]`,
with a comment that names this spec.

`lint` then judges it wherever it runs, and it runs in the governance job of every pull
request. `L-007` is an error, so no other flag is needed.

### 3.2 What an author does instead

A relation to a later spec is declared with the edge that fits, such as `extends` or
`references`, on the unit it concerns, as 162 D-18 did. If the earlier spec cannot be
built before the later one, its number is wrong: a draft that has not merged takes the
next free one.

### 3.3 What does not change

The default stays `false`, for a new repository and for an existing one. 046 3.1 gives the
reason: a corpus can hold another order on purpose.

046's acceptance stays as it is. It asks the question of a copy, and still answers it if
this setting is ever turned off.

## 4. Out of scope

- **Any other repository's setting.** On 2026-12-30 the 0.35.0 engine judged the public
  corpora of the statecrafting organization with the setting on. Seven of nine, this one
  included, have no such edge. rustev has eight and statecraft-cli has three, and the
  configuration of both states `false`. This change does not reach them.
- **A new default for new repositories.**
- **The order of any other edge** (046 section 4).

## 5. Resolved decisions

**D-1 (2026-12-30): the setting, not a new check.** The rule, its code and its message
exist. What was missing is where this repository asks.

**D-2 (2026-12-30): no edge needs repair.** `lint` with the setting on reports nothing
over this repository's 253 specs, and 046's acceptance has held it there.

**2026-12-31: ratification.** Pull request #671 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

The first two commands fail before the build, because the setting is absent. The second
gives two specs, the first of which depends on the second, to this repository's own
configuration. The third checks that this corpus passes with the setting on.

```verify:cli
sh -c 'target/release/spec-spine config show --json | python3 -c "import json,sys; assert json.load(sys.stdin)[\"lint\"][\"require_ordinal_monotonic_depends_on\"] is True"'
sh -c 'set -e; t=$(mktemp -d); cp spec-spine.toml "$t/"; for s in "001-a 002-b" "002-b"; do set -- $s; mkdir -p "$t/specs/$1"; { echo "---"; echo "id: \"$1\""; echo "title: \"T\""; echo "status: draft"; echo "kind: tooling"; echo "created: \"2026-12-30\""; echo "summary: \"s\""; if [ -n "$2" ]; then echo "depends_on: [\"$2\"]"; fi; echo "---"; echo "# $1"; } > "$t/specs/$1/spec.md"; done; ! target/release/spec-spine --repo "$t" lint > "$t/out" 2>&1; grep -q L-007 "$t/out"'
target/release/spec-spine lint --fail-on-warn
```
