// Spec: specs/233-a-launcher-reports-the-trust-it-had/spec.md
//! Spec 233: `trust` names what the digest was compared with, and a launcher
//! runs below an engine without being able to start itself without end.
//!
//! Every fixture that starts a launcher counts its own starts and stops, so a
//! regression fails a test instead of filling the process table.

// Shell-script engines, as in the launcher's other tests.
#![cfg(unix)]

mod common;

use std::path::Path;
use std::process::Command;

use common::*;

const PIN: &str = "0.28.0";
const PROBE: &str = "SPEC_SPINE_LAUNCHER_PROBE";
const DEPTH: &str = "SPEC_SPINE_LAUNCH_DEPTH";

fn world() -> (World, std::path::PathBuf) {
    let w = World::new();
    let r = w.repo("r", "=0.28.0");
    (w, r)
}

/// An engine that logs the variables it was run with, then does `then`.
fn engine(log: &Path, then: &str) -> String {
    format!(
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'spec-spine {PIN}'; exit 0; fi\n\
         if [ \"$1\" = launcher ]; then exit 3; fi\n\
         echo \"$1 depth=${DEPTH} probe=${PROBE} launched=${{SPEC_SPINE_LAUNCHED:+set}}\" >> '{log}'\n\
         if [ \"$(wc -l < '{log}')\" -gt 12 ]; then exit 9; fi\n{then}\n",
        log = log.display()
    )
}

/// `trust` as the JSON report and the text form give it; they must agree.
fn trust(mut cmd: impl FnMut() -> Command, rule: &str) -> String {
    let o = cmd()
        .args(["launcher", "resolve", "--json"])
        .output()
        .unwrap();
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schemaVersion"], "0.2.0");
    assert_eq!(v["report"]["rule"], rule);
    let json = v["report"]["trust"].as_str().unwrap().to_string();
    let o = cmd().args(["launcher", "resolve"]).output().unwrap();
    assert!(
        stdout(&o).lines().any(|l| l == format!("trust: {json}")),
        "{}",
        stdout(&o)
    );
    json
}

#[test]
fn trust_names_what_each_rule_compared() {
    let body = stub(PIN, "x");
    for lock in [false, true] {
        let (w, r) = world();
        let digest = w.store_engine(PIN, &body);
        if lock {
            w.write_lock(&r, PIN, &digest, "");
        }
        let want = |without: &str| if lock { "lock" } else { without }.to_string();
        assert_eq!(trust(|| w.cmd(&r), "store"), want("published-digest"));

        let over = w.path("over/spec-spine");
        write_exec(&over, &body);
        let named = || {
            let mut c = w.cmd(&r);
            c.env("SPEC_SPINE_ENGINE", &over);
            c
        };
        assert_eq!(trust(named, "override"), want("none"));

        w.git_init(&r);
        write_exec(&r.join(".bin/spec-spine"), &body);
        assert_eq!(trust(|| w.cmd(&r), "tool-dir"), want("none"));
    }
}

#[test]
fn an_engine_can_call_the_launcher() {
    let (w, r) = world();
    let log = w.path("runs.txt");
    let then = format!("if [ \"$1\" = outer ]; then exec '{LAUNCHER}' inner; fi\nexit 7");
    w.store_engine(PIN, &engine(&log, &then));
    let o = w.cmd(&r).arg("outer").output().unwrap();
    assert_eq!(code(&o), 7, "the inner engine's status: {}", stderr(&o));
    assert_eq!(
        read_kv(&log),
        [
            "outer depth=1 probe= launched=set",
            "inner depth=2 probe= launched=set"
        ]
    );
}

#[test]
fn an_engine_that_launches_itself_without_end_is_stopped_at_eight() {
    let (w, r) = world();
    let log = w.path("runs.txt");
    w.store_engine(PIN, &engine(&log, &format!("exec '{LAUNCHER}' again")));
    let o = w.cmd(&r).arg("again").output().unwrap();
    assert_eq!(code(&o), 4, "{}", stderr(&o));
    assert!(stderr(&o).contains(DEPTH), "{}", stderr(&o));
    assert_eq!(read_kv(&log).len(), 8);
}

#[test]
fn a_depth_that_is_not_below_the_limit_or_not_a_number_runs_nothing() {
    let (w, r) = world();
    let log = w.path("runs.txt");
    w.store_engine(PIN, &engine(&log, "exit 0"));
    for v in ["8", "x"] {
        for args in [&["check"][..], &["launcher", "resolve"]] {
            let o = w.cmd(&r).env(DEPTH, v).args(args).output().unwrap();
            assert_eq!(code(&o), 4, "{v} {args:?}: {}", stderr(&o));
            assert!(stderr(&o).contains(DEPTH), "{v}: {}", stderr(&o));
        }
    }
    assert!(!log.exists(), "the engine must not run");
}

/// The marker is refused before a repository is read, so the answer is the same
/// where there is none. Naming itself reads nothing and starts nothing, and is
/// how a launcher is recognised, so it still answers.
#[test]
fn a_launcher_asked_a_question_refuses_before_it_reads_a_repository() {
    let (w, r) = world();
    let log = w.path("runs.txt");
    w.store_engine(PIN, &engine(&log, "exit 0"));
    let nowhere = w.path("decoy");
    for dir in [&r, &nowhere] {
        for args in [&["--version"][..], &["check"], &["launcher", "resolve"]] {
            let o = w.cmd(dir).env(PROBE, "1").args(args).output().unwrap();
            assert_eq!(code(&o), 4, "{args:?}: {}", stderr(&o));
            assert!(stderr(&o).contains(PROBE), "{}", stderr(&o));
        }
        let o = w
            .cmd(dir)
            .env(PROBE, "1")
            .args(["launcher", "--version"])
            .output()
            .unwrap();
        assert_eq!(code(&o), 0);
    }
    assert!(!log.exists(), "the engine must not run");
}
