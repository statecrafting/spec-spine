#!/usr/bin/env python3
# Spec: specs/089-nothing-reruns-a-merged-acceptance/spec.md
"""Run the sweep regressions in disposable repositories.

The first four are spec 089's post-ratification review regressions. Then spec
119's: the release verdict, the lifecycle it reads, and the default run
directory. Then spec 121's: the Acceptance workflow's report step, driven by
real release-mode sweeps. The last are spec 150's: one case per rule of the
--affected-by selector, and one proving it is narrower than the corpus; spec
158 moved the selector into `spec-spine verify --affected-by`, and these cases
now drive it through the script. Then
spec 157's: --shard partitions the selection, and refuses a bad value. Then
spec 226's: the nightly's join proves the shards are the whole corpus. Spec
232's: the deal behind --shard, and the sweep's refusal of a bad one. Spec 247's:
a revision whose version is one release ahead of its pin. Spec 248's: a block runs
with git's background housekeeping off.

Build target/release/spec-spine first, then run python3 scripts/test-verify-sweep.py.
Use --sweep-script PATH to test an exported historical script as a negative
control. Requires Python's standard library, Bash, Git and the in-tree binary;
SPEC_SPINE_BIN can supply another already-built binary explicitly.
"""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest


SOURCE = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("SPEC_SPINE_BIN", SOURCE / "target/release/spec-spine")).resolve()
SCRIPT = SOURCE / "scripts/verify-sweep.sh"
REPORTER = SOURCE / "scripts/acceptance-report.py"
JOINER = SOURCE / "scripts/acceptance-join.py"
DEALER = SOURCE / "scripts/acceptance-deal.py"


def ledger_closed_at(script):
    # Read from the script under test rather than pinned: spec 095 moved it from
    # 48 to 43, and a literal here went stale without anything running it.
    match = re.search(r"^readonly LEDGER_CLOSED_AT=([0-9]+)$", script.read_text(), re.M)
    if not match:
        raise AssertionError(f"{script}: no LEDGER_CLOSED_AT")
    return int(match.group(1))


def run(args, cwd=None, **kwargs):
    return subprocess.run(
        [str(arg) for arg in args], cwd=cwd, text=True, capture_output=True, **kwargs
    )


def checked(args, cwd=None):
    result = run(args, cwd)
    if result.returncode:
        raise AssertionError(
            f"{args}: exit {result.returncode}\n{result.stdout}\n{result.stderr}"
        )
    return result.stdout.strip()


class SweepRegressions(unittest.TestCase):
    def setUp(self):
        # Include a space to exercise quoting. Every fixture, worktree, ledger,
        # report and marker lives until assertions finish, including on failure.
        scratch = tempfile.TemporaryDirectory(prefix="spec112 regressions-")
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.repo = self.root / "repo"
        self.out = self.root / "run"

    def fixture(self, specs, lifecycle=None, config=""):
        # `lifecycle` maps an id to (status, implementation); implementation
        # None omits the key. Unlisted specs are draft / pending, as before.
        lifecycle = lifecycle or {}
        self.repo.mkdir()
        (self.repo / "spec-spine.toml").write_text(
            '[layout]\nspecs_dir = "specs"\n' + config, encoding="utf-8"
        )
        (self.repo / "sentinel").write_bytes(b"original\n")
        for sid, commands in specs.items():
            path = self.repo / "specs" / sid / "spec.md"
            path.parent.mkdir(parents=True)
            status, impl = lifecycle.get(sid, ("draft", "pending"))
            head = ["---", f'id: "{sid}"', f'title: "{sid}"', f"status: {status}"]
            if impl is not None:
                head.append(f"implementation: {impl}")
            body = "\n".join(head + [
                'created: "2026-09-17"', 'summary: "Fixture"', "---", f"# {sid}", "",
            ])
            if commands:
                body += "\n## Verification\n\n```verify:cli\n"
                body += "\n".join(commands) + "\n```\n"
            path.write_text(body, encoding="utf-8")
        checked([BIN, "--repo", self.repo, "compile"])
        checked([BIN, "--repo", self.repo, "index"])
        checked(["git", "init", "-q", "-b", "main", self.repo])
        checked(["git", "config", "user.name", "Fixture"], self.repo)
        checked(["git", "config", "user.email", "fixture@example.invalid"], self.repo)

    def commit(self):
        checked(["git", "add", "-A"], self.repo)
        checked(["git", "commit", "-qm", "fixture"], self.repo)
        self.sha = checked(["git", "rev-parse", "HEAD"], self.repo)

    def sweep(self, ledger_text="", extra=(), out=True, env=None, bin=None,
              script=None):
        ledger = self.root / "exempt.txt"
        ledger.write_text(ledger_text, encoding="utf-8")
        args = ["bash", script or SCRIPT, "--repo", self.repo, "--trusted-ref", "main",
                "--exempt-file", ledger, "--timeout", "5", *extra]
        if out:
            args += ["--out", self.out]
        result = run(args, env=dict(env or os.environ, SPEC_SPINE_BIN=str(bin or BIN)))
        self.assertFalse((self.out / "tree").exists(), result.stderr)
        self.assertEqual(checked(["git", "status", "--porcelain"], self.repo), "")
        self.assertEqual(checked(["git", "rev-parse", "HEAD"], self.repo), self.sha)
        self.assertEqual((self.repo / "sentinel").read_bytes(), b"original\n")
        return result

    def report(self, counts):
        report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        expected = dict.fromkeys(("passed", "failed", "not-declared", "exempt", "not-run"), 0)
        expected.update(counts)
        self.assertEqual(report["counts"], expected)
        self.assertEqual(report["revision"], self.sha)
        self.assertEqual(report["trustedRef"], "main")
        self.assertEqual(report["binaryOrigin"], "SPEC_SPINE_BIN")
        self.assertEqual(report["binaryVersion"], checked([BIN, "--version"]))
        self.assertEqual(report["ledgerOrigin"], str(self.root / "exempt.txt"))
        self.assertEqual(report["ledgerClosedAt"], ledger_closed_at(SCRIPT))
        for row in report["specs"]:
            if row["log"] is not None:
                self.assertTrue((self.out / row["log"]).is_file(), row)
        return report

    def test_unreadable_exemption_is_not_run(self):
        self.fixture({"000-legacy": [], "001-green": ["true"]})
        # Preserve the compiled registry's member while removing its document.
        (self.repo / "specs/000-legacy/spec.md").unlink()
        self.commit()
        plan = run([BIN, "--repo", self.repo, "verify", "000-legacy", "--plan"])
        self.assertNotEqual(plan.returncode, 0)
        result = self.sweep("000-legacy\n", ("--only", "000"))
        self.assertEqual(result.returncode, 1, result.stderr)
        report = self.report({"not-run": 1})
        self.assertEqual(report["selection"], "000")
        self.assertEqual(len(report["specs"]), 1)
        row = report["specs"][0]
        self.assertEqual(row["id"], "000-legacy")
        self.assertEqual(row["outcome"], "not-run")
        self.assertEqual(row["commands"], 0)
        self.assertEqual(row["exitCode"], plan.returncode)
        self.assertEqual(row["failure"], f"no verdict: verify --plan exited {plan.returncode}")
        self.assertFalse(row["leftTreeDirty"])
        self.assertIsNone(row["log"])
        self.assertEqual(list((self.out / "logs").iterdir()), [])
        summary = (self.out / "sweep.md").read_text(encoding="utf-8")
        self.assertIn("**000-legacy** not-run", summary)
        self.assertNotIn("logs/000-legacy.log", summary)

    def residue_case(self, mutation):
        # The next spec checks exact bytes in all three layers, the revision,
        # detached state and cleanliness. A truthful dirty flag alone is not
        # evidence that restoration succeeded.
        check_clean = (
            "import pathlib, subprocess; "
            "git = lambda *args: subprocess.check_output(['git', *args]); "
            "assert pathlib.Path('sentinel').read_bytes() == b'original\\n'; "
            "assert git('show', ':sentinel') == b'original\\n'; "
            "assert git('show', 'HEAD:sentinel') == b'original\\n'; "
            "assert git('rev-parse', 'HEAD') == git('rev-parse', 'main'); "
            "assert git('rev-parse', '--abbrev-ref', 'HEAD').strip() == b'HEAD'; "
            "assert git('status', '--porcelain') == b''; "
            "print('clean revision bytes observed')"
        )
        self.fixture({
            "001-dirty": [mutation],
            "002-clean": ["python3 -c " + shlex.quote(check_clean)],
        })
        self.commit()
        result = self.sweep()
        self.assertEqual(result.returncode, 0, result.stderr)
        report = self.report({"passed": 2})
        self.assertEqual(report["selection"], "all")
        self.assertEqual([row["id"] for row in report["specs"]], ["001-dirty", "002-clean"])
        for row, dirty in zip(report["specs"], (True, False)):
            self.assertEqual(row["outcome"], "passed")
            self.assertEqual(row["commands"], 1)
            self.assertEqual(row["exitCode"], 0)
            self.assertEqual(row["failure"], "")
            self.assertIs(row["leftTreeDirty"], dirty)
            self.assertEqual(row["log"], f"logs/{row['id']}.log")
        self.assertIn("mutation observed", (self.out / "logs/001-dirty.log").read_text())
        self.assertIn("clean revision bytes observed", (self.out / "logs/002-clean.log").read_text())

    def test_staged_residue_restored_before_next_spec(self):
        self.residue_case(
            "printf 'changed\\n' > sentinel && git add sentinel && "
            "test \"$(git show :sentinel)\" = changed && "
            "printf 'mutation observed\\n'"
        )

    def test_committed_residue_restored_before_next_spec(self):
        self.residue_case(
            "printf 'changed\\n' > sentinel && git add sentinel && "
            "git commit -qm residue && test -z \"$(git status --porcelain)\" && "
            "test \"$(git rev-parse HEAD)\" != \"$(git rev-parse main)\" && "
            "printf 'mutation observed\\n'"
        )

    def test_restore_failure_prevents_next_spec_execution(self):
        marker = self.root / "next-ran"
        self.fixture({
            "001-lock": [
                'touch residue.txt && touch "$(git rev-parse --git-path index.lock)" '
                "&& printf 'restore lock created\\n'"
            ],
            "002-next": ["touch " + shlex.quote(str(marker))],
        })
        self.commit()
        result = self.sweep()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn(f"cannot restore the isolated worktree to {self.sha} after 001-lock", result.stderr)
        self.assertIn("restore lock created", (self.out / "logs/001-lock.log").read_text())
        self.assertFalse(marker.exists(), "the next acceptance block executed")
        self.assertFalse((self.out / "logs/002-next.log").exists())
        self.assertFalse((self.out / "sweep.json").exists())
        self.assertFalse((self.out / "sweep.md").exists())


    # --- spec 119: the release verdict --------------------------------------

    def release_report(self):
        report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        self.assertEqual(report["schemaVersion"], "1.1.0")
        # 1.1.0 is additive: the corpus counts keep exactly their five keys.
        self.assertEqual(
            sorted(report["counts"]),
            ["exempt", "failed", "not-declared", "not-run", "passed"],
        )
        return report, {row["id"]: row for row in report["specs"]}

    def test_pending_work_is_visible_and_outside_the_release_verdict(self):
        self.fixture(
            {
                "001-built": ["true"],
                "002-pending-red": ["false"],
                "003-in-progress-red": ["false"],
                "004-deferred-green": ["true"],
            },
            {
                "001-built": ("approved", "complete"),
                "002-pending-red": ("draft", "pending"),
                "003-in-progress-red": ("draft", "in-progress"),
                "004-deferred-green": ("approved", "deferred"),
            },
        )
        self.commit()
        # Without --release, nothing changed: two blocks fail, exit 1.
        corpus = self.sweep()
        self.assertEqual(corpus.returncode, 1, corpus.stderr)
        report, rows = self.release_report()
        self.assertEqual(report["mode"], "corpus")
        self.assertEqual(report["counts"]["failed"], 2)
        self.assertEqual(report["verdicts"], {"corpus": "not-clean", "release": "clean"})
        # With --release, the same run exits on the release verdict.
        release = self.sweep(extra=("--release",))
        self.assertEqual(release.returncode, 0, release.stderr)
        report, rows = self.release_report()
        self.assertEqual(report["mode"], "release")
        self.assertEqual(report["counts"], {
            "passed": 2, "failed": 2, "not-declared": 0, "exempt": 0, "not-run": 0,
        })
        self.assertEqual(report["releaseCounts"], {
            "passed": 1, "failed": 0, "not-declared": 0, "exempt": 0,
            "not-run": 0, "pending": 3,
        })
        # Pending work keeps its real outcome and lifecycle; a green deferred
        # block is not `passed` for the release.
        self.assertEqual(rows["002-pending-red"]["outcome"], "failed")
        self.assertEqual(rows["002-pending-red"]["releaseOutcome"], "pending")
        self.assertEqual(rows["003-in-progress-red"]["lifecycle"],
                         {"status": "draft", "implementation": "in-progress", "class": "pending"})
        self.assertEqual(rows["004-deferred-green"]["outcome"], "passed")
        self.assertEqual(rows["004-deferred-green"]["releaseOutcome"], "pending")
        self.assertEqual(rows["001-built"]["releaseOutcome"], "passed")
        summary = (self.out / "sweep.md").read_text(encoding="utf-8")
        self.assertIn("## Release verdict", summary)
        self.assertIn("- 002-pending-red: status draft, implementation pending; block failed", summary)
        self.assertIn("release verdict: clean", release.stderr)

    def test_an_implemented_draft_that_fails_fails_the_release(self):
        self.fixture(
            {"001-draft-built-red": ["false"], "002-approved-green": ["true"]},
            {
                "001-draft-built-red": ("draft", "complete"),
                "002-approved-green": ("approved", "complete"),
            },
        )
        self.commit()
        result = self.sweep(extra=("--release",))
        self.assertEqual(result.returncode, 1, result.stderr)
        report, rows = self.release_report()
        self.assertEqual(rows["001-draft-built-red"]["releaseOutcome"], "failed")
        self.assertEqual(report["verdicts"]["release"], "not-clean")
        self.assertIn("**001-draft-built-red** failed", (self.out / "sweep.md").read_text())

    def test_an_absent_implementation_defers_to_status(self):
        # Spec 042: absent on a draft reads as pending; absent on anything
        # ratified is settled, so it is judged.
        self.fixture(
            {"001-draft-absent": ["false"], "002-approved-absent": ["false"]},
            {
                "001-draft-absent": ("draft", None),
                "002-approved-absent": ("approved", None),
            },
        )
        self.commit()
        result = self.sweep(extra=("--release",))
        self.assertEqual(result.returncode, 1, result.stderr)
        _, rows = self.release_report()
        self.assertEqual(rows["001-draft-absent"]["lifecycle"],
                         {"status": "draft", "implementation": None, "class": "pending"})
        self.assertEqual(rows["001-draft-absent"]["releaseOutcome"], "pending")
        self.assertEqual(rows["002-approved-absent"]["lifecycle"]["class"], "implemented")
        self.assertEqual(rows["002-approved-absent"]["releaseOutcome"], "failed")

    def test_pending_work_is_never_exempt_and_an_unreadable_plan_is_never_pending(self):
        self.fixture(
            {"000-legacy-pending": [], "001-ghost-pending": ["true"], "002-green": ["true"]},
            {"002-green": ("approved", "complete")},
        )
        (self.repo / "specs/001-ghost-pending/spec.md").unlink()
        self.commit()
        result = self.sweep("000-legacy-pending\n", ("--release",))
        self.assertEqual(result.returncode, 1, result.stderr)
        report, rows = self.release_report()
        # On the ledger and pending: the corpus outcome is `exempt`, the
        # release outcome is `pending`, never an exemption of unbuilt work.
        self.assertEqual(rows["000-legacy-pending"]["outcome"], "exempt")
        self.assertEqual(rows["000-legacy-pending"]["releaseOutcome"], "pending")
        # A plan that cannot be read is `not-run` for the release too, even on
        # a pending spec: missing evidence is not deferred work.
        self.assertEqual(rows["001-ghost-pending"]["outcome"], "not-run")
        self.assertEqual(rows["001-ghost-pending"]["releaseOutcome"], "not-run")
        self.assertEqual(report["releaseCounts"]["not-run"], 1)
        self.assertEqual(report["releaseCounts"]["exempt"], 0)

    def test_a_timed_out_implemented_block_is_not_run_for_the_release(self):
        self.fixture({"001-slow": ["sleep 30"]}, {"001-slow": ("approved", "complete")})
        self.commit()
        result = self.sweep(extra=("--release",))
        self.assertEqual(result.returncode, 1, result.stderr)
        _, rows = self.release_report()
        self.assertEqual(rows["001-slow"]["outcome"], "not-run")
        self.assertEqual(rows["001-slow"]["releaseOutcome"], "not-run")

    def test_a_spec_the_lifecycle_read_does_not_answer_for_is_not_run(self):
        # Defense in depth: the ids and the lifecycle come from two reads of
        # one ledger and cannot disagree today, so a stub binary makes them.
        # A spec with no lifecycle is not judged a release success, however
        # its block ends.
        self.fixture(
            {"001-green": ["true"], "002-green": ["true"]},
            {"001-green": ("approved", "complete"), "002-green": ("approved", "complete")},
        )
        self.commit()
        stub = self.root / "stub-spec-spine"
        stub.write_text(
            "#!/usr/bin/env bash\n"
            'case " $* " in *" registry list --json "*)\n'
            f'  {shlex.quote(str(BIN))} "$@" | python3 -c \''
            "import json,sys; d=json.load(sys.stdin); "
            'd[\"items\"]=[i for i in d[\"items\"] if i[\"id\"]!=\"001-green\"]; '
            "json.dump(d,sys.stdout)'\n"
            "  exit ;;\n"
            "esac\n"
            f'exec {shlex.quote(str(BIN))} "$@"\n',
            encoding="utf-8",
        )
        stub.chmod(0o755)
        result = self.sweep(extra=("--release",), bin=stub)
        self.assertEqual(result.returncode, 1, result.stderr)
        report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        rows = {row["id"]: row for row in report["specs"]}
        self.assertEqual(rows["001-green"]["outcome"], "passed")
        self.assertEqual(rows["001-green"]["lifecycle"],
                         {"status": None, "implementation": None, "class": "unknown"})
        self.assertEqual(rows["001-green"]["releaseOutcome"], "not-run")
        self.assertEqual(rows["002-green"]["releaseOutcome"], "passed")

    # --- spec 119: the default run directory --------------------------------

    def test_the_default_run_directory_is_new_per_run_and_outside_tmp(self):
        self.fixture({"001-green": ["true"]}, {"001-green": ("approved", "complete")})
        self.commit()
        cache = self.root / "cache"
        env = dict(os.environ, XDG_CACHE_HOME=str(cache))
        first = self.sweep(out=False, env=env)
        second = self.sweep(out=False, env=env)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(second.returncode, 0, second.stderr)
        runs = sorted((cache / "spec-spine/sweeps").iterdir())
        self.assertEqual(len(runs), 2, runs)
        short = checked(["git", "rev-parse", "--short", "HEAD"], self.repo)
        for run_dir in runs:
            self.assertTrue(run_dir.name.startswith(short + "-"), run_dir)
            # The second run cleared nothing of the first.
            self.assertTrue((run_dir / "sweep.json").is_file(), run_dir)
            self.assertFalse((run_dir / "tree").exists(), run_dir)
        # Without XDG_CACHE_HOME the default is under $HOME/.cache.
        home = self.root / "home"
        env = {k: v for k, v in os.environ.items() if k != "XDG_CACHE_HOME"}
        env["HOME"] = str(home)
        third = self.sweep(out=False, env=env)
        self.assertEqual(third.returncode, 0, third.stderr)
        self.assertEqual(len(list((home / ".cache/spec-spine/sweeps").iterdir())), 1)

    def test_an_explicit_out_under_the_purged_temp_tree_is_warned_on_macos(self):
        self.fixture({"001-green": ["true"]}, {"001-green": ("approved", "complete")})
        self.commit()
        result = self.sweep()
        self.assertEqual(result.returncode, 0, result.stderr)
        tmp = Path(os.environ.get("TMPDIR", "/tmp")).resolve()
        under_tmp = str(self.out.resolve()).startswith(str(tmp) + os.sep)
        warned = "which macOS purges of files older" in result.stderr
        self.assertEqual(warned, platform.system() == "Darwin" and under_tmp, result.stderr)


    # --- spec 121: the Acceptance workflow's report step ---------------------

    def render(self, code, report=None):
        # The report step exactly as the workflow calls it, with the summary
        # sent to a file. Returns (exit, annotations by level, summary text).
        summary = self.root / "summary.md"
        if summary.exists():
            summary.unlink()
        report = report or self.out / "sweep.json"
        result = run(["python3", REPORTER, "--report", report, "--sweep-exit", str(code),
                      "--summary", summary])
        notes = {"error": [], "warning": [], "notice": []}
        for line in result.stdout.splitlines():
            for level in notes:
                if line.startswith(f"::{level} "):
                    notes[level].append(line)
        text = summary.read_text(encoding="utf-8") if summary.exists() else ""
        return result, notes, text

    def test_a_pending_draft_conceals_no_implemented_failure_and_no_unreadable_result(self):
        self.fixture(
            {
                "001-pending-red": ["false"],
                "002-built-red": ["false"],
                "003-ghost-built": ["true"],
                "004-built-green": ["true"],
            },
            {
                "001-pending-red": ("draft", "pending"),
                "002-built-red": ("approved", "complete"),
                "003-ghost-built": ("approved", "complete"),
                "004-built-green": ("approved", "complete"),
            },
        )
        # The registry keeps 003's member; its document, and so its plan, is gone.
        (self.repo / "specs/003-ghost-built/spec.md").unlink()
        self.commit()
        result = self.sweep(extra=("--release",))
        self.assertEqual(result.returncode, 1, result.stderr)
        rendered, notes, text = self.render(result.returncode)
        self.assertEqual(rendered.returncode, 0, rendered.stdout + rendered.stderr)
        errors = "\n".join(notes["error"])
        self.assertEqual(len(notes["error"]), 2, notes)
        self.assertIn("acceptance 002-built-red::failed for the release", errors)
        self.assertIn("acceptance 003-ghost-built::not-run for the release", errors)
        self.assertEqual(len(notes["warning"]), 1, notes)
        self.assertIn("pending acceptance 001-pending-red::block failed", notes["warning"][0])
        self.assertIn("**Release verdict: NOT CLEAN**", text)
        self.assertIn("Corpus verdict (raw, every selected block): **NOT CLEAN**", text)
        # The sweep's own report follows, unmodified.
        self.assertIn((self.out / "sweep.md").read_text(encoding="utf-8"), text)

    def test_a_pending_draft_alone_leaves_the_release_clean_and_the_corpus_visible(self):
        self.fixture(
            {"001-pending-red": ["false"], "002-built-green": ["true"],
             "003-pending-green": ["true"]},
            {"001-pending-red": ("draft", "pending"),
             "002-built-green": ("approved", "complete"),
             "003-pending-green": ("draft", "in-progress")},
        )
        self.commit()
        result = self.sweep(extra=("--release",))
        self.assertEqual(result.returncode, 0, result.stderr)
        report, _ = self.release_report()
        self.assertEqual(report["verdicts"], {"corpus": "not-clean", "release": "clean"})
        rendered, notes, text = self.render(result.returncode)
        self.assertEqual(rendered.returncode, 0, rendered.stdout + rendered.stderr)
        self.assertEqual(notes["error"], [])
        self.assertEqual(len(notes["warning"]), 1, notes)
        self.assertIn("001-pending-red", notes["warning"][0])
        # A fail-first block passing before its build is a finding, not silence.
        self.assertEqual(len(notes["notice"]), 1, notes)
        self.assertIn("003-pending-green", notes["notice"][0])
        self.assertIn("**Release verdict: CLEAN**", text)
        self.assertIn("Corpus verdict (raw, every selected block): **NOT CLEAN**", text)
        self.assertIn("failed 1", text)

    def test_the_report_step_refuses_evidence_it_cannot_vouch_for(self):
        self.fixture({"001-built-green": ["true"], "002-pending-red": ["false"]},
                     {"001-built-green": ("approved", "complete")})
        self.commit()
        # A corpus-mode report: the workflow must have asked for --release.
        corpus = self.sweep()
        self.assertEqual(corpus.returncode, 1, corpus.stderr)
        rendered, notes, _ = self.render(1)
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("not 'release'", notes["error"][0])
        release = self.sweep(extra=("--release",))
        self.assertEqual(release.returncode, 0, release.stderr)
        # Agreement passes; both directions of disagreement refuse.
        self.assertEqual(self.render(0)[0].returncode, 0)
        rendered, notes, _ = self.render(1)
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("exited 1 but its report's release verdict is 'clean'", notes["error"][0])
        # No exit code recorded, a refusal and an interruption, report or not.
        for code, words in (("", "recorded no exit code"), ("3", "refused (exit 3)"),
                            ("130", "was interrupted (exit 130)")):
            rendered, notes, text = self.render(code)
            self.assertEqual(rendered.returncode, 1, code)
            self.assertIn(words, notes["error"][0])
            self.assertIn("no verdict this run can vouch for", text)
        # Missing, unparseable, and older than 1.1.0.
        rendered, notes, _ = self.render(0, self.root / "absent.json")
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("wrote no report", notes["error"][0])
        garbled = self.root / "garbled.json"
        garbled.write_text("{not json", encoding="utf-8")
        rendered, notes, _ = self.render(0, garbled)
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("unreadable", notes["error"][0])
        old = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        for key in ("mode", "verdicts", "releaseCounts"):
            old.pop(key)
        old["schemaVersion"] = "1.0.0"
        legacy = self.root / "legacy.json"
        legacy.write_text(json.dumps(old), encoding="utf-8")
        rendered, notes, _ = self.render(0, legacy)
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("(1.0.0) is not a 1.x report carrying both verdicts", notes["error"][0])
        old["schemaVersion"] = None
        legacy.write_text(json.dumps(old), encoding="utf-8")
        rendered, notes, _ = self.render(0, legacy)
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("schema (absent)", notes["error"][0])
        # And the other direction of disagreement, on a real not-clean report.
        self.fixture_reset()
        self.fixture({"001-built-red": ["false"]}, {"001-built-red": ("approved", "complete")})
        self.commit()
        red = self.sweep(extra=("--release",))
        self.assertEqual(red.returncode, 1, red.stderr)
        # The report read below is this second sweep's, not the first's.
        second = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        self.assertEqual(second["revision"], self.sha)
        self.assertEqual([row["id"] for row in second["specs"]], ["001-built-red"])
        rendered, notes, _ = self.render(0)
        self.assertEqual(rendered.returncode, 1)
        self.assertIn("exited 0 but its report's release verdict is 'not-clean'", notes["error"][0])

    # --- spec 150: the selector ---------------------------------------------

    def change(self, files):
        # One commit on top of the fixture: writes each file (relative path to
        # text), regenerates the ledger so no plan read is stale, and commits.
        # Returns the base the change is measured from.
        base = self.sha
        for rel, text in files.items():
            path = self.repo / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        checked([BIN, "--repo", self.repo, "compile"])
        checked([BIN, "--repo", self.repo, "index"])
        self.commit()
        return base

    def affected(self, base, expected):
        # Sweeps with --affected-by and checks the selection is exactly
        # `expected` ({id: rule}), in the report, the summary and on stderr.
        result = self.sweep(extra=("--affected-by", base))
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        self.assertEqual(report["schemaVersion"], "1.2.0")
        self.assertEqual(report["selection"], f"affected-by {base}")
        self.assertEqual(report["affectedBy"]["base"], base)
        self.assertEqual(report["affectedBy"]["selected"], len(expected))
        self.assertEqual({row["id"]: row["selectedBy"] for row in report["specs"]}, expected)
        self.assertEqual(report["counts"]["passed"], len(expected))
        summary = (self.out / "sweep.md").read_text(encoding="utf-8")
        for sid, rule in expected.items():
            self.assertIn(f"| {sid} | {rule} | passed |", summary)
            self.assertIn(f"  selected      {sid} ({rule})", result.stderr)
        return report

    def test_affected_by_engine_source_selects_every_spec(self):
        # Spec 158 3.3: the trigger is configuration, so the fixture configures
        # it, as this repository does for 150's engine-source list.
        self.fixture({"001-a": ["true"], "002-b": ["true"], "003-c": ["true"]},
                     config='[acceptance]\nselect_all_on = ["crates/*/src/**/*"]\n')
        self.commit()
        base = self.change({"crates/demo/src/lib.rs": "pub fn f() {}\n"})
        report = self.affected(base, dict.fromkeys(("001-a", "002-b", "003-c"), "select-all"))
        self.assertIn("crates/demo/src/lib.rs", report["affectedBy"]["changedPaths"])
        self.assertEqual(report["affectedBy"]["corpusSize"], 3)

    def test_affected_by_a_changed_spec_selects_itself(self):
        self.fixture({"001-a": ["true"], "002-b": ["true"], "003-c": ["true"]})
        self.commit()
        spec = (self.repo / "specs/002-b/spec.md").read_text(encoding="utf-8")
        base = self.change({"specs/002-b/spec.md": spec + "\nAmended prose.\n"})
        self.affected(base, {"002-b": "changed-spec"})

    def test_affected_by_a_named_spec_is_selected(self):
        # 001 names 002 by id, 003 by its short ordinal; neither names a path.
        self.fixture({
            "001-a": ["true see 002-b"],
            "002-b": ["true"],
            "003-c": ["true verify 002 --plan"],
            "004-d": ["true 0020 x002"],
        })
        self.commit()
        spec = (self.repo / "specs/002-b/spec.md").read_text(encoding="utf-8")
        base = self.change({"specs/002-b/spec.md": spec + "\nAmended prose.\n"})
        self.affected(base, {"001-a": "names-spec", "002-b": "changed-spec",
                             "003-c": "names-spec"})

    def test_affected_by_a_named_path_is_selected(self):
        self.fixture({"001-a": ["test -f tools/helper.sh"], "002-b": ["true"]})
        (self.repo / "tools").mkdir()
        (self.repo / "tools/helper.sh").write_text("echo one\n", encoding="utf-8")
        self.commit()
        base = self.change({"tools/helper.sh": "echo two\n"})
        self.affected(base, {"001-a": "names-path"})

    def test_affected_by_a_named_test_is_selected(self):
        # 001 runs the changed target, 002 the whole crate; 003 another target
        # of the same crate, 004 the same target name in another crate.
        self.fixture({
            "001-a": ["true cargo test -p demo --test widget --locked"],
            "002-b": ["true cargo test -p demo --locked"],
            "003-c": ["true cargo test -p demo --test other --locked"],
            "004-d": ["true cargo test -p elsewhere --test widget"],
        })
        self.commit()
        base = self.change({"crates/demo/tests/widget.rs": "#[test]\nfn t() {}\n"})
        self.affected(base, {"001-a": "names-test", "002-b": "names-test"})

    def test_affected_by_an_unrelated_spec_is_not_selected(self):
        # Outside engine source the selection is narrower than the corpus: a
        # change reaching one spec runs that spec's block and no other.
        self.fixture({
            "001-a": ["test -f tools/helper.sh"],
            "002-b": ["true"],
            "003-c": ["cargo --version >/dev/null || true", "test -f README"],
        })
        (self.repo / "tools").mkdir()
        (self.repo / "tools/helper.sh").write_text("echo one\n", encoding="utf-8")
        self.commit()
        base = self.change({"tools/helper.sh": "echo two\n"})
        report = self.affected(base, {"001-a": "names-path"})
        self.assertEqual(report["affectedBy"]["corpusSize"], 3)
        self.assertLess(len(report["specs"]), report["affectedBy"]["corpusSize"])
        self.assertFalse((self.out / "logs/002-b.log").exists())
        self.assertFalse((self.out / "logs/003-c.log").exists())

    # Spec 157 3.2: --shard i/n runs the i-th of n disjoint parts of the
    # selection, by position in corpus order, and the parts cover it once.
    def shards(self, n, extra=()):
        ran = []
        for i in range(1, n + 1):
            result = self.sweep(extra=(*extra, "--shard", f"{i}/{n}"))
            self.assertEqual(result.returncode, 0, result.stderr)
            report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
            self.assertEqual(report["schemaVersion"], "1.3.0")
            shard = report["shard"]
            self.assertEqual((shard["index"], shard["count"]), (i, n))
            self.assertEqual(shard["specs"], [s["id"] for s in report["specs"]])
            self.assertEqual(report["counts"]["passed"], len(shard["specs"]))
            ran.append((shard["selectionSize"], shard["specs"]))
        return ran

    def test_shards_partition_the_selection(self):
        ids = [f"00{k}-s" for k in range(1, 6)]
        self.fixture({sid: ["true"] for sid in ids})
        self.commit()
        # n smaller than, equal to and larger than the selection of five.
        for n in (2, 5, 7):
            ran = self.shards(n)
            self.assertEqual({size for size, _ in ran}, {5})
            for i, (_, specs) in enumerate(ran):
                self.assertEqual(specs, [sid for k, sid in enumerate(ids) if k % n == i])
            flat = [sid for _, specs in ran for sid in specs]
            self.assertEqual(sorted(flat), ids, f"n={n}: not one of each")
        # The same partition over an --affected-by selection (two of five).
        base = self.sha
        spec = self.repo / "specs/002-s/spec.md"
        spec.write_text(spec.read_text(encoding="utf-8") + "\n", encoding="utf-8")
        spec = self.repo / "specs/004-s/spec.md"
        spec.write_text(spec.read_text(encoding="utf-8") + "\n", encoding="utf-8")
        checked([BIN, "--repo", self.repo, "compile"])
        checked([BIN, "--repo", self.repo, "index"])
        self.commit()
        ran = self.shards(3, extra=("--affected-by", base))
        self.assertEqual({size for size, _ in ran}, {2})
        self.assertEqual([specs for _, specs in ran], [["002-s"], ["004-s"], []])
        report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        self.assertEqual(report["affectedBy"]["selected"], 2)

    def test_shard_refuses_a_bad_value(self):
        self.fixture({"001-a": ["true"]})
        self.commit()
        # The control: a script that refused --shard outright would pass every
        # refusal below, so a valid value must run first.
        result = self.sweep(extra=("--shard", "1/1"))
        self.assertEqual(result.returncode, 0, result.stderr)
        shutil.rmtree(self.out)
        bad = ["", "1", "0/2", "3/2", "1/0", "a/2", "1/b", "1/2/3", "-1/2", "/2", "1/"]
        for value in bad:
            result = self.sweep(extra=("--shard", value))
            self.assertEqual(result.returncode, 3, f"--shard {value!r}: {result.stderr}")
            self.assertIn("--shard", result.stderr)
            self.assertFalse(self.out.exists(), f"--shard {value!r} created the run directory")
        result = self.sweep(extra=("--only", "001", "--shard", "1/2"))
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("--shard", result.stderr)
        self.assertFalse(self.out.exists())

    # --- spec 232: the deal behind --shard ----------------------------------

    def deal(self, ids, n):
        result = run([sys.executable, DEALER, "--shards", n], input="\n".join(ids) + "\n")
        self.assertEqual(result.returncode, 0, result.stderr)
        rows = [line.split("\t") for line in result.stdout.splitlines()]
        self.assertEqual([sid for _, sid in rows], ids)
        return {sid: int(shard) for shard, sid in rows}

    def test_the_deal_spreads_the_slow_specs(self):
        # The four slowest specs of the nightly's first sharded run share a
        # residue modulo 4, so the position rule put them all in one shard.
        slow = [
            "056-the-contract-records-the-lifecycle-table",
            "064-compile-warnings-reach-the-gate",
            "092-the-engine-ships-governance-not-an-environment",
            "120-a-scoped-sweep-judges-the-binary-the-blocks-name",
        ]
        self.assertEqual({int(sid[:3]) % 4 for sid in slow}, {0})
        self.assertEqual(sorted(self.deal(slow, 4).values()), [1, 2, 3, 4])
        # Over every timed spec, no two shards differ by more than the slowest
        # spec. The position rule fails the same check.
        rows = re.findall(r"^(\d+)\t(\S+)$", DEALER.read_text(encoding="utf-8"), re.M)
        seconds = {sid: int(value) for value, sid in rows}
        ids = sorted(seconds)

        def spread(shard_of):
            load = dict.fromkeys(range(1, 5), 0)
            for sid in ids:
                load[shard_of[sid]] += seconds[sid]
            return max(load.values()) - min(load.values())

        self.assertLessEqual(spread(self.deal(ids, 4)), max(seconds.values()))
        by_position = {sid: k % 4 + 1 for k, sid in enumerate(ids)}
        self.assertGreater(spread(by_position), max(seconds.values()))

    def test_an_untimed_spec_is_dealt_as_slow(self):
        # Two one-second specs share the shard the untimed one is not in. Dealt
        # as a fast spec, it would have taken the third.
        fast = re.findall(r"^1\t(\S+)$", DEALER.read_text(encoding="utf-8"), re.M)[:2]
        dealt = self.deal(["000-untimed", *fast], 2)
        self.assertEqual(dealt[fast[0]], dealt[fast[1]])
        self.assertNotEqual(dealt["000-untimed"], dealt[fast[0]])

    def test_shard_refuses_a_bad_deal(self):
        ids = ["001-a", "002-b", "003-c"]
        self.fixture({sid: ["true"] for sid in ids})
        self.commit()
        # The sweep finds the deal beside itself, so a copy takes a planted one.
        tools = self.root / "tools"
        tools.mkdir()
        sweep = tools / "verify-sweep.sh"
        shutil.copy(SCRIPT, sweep)
        shutil.copy(SOURCE / "scripts/candidate-view.sh", tools)
        planted = tools / "acceptance-deal.py"
        good = "1\t001-a\n2\t002-b\n1\t003-c\n"
        plant = "import sys\nsys.stdout.write({!r})\nsys.exit({})\n"
        # The control: a planted deal that covers the selection is obeyed.
        planted.write_text(plant.format(good, 0), encoding="utf-8")
        result = self.sweep(extra=("--shard", "1/2"), script=sweep)
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads((self.out / "sweep.json").read_text(encoding="utf-8"))
        self.assertEqual(report["shard"]["specs"], ["001-a", "003-c"])
        for name, text, code in (
            ("dropped", "1\t001-a\n2\t002-b\n", 0),
            ("doubled", good + "2\t001-a\n", 0),
            ("swapped for a double", "1\t001-a\n2\t002-b\n2\t002-b\n", 0),
            ("invented", good + "2\t004-d\n", 0),
            ("outside", good.replace("2\t", "3\t"), 0),
            ("shard zero", good.replace("2\t", "0\t"), 0),
            ("malformed", good.replace("2\t", "2 "), 0),
            ("empty", "", 0),
            ("failed", good, 1),
        ):
            with self.subTest(name):
                shutil.rmtree(self.out)
                planted.write_text(plant.format(text, code), encoding="utf-8")
                result = self.sweep(extra=("--shard", "1/2"), script=sweep)
                self.assertEqual(result.returncode, 3, result.stderr)
                self.assertIn("deal", result.stderr)
                self.assertFalse((self.out / "sweep.json").exists())

    # --- spec 226: the join over the nightly's shards -----------------------

    def shard_reports(self, n):
        # Five specs swept in n real shards, each report laid out as the
        # workflow downloads it: one directory per artifact.
        self.fixture({f"00{k}-s": ["true"] for k in range(1, 6)})
        self.commit()
        shards = self.root / "shards"
        for i in range(1, n + 1):
            result = self.sweep(extra=("--release", "--shard", f"{i}/{n}"))
            self.assertIn(result.returncode, (0, 1), result.stderr)
            target = shards / f"acceptance-{self.sha}-shard-{i}"
            target.mkdir(parents=True)
            shutil.copy(self.out / "sweep.json", target / "sweep.json")
        return shards

    def join(self, shards, n):
        return run([sys.executable, JOINER, "--reports", shards, "--shards", n,
                    "--rev", self.sha, "--repo", self.repo])

    def refused(self, shards, n, *words):
        result = self.join(shards, n)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("coverage NOT proven", result.stdout)
        for word in words:
            self.assertIn(word, result.stdout)

    def rewrite(self, shards, i, change):
        path = shards / f"acceptance-{self.sha}-shard-{i}" / "sweep.json"
        report = json.loads(path.read_text(encoding="utf-8"))
        change(report)
        path.write_text(json.dumps(report), encoding="utf-8")

    def test_join_accepts_a_complete_partition(self):
        shards = self.shard_reports(3)
        result = self.join(shards, 3)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(f"coverage proven at {self.sha}: 5 specs, each asked exactly once",
                      result.stdout)
        self.assertIn("shard 1 of 3: 2 specs", result.stdout)
        self.assertIn("shard 3 of 3: 1 specs", result.stdout)

    def test_join_refuses_a_missing_shard(self):
        shards = self.shard_reports(3)
        gone = shards / f"acceptance-{self.sha}-shard-2"
        report = (gone / "sweep.json").read_bytes()
        shutil.rmtree(gone)
        self.refused(shards, 3, "shard 2 left no report", "2 spec(s) in the corpus not asked",
                     "002-s", "005-s")
        # An artifact that holds no readable report is a missing shard too.
        gone.mkdir()
        self.refused(shards, 3, "shard 2 left no report")
        (gone / "sweep.json").write_bytes(report[:40])
        self.refused(shards, 3, "not a readable shard report", "shard 2 left no report")
        # And no artifact at all, which is what a run cancelled early leaves.
        shutil.rmtree(shards)
        shards.mkdir()
        self.refused(shards, 3, "shard 1 left no report", "5 spec(s) in the corpus not asked")

    def test_join_refuses_a_spec_in_two_shards(self):
        shards = self.shard_reports(3)

        def repeat(report):
            report["shard"]["specs"].append("001-s")
            report["specs"].append(dict(report["specs"][0], id="001-s"))

        self.rewrite(shards, 2, repeat)
        self.refused(shards, 3, "1 spec(s) asked more than once: 001-s")

    def test_join_refuses_a_union_short_of_the_corpus(self):
        shards = self.shard_reports(2)

        # Every shard agrees on a selection of four: only git knows of a fifth.
        def forget(report):
            report["shard"]["selectionSize"] = 4
            report["shard"]["specs"] = [s for s in report["shard"]["specs"] if s != "005-s"]
            report["specs"] = [s for s in report["specs"] if s["id"] != "005-s"]

        for i in (1, 2):
            self.rewrite(shards, i, forget)
        self.refused(shards, 2, "1 spec(s) in the corpus not asked: 005-s")

    def test_join_refuses_reports_that_disagree(self):
        shards = self.shard_reports(2)
        path = shards / f"acceptance-{self.sha}-shard-2" / "sweep.json"
        good = path.read_text(encoding="utf-8")
        for change, words in (
            (lambda r: r.update(revision="0" * 40), "states revision"),
            (lambda r: r.update(selection="only 002-s"), "states selection"),
            (lambda r: r["shard"].update(count=3), "states count 3"),
            (lambda r: r["shard"].update(selectionSize=6), "states size 6"),
            (lambda r: r["shard"].update(index=1), "shard 1 has more than one report"),
            (lambda r: r["shard"].update(index=9), "outside 1..2"),
            (lambda r: r["shard"]["specs"].pop(), "disagree"),
        ):
            self.rewrite(shards, 2, change)
            self.refused(shards, 2, words)
            path.write_text(good, encoding="utf-8")
        self.assertEqual(self.join(shards, 2).returncode, 0)

    def ahead(self, blocks, pin="0.0.1", releases=("0.0.1",)):
        # A revision whose version is the engine's own and whose pin is <pin>.
        # The derived trees are written at the version's own pin, then the pin
        # and its two records are set back, as a release in flight has them.
        version = checked([BIN, "--version"]).removeprefix("spec-spine ")
        config = ('derived_dir = ".statecraft/derived"\n'
                  'state_dir = ".statecraft/state"\n\n[index]\nextra_hashed_inputs = '
                  '["spec-spine.toml", ".statecraft/environment.json"]\n\n[meta]\n'
                  f'required_version = "={version}"\n')
        self.fixture({sid: [line.replace("VERSION", version) for line in lines]
                      for sid, lines in blocks.items()}, config=config)
        environment = self.repo / ".statecraft/environment.json"
        environment.write_text(
            f'{{\n  "pins": {{\n    "spec_spine": "{version}"\n  }}\n}}\n', encoding="utf-8")
        (self.repo / "Cargo.toml").write_text(
            f'[workspace.package]\nversion = "{version}"\n', encoding="utf-8")
        (self.repo / ".gitignore").write_text("build-meta.json\n", encoding="utf-8")
        checked([BIN, "--repo", self.repo, "index"])
        toml = self.repo / "spec-spine.toml"
        inputs = self.repo / ".statecraft/derived/codebase-index/inputs.json"
        toml.write_text(toml.read_text().replace(f'"={version}"', f'"={pin}"'))
        environment.write_text(environment.read_text().replace(version, pin))
        inputs.write_text(re.sub(r"[0-9a-f]{64}", "0" * 64, inputs.read_text(), count=1))
        self.commit()
        for release in releases:
            checked(["git", "-c", "tag.gpgsign=false", "tag", f"v{release}"], self.repo)
        return version

    def test_a_version_one_release_ahead_is_swept_in_the_candidate_view(self):
        # The first block sees the raised pin on a clean tree, then leaves
        # residue of both kinds; the second proves the restore went back to the
        # view and not to the revision, whose pin the engine refuses.
        sees = "grep -qx 'required_version = \"=VERSION\"' spec-spine.toml"
        clean = 'test -z "$(git status --porcelain)"'
        version = self.ahead({
            "001-a": [sees, clean, "echo changed > sentinel",
                      "git -c user.name=x -c user.email=x@example.invalid "
                      "-c commit.gpgsign=false commit -qam residue"],
            "002-b": [sees, clean, "grep -qx original sentinel"],
        })
        self.assertNotEqual(run([BIN, "--repo", self.repo, "check"]).returncode, 0)
        # The premise of the second block: fixture() commits this file, so a
        # restore brings its first content back and does not remove it.
        self.assertEqual(checked(["git", "show", "HEAD:sentinel"], self.repo), "original")
        result = self.sweep()
        self.assertEqual(result.returncode, 0, result.stderr)
        report = self.report({"passed": 2})
        self.assertEqual(report["schemaVersion"], "1.4.0")
        said = f"judged as pinned to {version}; the committed pin is 0.0.1"
        self.assertIn(said, report["candidateView"]["statement"])
        self.assertNotEqual(report["candidateView"]["tree"], self.sha)
        self.assertIn(said, (self.out / "sweep.md").read_text(encoding="utf-8"))
        self.assertIn(said, result.stderr)

    def test_affected_by_selects_in_the_candidate_view(self):
        self.ahead({"001-a": ["true"], "002-b": ["test -f notes.txt"]})
        base = self.sha
        (self.repo / "notes.txt").write_text("x\n", encoding="utf-8")
        self.commit()
        result = self.sweep(extra=("--affected-by", base))
        self.assertEqual(result.returncode, 0, result.stderr)
        report = self.report({"passed": 1})
        self.assertEqual([row["id"] for row in report["specs"]], ["002-b"])
        self.assertEqual(report["schemaVersion"], "1.4.0")

    def test_a_revision_the_view_refuses_is_not_swept(self):
        # Two releases behind. The marker proves that no block ran.
        marker = self.root / "ran"
        self.ahead({"001-a": [f"touch {shlex.quote(str(marker))}"]},
                   releases=("0.0.1", "0.0.2"))
        result = self.sweep()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("not the release immediately before", result.stderr)
        self.assertFalse(marker.exists())
        self.assertFalse((self.out / "sweep.json").exists())

    def test_a_pin_equal_to_the_version_reports_no_view(self):
        version = checked([BIN, "--version"]).removeprefix("spec-spine ")
        self.ahead({"001-a": ["true"]}, pin=version, releases=())
        inputs = ".statecraft/derived/codebase-index/inputs.json"
        checked([BIN, "--repo", self.repo, "index"])
        if checked(["git", "status", "--porcelain", inputs], self.repo):
            self.commit()
        result = self.sweep()
        self.assertEqual(result.returncode, 0, result.stderr)
        report = self.report({"passed": 1})
        self.assertEqual(report["schemaVersion"], "1.1.0")
        self.assertNotIn("candidateView", report)

    def test_a_block_runs_without_background_housekeeping(self):
        # The caller's own setting survives beside the two the sweep adds, and a
        # commit in a block starts no maintenance process.
        trace = self.root / "trace"
        self.fixture({"001-a": [
            'test "$(git config gc.auto)" = 0',
            'test "$(git config maintenance.auto)" = false',
            'test "$(git config fixture.caller)" = kept',
            f"GIT_TRACE={shlex.quote(str(trace))} git -c user.name=x "
            "-c user.email=x@example.invalid -c commit.gpgsign=false "
            "commit -q --allow-empty -m x",
        ]})
        self.commit()
        # Nine settings written 09: git reads that as decimal, a shell's
        # arithmetic as a bad octal.
        for count, written in ((1, "1"), (9, "09")):
            with self.subTest(count=written):
                env = dict(os.environ, GIT_CONFIG_COUNT=written)
                for i in range(count):
                    env[f"GIT_CONFIG_KEY_{i}"] = "fixture.caller"
                    env[f"GIT_CONFIG_VALUE_{i}"] = "kept"
                shutil.rmtree(self.out, ignore_errors=True)
                trace.unlink(missing_ok=True)
                result = self.sweep(env=env)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.report({"passed": 1})
                said = trace.read_text(encoding="utf-8")
                self.assertIn("commit", said)
                self.assertNotIn("maintenance run", said)

    def test_a_malformed_git_config_count_is_refused(self):
        self.fixture({"001-a": ["true"]})
        self.commit()
        # git refuses the same value, so the script's own first git call may be
        # the one that stops it. Either way nothing runs and nothing is written.
        result = self.sweep(env=dict(os.environ, GIT_CONFIG_COUNT="x"))
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertFalse((self.out / "sweep.json").exists())

    def fixture_reset(self):
        # A second fixture in the same test: the repository is rebuilt from
        # scratch at the same path, and the next sweep clears and rewrites
        # self.out (spec 089 3.6), which the caller then checks. The run
        # directory is a sibling of the repository, never inside it.
        self.assertNotIn(self.repo, self.out.parents)
        shutil.rmtree(self.repo)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sweep-script", type=Path, default=SCRIPT)
    args = parser.parse_args()
    SCRIPT = args.sweep_script.resolve()
    if not BIN.is_file() or not os.access(BIN, os.X_OK):
        parser.error("build the in-tree binary: cargo build --release --locked -p spec-spine-cli")
    if not SCRIPT.is_file():
        parser.error(f"sweep script not found: {SCRIPT}")
    unittest.main(argv=[__file__], verbosity=2)
