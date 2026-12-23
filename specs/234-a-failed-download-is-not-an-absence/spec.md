---
id: "234-a-failed-download-is-not-an-absence"
title: "A failed download is not an absence, and an install lock ends with its holder"
status: draft
kind: "tooling"
created: "2026-12-23"
implementation: complete
owner: "The spec-spine Authors"
risk: low
summary: >
  Two choices recorded in spec 188 were wrong. D-6 read every HTTP error as
  "this target is not published", so a server error made `launcher lock` drop a
  published target and exit 0. D-9 made the install lock the existence of a
  file, so a killed install blocked the next one for ten minutes. This spec
  replaces both.
depends_on:
  - "188-a-repository-pin-selects-the-engine"
amends:
  # D-6's reading of an HTTP error, and D-9's install lock.
  - "188-a-repository-pin-selects-the-engine"
extends:
  - { spec: "188-a-repository-pin-selects-the-engine", unit: { kind: directory, path: "crates/spec-spine-launcher/" }, nature: corrective }
  - { spec: "188-a-repository-pin-selects-the-engine", unit: { kind: file, path: "docs/launcher.md" }, nature: corrective }
---

# 234: A failed download is not an absence, and an install lock ends with its holder

## 1. Purpose

A review of #417 after its merge found two recorded choices with bad results.

`launcher lock` writes the digest of every target a release publishes. It
learned that a target is not published from any HTTP error. A 503 or a rate
limit on one archive therefore wrote a lock without that target, exit 0, and the
next host of that kind was refused.

The install lock was a file created exclusively and removed afterwards. An
install that was killed left it behind. The next install waited 180 seconds and
failed, and went on failing until the file was ten minutes old.

## 2. Territory

188's launcher crate and its page `docs/launcher.md` (extended).

## 3. Behavior

### 3.1 Only 404 and 410 mean "not published"

This replaces the last sentence of 188 D-6 for a release source read over HTTP.
A target is not published when the server answers 404 or 410. Any other HTTP
error MUST fail the command, exit 4, naming the address and the status, and
`launcher lock` MUST leave an existing lock as it was. A local directory is
unchanged: an absent file is not published.

### 3.2 The operating system holds the install lock

This replaces the lock of 188 D-9. The installer MUST hold an exclusive
operating-system lock on `.install.lock`, in the same directory as before, which
ends when its process does. The file stays: removing it would let two installers
lock two different files of one name. There is no age rule. Waiting is as D-9
has it: 50 ms between tries, at most 180 seconds, resolving on each.

## 4. Decisions

**D-1 (2026-12-23): 403 fails.** Some servers answer 403 for a file that does not
exist, but GitHub also answers it for a rate limit. A wrong failure is visible
and can be repeated. A lock with a target missing is neither.

## Verification

```verify:cli
cargo test -p spec-spine-launcher --locked --test acquire
grep -q '^fn a_server_error_is_not_read_as_an_unpublished_target' crates/spec-spine-launcher/tests/acquire.rs
grep -q '^fn a_lock_file_left_behind_does_not_block_an_install' crates/spec-spine-launcher/tests/acquire.rs
! grep -q 'STALE_LOCK' crates/spec-spine-launcher/src/acquire.rs
```
