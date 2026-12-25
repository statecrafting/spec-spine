---
id: "238-npm-publishes-without-a-stored-token"
title: "npm publishes through trusted publishing only, on a supported Node"
status: approved
kind: tooling
created: "2026-12-25"
implementation: complete
owner: "The spec-spine Authors"
risk: medium
depends_on:
  - "006-distribution"
  - "209-every-registry-package-carries-provenance"
amends:
  # 209 3.1.4 and 3.1.5 require the NPM_TOKEN fallback, and its section 4 keeps
  # it until npm/cli#9969 is fixed. 006 3.6 gates the job on that secret.
  - "209-every-registry-package-carries-provenance"
  - "006-distribution"
extends:
  - { spec: "006-distribution", unit: { kind: file, path: ".github/workflows/release.yml" }, nature: corrective }
  - { spec: "006-distribution", unit: { kind: file, path: "docs/releasing.md" }, nature: corrective }
summary: >
  0.33.0 was the first release whose npm packages were published through trusted
  publishing, all six of them. The stored `NPM_TOKEN` that spec 209 kept as a
  fallback had failed in the same release, because npm asked it for a one-time
  password. This spec removes the fallback, so no long-lived npm credential can
  publish from this repository's release, and moves the job from Node 20, which
  is past its end of life, to Node 24.
---

# 238: npm publishes through trusted publishing only, on a supported Node

## 1. Purpose

Spec 209 kept `NPM_TOKEN` because npm was reported to refuse this repository's
OIDC subject (npm/cli#9969). Release run 51695198626 measured both paths on
2026-12-25:

- the stored token failed with `EOTP` on the first package and published nothing;
- once each package had a trusted publisher, all six 0.33.0 packages were
  published without it. The registry records their publisher as `GitHub Actions`
  with a `trustedPublisher` id; for 0.32.0 it records a user account.

So the fallback did not work when it was needed, and a stored credential that can
publish is a risk that buys nothing. npm has also announced that it is
restricting direct publishing with tokens that bypass two-factor authentication,
the only kind that could work here.

The job runs on Node 20, whose support ended on 2026-04-30. npm documents Node
22.14.0 as the minimum for trusted publishing. Node 20 did work for 0.33.0.

## 2. Territory

The `publish-npm` job in `.github/workflows/release.yml` and the npm section of
`docs/releasing.md`, both spec 006's.

## 3. Behavior

### 3.1 No stored npm credential (amends 209 3.1.4, 3.1.5 and 4, and 006 3.6)

`release.yml` MUST NOT read an npm token. `publish-npm` authenticates through npm
trusted publishing only. When npm refuses the exchange for a package, the job
fails at that package and publishes nothing after it.

`--provenance`, the attestation check, the pinned npm and the `npm-publish`
Environment stay as 209 requires. The `CARGO_REGISTRY_TOKEN` fallback of
`publish-crates` (209 3.3) stays.

### 3.2 A supported Node

`publish-npm` MUST run on Node 22.14 or later. It uses Node 24.

### 3.3 The runbook says how to recover

`docs/releasing.md` MUST state that there is no fallback, and that a refused
package is recovered by correcting its trusted publisher and rerunning the failed
job.

## 4. What this gives up

- If trusted publishing is refused or unavailable, npm cannot be published until
  that is fixed. crates.io, PyPI and the GitHub Release publish in their own jobs,
  so a release can be public there and missing on npm, as 0.33.0 was for about
  three hours. A main package that is not published leaves `npx spec-spine` on the
  previous version, which keeps working.
- A rerun uses the workflow at the tag. Putting a token back would therefore need
  a new version; it cannot rescue one that is already tagged.
- npm/cli#9969 is still open. npm accepted this repository all the same, for a
  reason this repository has not established, and could stop.

## 5. Out of scope

Deleting the `NPM_TOKEN` secret from the `npm-publish` Environment and revoking
the token at npm. Both are the owner's acts, after this change has merged.

## 6. Decisions

**D-1 (2026-12-25): the condition in 209 section 4 is replaced, not met.** 209 lets
the token go once npm/cli#9969 is fixed and a release has published through trusted
publishing. Only the second holds, for npm. The first stood for "trusted
publishing works here", which 0.33.0 shows directly.

**D-2 (2026-12-25): Node 24.** Its support runs to 2028-04-30; Node 22's ends a
year earlier.

**2026-12-25: ratification.** This pull request flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on this pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# 3.1: no npm token anywhere in the release workflow.
sh -c '! grep -qE "NPM_TOKEN|_authToken" .github/workflows/release.yml'
# 3.2: the job names Node 24.
sh -c 'sed -n "/^  publish-npm:/,/^  publish-pypi:/p" .github/workflows/release.yml | grep -qE "^ +node-version: 24$"'
# 3.3: the runbook has no fallback and says how to recover.
sh -c '! grep -q "NPM_TOKEN" docs/releasing.md'
grep -q 'gh run rerun <run-id> --failed' docs/releasing.md
```
