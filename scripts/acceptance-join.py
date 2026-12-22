#!/usr/bin/env python3
# Spec: specs/226-the-nightly-sweep-runs-in-shards/spec.md
"""Prove that a sharded whole-corpus sweep asked every spec exactly once.

    acceptance-join.py --reports DIR --shards N --rev REV [--repo DIR] [--specs-dir specs]

DIR holds one directory per downloaded shard artifact, each with that shard's
sweep.json. Exit 0 when the N reports together are the whole corpus at REV,
each spec once; exit 1, naming everything that is wrong, otherwise (spec 226
3.3). Coverage only: a shard's own verdict is that shard's job status.

The corpus is read from git at REV, never from the reports: a selection every
shard computed wrongly in the same way would agree with itself.
"""

import argparse
import json
from pathlib import Path
import subprocess
import sys


def corpus_at(repo, rev, specs_dir):
    listed = subprocess.run(
        ["git", "-C", str(repo), "ls-tree", "-d", "--name-only", rev, f"{specs_dir}/"],
        text=True, capture_output=True, check=False,
    )
    if listed.returncode:
        raise ValueError(f"git could not list {specs_dir}/ at {rev}: {listed.stderr.strip()}")
    ids = [line.rsplit("/", 1)[-1] for line in listed.stdout.splitlines() if line]
    if not ids:
        raise ValueError(f"no spec directory under {specs_dir}/ at {rev}")
    return ids


def full_revision(repo, rev):
    parsed = subprocess.run(
        ["git", "-C", str(repo), "rev-parse", "--verify", "--quiet", f"{rev}^{{commit}}"],
        text=True, capture_output=True, check=False,
    )
    if parsed.returncode:
        raise ValueError(f"revision {rev} does not resolve")
    return parsed.stdout.strip()


def read_report(path):
    """One shard's (index, count, selection size, selection, revision, ids, seconds)."""
    report = json.loads(path.read_text(encoding="utf-8"))
    shard = report["shard"]
    rows = [row["id"] for row in report["specs"]]
    if rows != shard["specs"]:
        raise ValueError("its shard list and its rows disagree")
    return {
        "index": int(shard["index"]),
        "count": int(shard["count"]),
        "size": int(shard["selectionSize"]),
        "selection": report["selection"],
        "revision": report["revision"],
        "ids": rows,
        "seconds": sum(int(row.get("seconds") or 0) for row in report["specs"]),
    }


def some(ids, cap=10):
    ids = sorted(ids)
    more = f" and {len(ids) - cap} more" if len(ids) > cap else ""
    return ", ".join(ids[:cap]) + more


def judge(reports_dir, shards, revision, corpus):
    """Every problem found, and the readable reports by shard index."""
    problems, found = [], {}
    paths = sorted([*reports_dir.glob("sweep.json"), *reports_dir.glob("*/sweep.json")])
    for path in paths:
        name = path.relative_to(reports_dir)
        try:
            report = read_report(path)
        except (OSError, UnicodeDecodeError, ValueError, KeyError, TypeError) as err:
            problems.append(f"{name} is not a readable shard report: {err!r}")
            continue
        index = report["index"]
        if not 1 <= index <= shards:
            problems.append(f"{name} is shard {index}, outside 1..{shards}")
            continue
        if index in found:
            problems.append(f"shard {index} has more than one report")
            continue
        found[index] = report
        for key, want in (("count", shards), ("revision", revision),
                          ("selection", "all"), ("size", len(corpus))):
            if report[key] != want:
                problems.append(f"shard {index} states {key} {report[key]!r}, expected {want!r}")
    for index in range(1, shards + 1):
        if index not in found:
            problems.append(f"shard {index} left no report, so its specs are unasked or unproven")

    seen, twice = set(), set()
    for report in found.values():
        for sid in report["ids"]:
            (twice if sid in seen else seen).add(sid)
    if twice:
        problems.append(f"{len(twice)} spec(s) asked more than once: {some(twice)}")
    if missing := set(corpus) - seen:
        problems.append(f"{len(missing)} spec(s) in the corpus not asked: {some(missing)}")
    if extra := seen - set(corpus):
        problems.append(f"{len(extra)} id(s) asked that the corpus does not hold: {some(extra)}")
    return problems, found


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reports", required=True, type=Path)
    parser.add_argument("--shards", required=True, type=int)
    parser.add_argument("--rev", required=True)
    parser.add_argument("--repo", default=Path("."), type=Path)
    parser.add_argument("--specs-dir", default="specs")
    args = parser.parse_args(argv)
    if args.shards < 1:
        parser.error("--shards needs a whole number of at least 1")

    try:
        revision = full_revision(args.repo, args.rev)
        corpus = corpus_at(args.repo, revision, args.specs_dir)
    except ValueError as err:
        problems, found = [str(err)], {}
    else:
        problems, found = judge(args.reports, args.shards, revision, corpus)

    for index, report in sorted(found.items()):
        print(f"shard {index} of {args.shards}: {len(report['ids'])} specs, "
              f"{report['seconds'] / 60:.1f} minutes in verify")
    if problems:
        for problem in problems:
            text = problem.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
            print(f"::error title=acceptance coverage::{text}")
        print(f"coverage NOT proven at {args.rev}: {len(problems)} problem(s)")
        return 1
    print(f"coverage proven at {revision}: {len(corpus)} specs, each asked exactly once")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
