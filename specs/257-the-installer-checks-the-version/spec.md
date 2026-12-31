---
id: "257-the-installer-checks-the-version"
title: "The installer checks the version it installs"
status: approved
kind: "tooling"
created: "2026-12-30"
summary: >
  `install.sh` checks an archive's checksum and, when it can, its provenance. It does
  not check that the binary inside is the version that was asked for. This spec makes it
  ask the binary for its version before installing it, and refuse any other answer.
implementation: complete
owner: "The spec-spine Authors"
risk: low
depends_on:
  - "006-distribution"
  - "149-the-installer-is-tested"
establishes:
  - { kind: file, path: "crates/spec-spine-cli/tests/installer_version.rs" }
extends:
  # 3.1: the check, between extraction and installation.
  - { spec: "006-distribution", unit: "install.sh", nature: additive }
---

# 257: The installer checks the version it installs

## 1. Purpose

`install.sh` installs the release named by `SPEC_SPINE_VERSION`, or the latest one. It
checks that the archive matches its `.sha256` sidecar and, when `gh` is available, that
this repository built it. It then installs the binary and suggests `spec-spine --version`
to the user.

Nothing compares the binary with the tag that was asked for. An archive that holds another
version would be installed, and the script would report the tag as installed.

## 2. Territory

- `install.sh`: the check.
- `crates/spec-spine-cli/tests/installer_version.rs` (new): its tests.

## 3. Behavior

### 3.1 The check

After it extracts the archive and before it installs anything, `install.sh` MUST run the
extracted binary with `--version`. The answer MUST be exactly `spec-spine <version>`, where
`<version>` is the tag without its leading `v`. When `latest` was asked for, the tag is the
one it resolved to.

On any other answer the script MUST exit `1`, install nothing, leave an earlier
installation as it was, and name both the answer and the version asked for.

The check MUST NOT depend on `gh`, and no environment variable turns it off.

### 3.2 A binary that does not run

A binary that cannot run on this host gives no version, so it is refused in the same way.
The message says that it gave none.

## 4. Out of scope

- The npm and PyPI packages, and `scripts/statecraft/install-spec-spine.sh`, which makes
  this comparison already.
- What the checksum and the provenance check do.

## 5. Resolved decisions

**D-1 (2026-12-30): the binary is asked, not the archive's name.** The name is what the
script itself requested, so comparing it with the tag proves nothing.

**D-2 (2026-12-30): the tests are a file of their own.** `scripts/test-install.sh` prints a
fixed count of seven cases, which two approved acceptance blocks check. Two more cases there
would replace both blocks for no gain.

**D-3 (2026-12-30): every published release passes.** Release binaries answer with their
own tag's version; `v0.1.0`, `v0.5.0`, `v0.20.0` and `v0.35.0` were installed and asked. No
release has a pre-release tag.

**2026-12-31: ratification.** Pull request #669 flips the spec from `draft` to
`approved`. The flip takes effect only through two acts of the owner, which the
gate enforces and which together are the ratification of record: the approval of
the `review-exception` environment on that pull request's run, and the owner's
key signature over its exact head. This entry records that mechanism; it is not
itself evidence of either act.

## Verification

```verify:cli
# 3.1, 3.2: another version, no version and a failing binary are refused; the asked one installs.
sh -c 'cargo test -p spec-spine-cli --locked --test installer_version -- --exact a_binary_of_another_version_is_refused a_binary_that_gives_no_version_is_refused an_earlier_installation_is_left_as_it_was the_version_asked_for_is_installed 2>&1 | grep -q "test result: ok. 4 passed; 0 failed"'
# The seven cases of spec 149 still pass.
sh -c 'sh scripts/test-install.sh | grep -qx "install.sh: 7 of 7 cases passed"'
```
