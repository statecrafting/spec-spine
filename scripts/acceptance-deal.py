#!/usr/bin/env python3
# Spec: specs/232-shards-are-dealt-by-measured-time/spec.md
"""Deal a sweep's selection into n shards by measured time.

    acceptance-deal.py --shards N < ids

Reads one spec id a line, in corpus order, and prints one line for each:
`<shard>\t<id>`, in the same order. The heaviest spec is dealt first, each to
the shard with the least time so far; a tie goes to the earlier spec and the
lower shard. The deal is a pure function of the ids, N and the table below, so
every shard's job computes the same one on its own.

`verify-sweep.sh --shard` is the caller. It checks the deal and refuses one
that drops, doubles or invents a spec.

Exit 0 with the deal; 1 when the input repeats an id; 2 on bad usage.
"""

import argparse
import sys

# A spec the table does not name is taken to be slow. Too high a guess costs
# balance; too low a one puts several slow specs in one shard. It is about what
# a block that runs one cargo test target takes.
DEFAULT_SECONDS = 120

# Seconds inside `verify`, one runner, one sequential whole-corpus run:
# 50299885442 (2026-12-18, 5045d1a6). Specs newer than that run come from
# 51105780599 (2026-12-22, 25386459), scaled to the first run's runner speed.
# A stale row costs balance and never coverage.
SECONDS = """
1	000-spec-spine-bootstrap
67	001-compile-registry
3	002-registry-query
18	003-conformance-lint
4	004-codebase-index
3	005-coupling-gate
10	006-distribution
4	007-python-distribution
3	008-coupling-floor-claim-precedence
3	009-registry-query-projection-flags
2	010-index-render-orphans
3	011-index-hash-slices
3	012-declared-extra-frontmatter-passthrough
3	013-edge-paths-grammar-sugar
3	014-establishes-wrapper-na-alias
3	015-short-id-resolution
2	016-directory-crate-module-units
3	017-constrains-discriminator-optional-unit
3	018-structured-partial-supersedes
1	019-release-supply-chain-artifacts
2	020-keypath-section-anchors
4	021-ledger-seal
2	022-index-sharding
2	023-unresolved-unit-severity
2	024-resolution-discovery-fixes
2	025-symbol-resolution-feature-gate
3	026-references-provenance-derived-at
3	027-cargo-workflow-dependency-waiver
3	028-registry-freshness-check
3	029-ownership-coverage
3	030-dependency-cycle-refusal
3	031-references-non-owning-paths
4	032-stdout-closed-reader
3	033-configured-corpus-root
4	034-machine-readable-verdicts
3	035-registry-plan-ready-set
3	036-declared-state-dir
1	037-amendment-authoring
4	038-completion-held-to-claims
4	039-per-spec-attestation
4	040-governance-document-gaps
4	041-in-progress-is-in-flight
4	042-absent-implementation-defers-to-status
127	043-verify-declared-acceptance
59	044-index-diagnostics-reach-a-gate
2	045-couple-names-the-crossing
25	046-depends-on-ordinal-monotonicity
1	047-effective-config-is-a-governed-read
1	048-the-ledger-answers-what-consumers-rebuild
1	049-compile-one-spec
1	050-claimed-but-unwitnessed
1	051-retroactive-adoption-shape
1	052-read-verbs-on-a-code-free-corpus
59	053-plan-answers-the-whole-question
222	054-the-scaffold-ships-what-adopters-wrote
202	055-a-version-pin-the-cli-can-check
210	056-the-contract-records-the-lifecycle-table
1	057-the-docs-name-what-adopters-derived
211	058-the-shipped-default-hashes-what-it-names
1	059-a-malformed-id-is-refused-not-a-panic
17	060-a-workflow-bump-is-not-a-governed-change
1	061-shipped-is-not-the-same-as-working
207	062-one-name-one-freshness-verb
2	063-planned-territory-is-declared-not-inferred
206	064-compile-warnings-reach-the-gate
1	065-a-dead-glob-is-dead-in-both-tables
40	066-an-attestation-covers-the-territory-it-claims
8	067-a-short-id-names-the-same-spec-at-every-verb
8	068-a-verifier-checks-the-bytes-it-was-given
8	069-the-committed-index-is-compared-not-trusted
8	070-an-authority-snapshot-says-what-it-read
1	071-a-change-is-classified-under-the-bases-rules
1	072-two-ready-specs-can-collide
1	073-a-mode-only-or-binary-change-is-a-change
30	074-a-governed-read-names-its-version
1	075-a-claim-below-the-header-window-is-not-silent
2	076-a-stray-shard-is-orphaned-at-the-verbs
1	077-one-hash-one-construction-one-name
3	078-governed-scope-is-declared-not-inferred
206	079-a-blocking-claim-is-not-a-stale-shard
1	080-an-unresolved-claim-is-not-stale
1	081-coupling-sees-the-change-being-committed
33	082-an-amended-acceptance-is-the-one-that-runs
204	083-an-amendment-carries-the-acceptance-it-replaces
59	084-an-acceptance-outlives-the-output-it-was-written-against
1	085-a-version-pin-is-not-a-contract
1	086-an-exact-key-set-refuses-what-the-rule-allows
2	087-the-answer-is-a-member-not-the-document
1	088-the-template-teaches-the-whole-grammar
25	089-nothing-reruns-a-merged-acceptance
37	090-the-verdict-is-the-only-thing-on-stdout
22	091-an-unclassified-review-failure-blocks-the-merge
205	092-the-engine-ships-governance-not-an-environment
2	093-the-harness-this-repository-runs
22	094-one-gate-and-the-boundaries-it-holds
212	095-the-corpus-describes-what-exists
102	096-compaction-is-a-verb-not-a-session
1	097-a-path-leaves-the-corpus-the-way-a-spec-does
2	098-a-citation-the-renumber-could-not-see
1	099-a-merged-acceptance-is-asked-again
102	100-a-deleted-path-is-judged-where-it-lived
1	101-readiness-is-scheduling-not-approval
2	102-a-ready-spec-carries-its-status
1	103-a-verifier-fixture-is-a-published-artifact
50	104-a-producer-is-tested-as-published
3	105-governed-scope-is-enabled-here
1	106-obligations-are-declared-constraints
1	107-a-context-closure-is-declared
1	108-a-work-scope-is-declared
1	109-impact-and-conflict-are-declared
1	110-an-interface-reference-is-digest-pinned
1	111-a-move-is-a-reviewed-mapping
1	112-typed-overlays-ride-the-existing-seam
1	113-a-waiver-has-a-declared-lifecycle
1	114-authoring-adapters-and-intent-are-separated
1	115-bindings-are-designed-not-shipped
1	116-a-deferred-contract-claims-nothing
1	117-the-gate-resolves-the-binary-it-documents
205	118-the-renumber-is-history-not-a-standing-rule
80	119-a-release-verdict-judges-what-was-built
353	120-a-scoped-sweep-judges-the-binary-the-blocks-name
78	121-the-acceptance-workflow-judges-what-was-built
1	122-a-commit-refuses-an-unresolved-merge
1	123-a-startup-verdict-names-its-reader
23	124-the-expansion-line-carries-its-own-version
17	125-a-forwarded-line-arrives-whole
1	126-a-derived-file-stays-in-its-directory
2	127-a-derived-file-is-where-its-path-says
1	128-a-derived-tree-stays-in-its-repository
1	129-a-json-config-obeys-the-loaders-rules
1	130-a-planned-claim-ends-at-completion
1	131-a-scaffold-can-pin-its-producer
9	132-one-exit-contract-for-the-family
1	133-owner-delegation-is-declared
24	134-the-suite-runs-on-windows
25	135-the-toolchain-floor-and-dependencies-are-checked
3	136-the-legacy-ledger-is-paid-registry-and-grammar
3	137-the-legacy-ledger-is-paid-index-and-lint
3	138-the-legacy-ledger-is-paid-coupling-and-freshness
5	139-the-legacy-ledger-is-paid-verdicts-and-lifecycle
121	140-a-prose-only-example-stays-prose-only
2	141-a-governance-edit-rewrites-one-file
1	142-a-relocation-is-proven
1	143-line-endings-do-not-stale-the-ledger
3	144-a-repository-path-is-one-type
3	145-an-unresolved-claim-is-not-called-stale
25	146-carried-acceptance-follows-139-and-144
1	147-a-link-above-the-derived-root-is-checked-on-read
1	148-the-link-rule-is-tested-on-windows
4	149-the-installer-is-tested
78	150-a-change-runs-the-acceptance-it-can-break
3	151-carried-acceptance-tests-what-it-names
1	152-a-refusal-says-what-it-is-in-every-form
6	153-a-test-count-is-exact
25	154-the-pre-merge-sweep-is-a-skill-step
102	155-selected-content-accessor
22	156-statecraft-profile-10-governs-this-repository
78	157-the-affected-sweep-runs-in-the-merge-queue
78	158-the-affected-selection-is-a-governed-read
106	159-repository-scoped-context-packet
107	160-documentation-manifest-and-freshness
5	162-capability-catalog
112	163-measured-resolver-expansion
22	164-incremental-context-packets
98	165-digest-guarded-edit-plans
100	166-deterministic-reference-documentation
3	167-read-only-tool-projection
1	168-ratification-has-two-paths
104	169-declared-obligation-traceability
1	170-a-consumer-is-served-answers-not-access
32	171-exact-test-counts-for-082
60	172-exact-test-counts-for-084
1	173-exact-test-counts-for-085
1	174-exact-test-counts-for-086
2	175-exact-test-counts-for-102
2	176-exact-test-counts-for-093
104	177-exact-test-counts-for-096
2	178-exact-test-counts-for-098
3	179-exact-test-counts-for-137
3	180-exact-test-counts-for-138
5	181-exact-test-counts-for-149
3	182-exact-test-counts-for-151
1	183-exact-test-counts-for-088
207	184-exact-test-counts-for-092
1	185-exact-test-counts-for-097
1	186-exact-test-counts-for-099
23	187-exact-test-counts-for-156
4	188-a-repository-pin-selects-the-engine
9	189-agent-attribution-is-refused
23	190-the-gate-requires-the-queue-sweep
23	191-profile-13-keeps-the-engine-local
1	192-a-dependency-bump-in-a-hashed-manifest-is-not-governed
23	193-the-0-29-0-release-moves-the-pin
25	194-the-ledger-probe-sweeps-the-candidate
22	195-the-0-30-0-release-moves-the-pin
1	196-yaml-parsing-moves-off-unsafe-libyaml
1	197-reference-documentation-ships-without-a-manifest
1	198-ratification-is-the-owner-review-exception
22	199-the-0-31-0-release-moves-the-pin
1	200-the-dependency-policy-has-an-owner-and-records
1	201-a-release-proves-itself-after-it-publishes
1	202-openssf-scorecard-reports-on-main
1	203-the-determinism-build-restores-a-cargo-cache
1	204-an-agent-stays-on-its-pull-request
1	205-the-yaml-reader-takes-serde-saphyr-2
1	206-a-stopped-merge-regenerates-its-derived-tree
1	207-the-registry-lists-what-verify-would-run
22	208-the-0-32-0-release-moves-the-pin
1	209-every-registry-package-carries-provenance
23	210-profile-28-governs-this-repository
22	211-profile-29-governs-this-repository
1	212-rustix-moves-to-1-1-6-for-rustsec-2026-0486
1	213-the-cargo-group-moves-the-vet-records
1	214-a-pin-move-is-mechanical
1	215-curve25519-dalek-moves-to-5-1-0-for-rustsec-2026-0620
1	216-the-pinned-toolchain-follows-stable
1	217-acceptance-that-names-a-pin-is-reported
21	218-the-carried-block-asserts-agreement
1	219-writing-planned-territory-is-not-an-authority-change
1	220-the-clap-exemptions-follow-4-6-10
1	221-serde-and-serde-json-move-off-refused-versions
1	222-the-yaml-reader-takes-serde-saphyr-3
1	223-a-stale-reference-ledger-names-its-drift
103	224-a-later-read-minor-keeps-163s-acceptance
1	225-the-cargo-group-moves-serde-saphyr-3-1-and-tree-sitter-0-27-3
88	226-the-nightly-sweep-runs-in-shards
2	227-a-reference-export-has-an-index-page
1	229-check-reads-a-declared-reference-export
"""


def table():
    out = {}
    for row in SECONDS.split("\n"):
        if row:
            seconds, sid = row.split("\t")
            out[sid] = int(seconds)
    return out


def deal(ids, shards, seconds):
    """The shard (1..shards) of each id, by id."""
    load = [0] * shards
    dealt = {}
    # sorted() is stable, so equal times keep corpus order.
    for sid in sorted(ids, key=lambda s: -seconds.get(s, DEFAULT_SECONDS)):
        i = min(range(shards), key=lambda k: (load[k], k))
        load[i] += seconds.get(sid, DEFAULT_SECONDS)
        dealt[sid] = i + 1
    return dealt


def main():
    parser = argparse.ArgumentParser(description="Deal spec ids into shards by measured time.")
    parser.add_argument("--shards", required=True, type=int)
    args = parser.parse_args()
    if args.shards < 1:
        parser.error("--shards needs a whole number of at least 1")
    ids = sys.stdin.read().split()
    if len(set(ids)) != len(ids):
        print("acceptance-deal: the selection names a spec twice", file=sys.stderr)
        return 1
    dealt = deal(ids, args.shards, table())
    for sid in ids:
        print(f"{dealt[sid]}\t{sid}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
