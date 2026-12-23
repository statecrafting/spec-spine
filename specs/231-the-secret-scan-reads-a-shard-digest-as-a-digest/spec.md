---
id: "231-the-secret-scan-reads-a-shard-digest-as-a-digest"
title: "The secret scan reads a shard digest as a digest"
status: approved
kind: "governance"
created: "2026-12-22"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
summary: >
  A registry shard maps each section's heading anchor to the SHA-256 of its
  text. gitleaks' generic-api-key rule reads an anchor holding a word such as
  "key" or "token", beside 64 hex digits, as a credential, so a change fails
  the secret scan over a heading. This adds the project's gitleaks
  configuration with one exemption: that rule, on such a line, in a registry
  shard. Every default rule stays in force everywhere else.
depends_on:
  - "210-profile-28-governs-this-repository"
establishes:
  # A region to the end of the file, so its bytes are hashed (3.3, D-4).
  - { kind: section, file: ".gitleaks.toml", anchor: "secret-scan" }
---

# 231: The secret scan reads a shard digest as a digest

## 1. Purpose

The managed profile runs gitleaks over each change's commits and leaves any
allowlist to the project's own configuration. This repository had none. On
2026-12-22 gitleaks 8.30.1 reported 12 lines in the committed registry shards,
all of this form:

```json
"3-2-extra-keys": "<the section's SHA-256>"
```

The value is a digest the compiler writes. The scan fails when a change adds or
edits such a line, and the remedy sessions found was to reword the heading. A
security control should not decide what a section may be called.

## 2. Territory

- **`.gitleaks.toml`** (new), as the region `secret-scan`.

## 3. Behavior

### 3.1 The default rules stay in force

`.gitleaks.toml` MUST set `[extend] useDefault = true`. Without it, a project
configuration replaces the default rules, and the scan would find nothing.

### 3.2 One exemption, on three conditions together

The configuration MUST carry exactly one allowlist, and a finding is exempt
only when all of these hold:

- the rule is `generic-api-key`;
- the file is `.statecraft/derived/spec-registry/by-spec/<name>.json`; and
- the whole line is one member whose name is lowercase letters, digits and
  hyphens, and whose value is exactly 64 lowercase hex digits.

A further exemption is a change to this spec's requirements and is the owner's.

### 3.3 The file is governed

`.gitleaks.toml` MUST open with a `# region: secret-scan` marker and have no
end marker, and this spec claims that region. The whole file is then in this
spec's index shard: an edit or an appended exemption stales the index, and the
coupling gate refuses it without an edit to its owning spec.

### 3.4 What this gives up

A real secret of exactly 64 lowercase hex digits, alone on such a line in a
registry shard, would not be reported. Those files are generated, and
`spec-spine check` compares each with a fresh compile, so a value added by hand
makes the governance job fail as stale.

## 4. Out of scope

- Other repositories. Each owner-approved copy is its own change there.
- Exempting index shards, or any other generated file. None is reported today.

## 5. Resolved decisions

**D-1 (2026-12-22, the owner's decision of that date): this entry, in this
form, and nothing broader.** Three sibling repositories exempt any 64-digit hex
value anywhere under the derived directory. This one also requires the line's
form and the registry directory.

**D-2 (2026-12-22): how it was tested.** Values were planted in a scratch
repository and scanned with `gitleaks git`, as CI does, with the default rules
and with this file. The only finding that went away was the digest line. Still
reported: an API key under an anchor in the same shard, an API key inside its
summary text, a digest sharing its line with another member, and the same
digest line in an index shard and in a source file.

**D-3 (2026-12-22): the acceptance reads the file and does not run gitleaks.**
The acceptance sweep's runner does not install it, and a block that skipped
when the tool was missing would assert nothing. The managed `secret-scan` job
runs the real tool with this file on every change.

**D-4 (2026-12-22, build): a region claim, not a hashed-input glob.** A
whole-file claim needs a glob in `spec-spine.toml` (`L-008`), and the
policy-isolation guard refuses that file beside `.gitleaks.toml`. The glob
would refuse nothing further: an edit inside the region and an exemption
appended to the file were each tried, and `couple` refused both as `C-001`.

**2026-12-22: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through the owner's approval of the
`review-exception` environment on this pull request's run, which the gate
enforces and which is the ratification of record. This entry records that
mechanism; it is not itself evidence of the approval.

## Verification

Every line fails before the build, because the file does not exist.

```verify:cli
grep -qx 'useDefault = true' .gitleaks.toml
test "$(grep -c '^\[\[' .gitleaks.toml)" -eq 1
grep -qxF 'targetRules = ["generic-api-key"]' .gitleaks.toml
grep -qxF 'condition = "AND"' .gitleaks.toml
grep -qxF 'regexTarget = "line"' .gitleaks.toml
grep -qF '^\.statecraft/derived/spec-registry/by-spec/[^/]+\.json$' .gitleaks.toml
grep -qF '^\s*"[a-z0-9-]+": "[0-9a-f]{64}",?\s*$' .gitleaks.toml
test "$(head -1 .gitleaks.toml)" = '# region: secret-scan'
sh -c '! grep -q "^# *endregion" .gitleaks.toml'
target/release/spec-spine index owner .gitleaks.toml | grep -q '^  231-'
```
