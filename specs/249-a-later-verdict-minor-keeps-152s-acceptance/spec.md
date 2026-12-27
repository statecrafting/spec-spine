---
id: "249-a-later-verdict-minor-keeps-152s-acceptance"
title: "A later verdict MINOR keeps 152's acceptance"
status: approved
kind: "test"
created: "2026-12-26"
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "152-a-refusal-says-what-it-is-in-every-form"
amends:
  - "152-a-refusal-says-what-it-is-in-every-form"
amends_verification:
  - "152-a-refusal-says-what-it-is-in-every-form"
summary: >
  Spec 152's acceptance asks for a verdict envelope at exactly `1.1.0`, the
  version its build moved to. The next additive member moves it again, and the
  line then fails on a change 152 has nothing to do with. This spec carries
  152's block unchanged except that line, which now asks for `1.1.0` or a later
  MINOR of the same MAJOR.
---

# 249: A later verdict MINOR keeps 152's acceptance

## 1. Purpose

Spec 152 section 3.4 moved the verdict schema from `1.0.0` to `1.1.0`, and its
acceptance compares the emitted `schemaVersion` with that exact value. The
comparison holds only until the next MINOR. Spec 245 needs one (its D-1): the
report of `verify --json` gains an optional member, and the version becomes
`1.2.0`. The merge queue runs 152's block against that build and refuses it.

Measured on 2026-12-26 on the build of 245: the five commands before this line
pass, and this one exits 1.

What 152 required is the move past `1.0.0` in the same MAJOR. A later MINOR only
adds (`docs/schema-versioning.md`), so it keeps what 152 asserted. Spec 224
corrected the same defect in 163's acceptance for the read axis.

## 2. Territory

This spec establishes nothing. It edits 152 only to add spec 082 section 3.4's
note above 152's block, and leaves the block unchanged below it.

## 3. Behavior

### 3.1 152's block is carried

`spec-spine verify 152` MUST run this spec's block, which carries every command
and comment of 152's block unchanged except the line 3.2 names and the comment
above it.

### 3.2 The version line states the requirement

The line MUST pass when the emitted verdict version has MAJOR `1` and a MINOR of
`1` or more. It MUST fail on `1.0.x`, on another MAJOR, and when no envelope can
be read.

## 4. Out of scope

- The build of spec 245, which this unblocks and does not contain.
- Tests that pin the version. A test is edited with the change that moves it.

## 5. Resolved decisions

**D-1 (2026-12-26): filed and built together.** An `amends_verification` edge
replaces 152's block the moment it merges, so the carried block lands with it
and this spec is filed `complete`, as 224 was (its D-1).

**D-2 (2026-12-26): a floor, not `1.2.0`.** An exact value would fail again at
the next MINOR (224 D-2).

**2026-12-27: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# ---- carried for 152-a-refusal-says-what-it-is-in-every-form (amends_verification); the version line admits a later MINOR (249 3.2) ----
# Self-contained: every line below uses the release build.
cargo build --release --locked
# 3.1: an unresolved claim alone reads fresh, with the claim in its own member,
# in both `check --json` and `index check --json`; both still exit 1.
sh -c 'T="${TMPDIR:-/tmp}/ss152a"; B="$PWD/target/release/spec-spine"; rm -rf "$T" && mkdir -p "$T/specs/001-a" "$T/src" && printf -- "---\nid: \"001-a\"\ntitle: \"A\"\nstatus: approved\ncreated: \"2026-09-25\"\nimplementation: complete\nsummary: \"s\"\nestablishes:\n  - \"src/missing.rs\"\n---\n# a\n" > "$T/specs/001-a/spec.md" && "$B" --repo "$T" compile >/dev/null 2>&1 && "$B" --repo "$T" index >/dev/null 2>&1 || exit 1; "$B" --repo "$T" check --json > "$T.c" 2>/dev/null; c=$?; "$B" --repo "$T" index check --json > "$T.i" 2>/dev/null; i=$?; python3 -c "import json,sys; c=json.load(open(sys.argv[1])); i=json.load(open(sys.argv[2])); ok=lambda r: r[\"fresh\"] is True and [(v[\"code\"], v[\"path\"]) for v in r[\"unresolvedClaims\"]] == [(\"I-004\", \"src/missing.rs\")] and \"stale shard\" not in json.dumps(r); sys.exit(0 if c[\"exitCode\"] == 1 and i[\"exitCode\"] == 1 and ok(c[\"report\"][\"index\"]) and ok(i[\"report\"]) else 1)" "$T.c" "$T.i" 2>/dev/null; r=$?; rm -rf "$T" "$T.c" "$T.i"; test $c -eq 1 && test $i -eq 1 && test $r -eq 0'
# 3.1: a drifted shard is still stale, and a report without claims has no claims member (a control that holds on 0.27.0).
sh -c 'T="${TMPDIR:-/tmp}/ss152b"; B="$PWD/target/release/spec-spine"; rm -rf "$T" && mkdir -p "$T/specs/001-a" "$T/src" && printf "pub fn a() {}\n" > "$T/src/a.rs" && printf -- "---\nid: \"001-a\"\ntitle: \"A\"\nstatus: approved\ncreated: \"2026-09-25\"\nimplementation: complete\nsummary: \"s\"\nestablishes:\n  - \"src/a.rs\"\n---\n# a\n" > "$T/specs/001-a/spec.md" && "$B" --repo "$T" compile >/dev/null 2>&1 && "$B" --repo "$T" index >/dev/null 2>&1 && mkdir -p "$T/specs/002-b" && sed "s/001-a/002-b/" "$T/specs/001-a/spec.md" > "$T/specs/002-b/spec.md" || exit 1; "$B" --repo "$T" check --json > "$T.c" 2>/dev/null; c=$?; python3 -c "import json,sys; x=json.load(open(sys.argv[1]))[\"report\"][\"index\"]; sys.exit(0 if x[\"fresh\"] is False and \"unresolvedClaims\" not in x else 1)" "$T.c"; r=$?; rm -rf "$T" "$T.c"; test $c -eq 1 && test $r -eq 0'
# 3.2: the four reads of 1.2 each write an error envelope on stdout under --json.
sh -c 'T="${TMPDIR:-/tmp}/ss152c"; B="$PWD/target/release/spec-spine"; rm -rf "$T" "$T.s" && mkdir -p "$T/specs/001-a" "$T/src" && printf -- "---\nid: \"001-a\"\ntitle: \"A\"\nstatus: approved\ncreated: \"2026-09-25\"\nimplementation: complete\nsummary: \"s\"\nestablishes:\n  - \"src/missing.rs\"\n---\n# a\n" > "$T/specs/001-a/spec.md" && printf "{\"id\": \"W-1\", \"ownSpec\": \"001\", \"mutable\": [\"src/missing.rs\"]}\n" > "$T.s" && "$B" --repo "$T" compile >/dev/null 2>&1 && "$B" --repo "$T" index >/dev/null 2>&1 || exit 1; r=0; e() { verb=$1; kind=$2; shift 2; "$B" --repo "$T" "$@" > "$T.o" 2>/dev/null; rc=$?; python3 -c "import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if d[\"outcome\"] == \"finding\" and d[\"exitCode\"] == 1 and d[\"verb\"] == sys.argv[2] and d[\"error\"][\"kind\"] == sys.argv[3] else 1)" "$T.o" "$verb" "$kind" 2>/dev/null && test $rc -eq 1 || { echo "$verb: exit $rc, no $kind envelope on stdout"; r=1; }; }; e index.coverage validation index coverage --json; e index.owner validation index owner src/missing.rs --json; e scope.evaluate validation scope evaluate --scope "$T.s" --json; e registry.show not-found registry show 999 --json; rm -rf "$T" "$T.s" "$T.o"; exit $r'
# 3.3: the compact refusal names the ':' rule, and still exits 2.
sh -c 'T="${TMPDIR:-/tmp}/ss152d"; B="$PWD/target/release/spec-spine"; g() { git -C "$T" -c user.name=v -c user.email=v@v -c commit.gpgsign=false "$@"; }; rm -rf "$T" && mkdir -p "$T/specs/000-a" "$T/rules" "$T/docs" && printf "r\n" > "$T/rules/one.md" && printf "see \140rules/one.md\140\n" > "$T/docs/note.md" && printf -- "---\nid: \"000-a\"\ntitle: \"A\"\nstatus: approved\ncreated: \"2026-09-25\"\nimplementation: complete\nsummary: \"s\"\n---\n# a\n\nBody.\n" > "$T/specs/000-a/spec.md" && printf "retire:\n  - path: \"C:rules/one.md\"\n    kind: file\n    forms:\n      citation: \"x\"\n" > "$T/plan.yaml" && g init -q && g add -A && g commit -qm base || exit 1; "$B" --repo "$T" compact --plan-file "$T/plan.yaml" --plan > /dev/null 2> "$T.e"; rc=$?; grep -q "C:rules/one.md.*a drive, drive-relative or stream form on Windows" "$T.e"; g=$?; test $g -eq 0 || cat "$T.e"; rm -rf "$T" "$T.e"; test $rc -eq 2 && test $g -eq 0'
# 3.4 (D-1): the envelope says verdict 1.1.0 or a later MINOR (249 3.2); on the 0.27.0 binary it says 1.0.0.
sh -c '"$PWD/target/release/spec-spine" check --json 2>/dev/null | python3 -c "import json,sys; v=[int(n) for n in json.load(sys.stdin)[\"schemaVersion\"].split(\".\")]; sys.exit(0 if len(v) == 3 and v[0] == 1 and v[1] >= 1 else 1)"'
# 3.4: the conformance test still holds every envelope to the embedded schema.
cargo test -p spec-spine-core --locked --test conformance
# ---- 249's own: 152's block still holds its exact line (spec 037 3.1) ----
grep -qF 'json.load(sys.stdin)[\"schemaVersion\"] == \"1.1.0\"' specs/152-a-refusal-says-what-it-is-in-every-form/spec.md
```
