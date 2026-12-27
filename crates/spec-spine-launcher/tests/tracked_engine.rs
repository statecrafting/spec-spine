// Spec: specs/251-the-launcher-runs-no-tracked-engine/spec.md
//! The launcher runs no `.bin` engine that Git tracks. Every engine here leaves
//! a file behind when it is started for any reason, its version included.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Output;

use common::*;

const PIN: &str = "0.28.0";
const ENGINE: &str = ".bin/spec-spine";

struct Case {
    w: World,
    r: PathBuf,
    ran: PathBuf,
}

impl Case {
    /// A repository in a Git work tree, with no engine yet.
    fn new() -> Case {
        let c = Case::bare();
        c.w.git_init(&c.r);
        c
    }

    /// The same, outside any work tree.
    fn bare() -> Case {
        let w = World::new();
        let r = w.repo("r", &format!("={PIN}"));
        let ran = w.path("ran");
        Case { w, r, ran }
    }

    fn body(&self) -> String {
        let mark = format!("#!/bin/sh\ntouch '{}'\n", self.ran.display());
        stub(PIN, "tool").replacen("#!/bin/sh\n", &mark, 1)
    }

    fn engine_at(&self, path: &str) {
        write_exec(&self.r.join(path), &self.body());
    }

    fn track(&self, path: &str) {
        self.w.git(&self.r, &["add", "-f", "--", path]);
    }

    /// An index entry with no file of that name behind it, as on a file system
    /// that opens the engine under another spelling.
    fn index_entry(&self, mode: &str, name: &str) {
        let blob = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
        self.w
            .git(&self.r, &["hash-object", "-w", "-t", "blob", "/dev/null"]);
        let entry = format!("{mode},{blob},{name}");
        self.w
            .git(&self.r, &["update-index", "--add", "--cacheinfo", &entry]);
    }

    fn run(&self, args: &[&str]) -> Output {
        self.w.cmd(&self.r).args(args).output().unwrap()
    }

    fn assert_refused(&self, says: &str) {
        for args in [
            &["check"][..],
            &["--version"],
            &["launcher", "resolve"],
            &["launcher", "install"],
        ] {
            let o = self.run(args);
            assert_eq!(code(&o), 2, "{args:?}: {}{}", stdout(&o), stderr(&o));
            let e = stderr(&o);
            assert!(e.contains(says), "{args:?}: {e}");
            assert!(e.contains(ENGINE), "{args:?}: {e}");
            assert!(e.contains("Stop tracking the file"), "{args:?}: {e}");
            assert!(e.contains("launcher install"), "{args:?}: {e}");
        }
        assert!(!self.ran.exists(), "the engine was started");
    }

    fn assert_runs(&self) {
        let o = self.run(&["check"]);
        assert_eq!(code(&o), 0, "{}", stderr(&o));
        assert_eq!(stdout(&o), format!("engine {PIN}\n"));
        assert!(self.ran.exists());
    }
}

const TRACKED: &str = "Git tracks it";
const UNKNOWN: &str = "Git could not be asked";

#[test]
fn an_untracked_engine_runs_ignored_or_not() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.assert_runs();
    fs::write(c.r.join(".gitignore"), ".bin/\n").unwrap();
    c.assert_runs();
}

#[test]
fn a_tracked_engine_is_refused_at_every_verb() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.track(ENGINE);
    c.assert_refused(TRACKED);
}

#[test]
fn neither_a_lock_nor_the_store_changes_that() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.track(ENGINE);
    c.w.store_engine(PIN, &stub(PIN, "store"));
    c.assert_refused(TRACKED);
    let digest = sha256_bytes(c.body().as_bytes());
    c.w.write_lock(&c.r, PIN, &digest, "");
    c.assert_refused(TRACKED);
}

#[test]
fn the_refusal_is_reported_as_the_other_refusals_are() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.track(ENGINE);
    let o = c.run(&["launcher", "resolve", "--json"]);
    assert_eq!(code(&o), 2);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["error"]["kind"], "refused", "{v}");
    assert!(!c.ran.exists());
}

#[test]
fn another_spelling_of_the_name_counts() {
    for name in [".BIN/Spec-Spine", ".bin/\u{17f}pec-spine"] {
        let c = Case::new();
        c.engine_at(ENGINE);
        c.index_entry("100755", name);
        c.assert_refused(TRACKED);
    }
}

#[test]
fn a_tracked_link_on_the_way_counts() {
    let c = Case::new();
    c.engine_at("elsewhere/spec-spine");
    symlink("elsewhere", c.r.join(".bin")).unwrap();
    c.track(".bin");
    c.assert_refused(TRACKED);

    // The file itself is the link.
    let c = Case::new();
    c.engine_at("elsewhere/engine");
    fs::create_dir(c.r.join(".bin")).unwrap();
    symlink("../elsewhere/engine", c.r.join(ENGINE)).unwrap();
    c.track(ENGINE);
    c.assert_refused(TRACKED);
}

#[test]
fn a_submodule_in_its_place_counts() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.index_entry("160000", ".bin");
    c.assert_refused(TRACKED);
}

#[test]
fn an_untracked_link_is_followed_to_what_git_tracks() {
    let absolute = |c: &Case| c.r.join("tools/engine");
    let relative = |_: &Case| PathBuf::from("../tools/engine");
    let around = |c: &Case| {
        let name = c.r.file_name().unwrap().to_owned();
        Path::new("../..").join(name).join("tools/engine")
    };
    let to: [&dyn Fn(&Case) -> PathBuf; 3] = [&absolute, &relative, &around];
    for to in to {
        let c = Case::new();
        c.engine_at("tools/engine");
        c.track("tools/engine");
        fs::create_dir(c.r.join(".bin")).unwrap();
        symlink(to(&c), c.r.join(ENGINE)).unwrap();
        c.assert_refused(TRACKED);
    }

    // Through a second link, which is the tracked one.
    let c = Case::new();
    c.engine_at("real/engine");
    symlink("real", c.r.join("tools")).unwrap();
    c.track("tools");
    fs::create_dir(c.r.join(".bin")).unwrap();
    symlink("../tools/engine", c.r.join(ENGINE)).unwrap();
    c.assert_refused(TRACKED);
}

#[test]
fn an_untracked_link_to_an_untracked_file_runs() {
    let c = Case::new();
    let outside = c.w.path("installed/spec-spine");
    write_exec(&outside, &c.body());
    fs::create_dir(c.r.join(".bin")).unwrap();
    symlink(&outside, c.r.join(ENGINE)).unwrap();
    c.assert_runs();
}

#[test]
fn a_link_through_a_name_that_cannot_be_compared_is_refused() {
    let c = Case::new();
    c.engine_at("t\u{f6}ols/engine");
    fs::create_dir(c.r.join(".bin")).unwrap();
    symlink("../t\u{f6}ols/engine", c.r.join(ENGINE)).unwrap();
    c.assert_refused(UNKNOWN);
}

#[test]
fn a_tracked_neighbour_does_not_count() {
    let c = Case::new();
    c.engine_at(ENGINE);
    fs::write(c.r.join(".bin/README"), "x\n").unwrap();
    c.track(".bin/README");
    c.assert_runs();
}

/// A project below the top of the work tree, under a name that is not ASCII.
#[test]
fn a_project_in_a_subdirectory_is_judged_by_its_own_file() {
    let mut c = Case::new();
    let name = "pr\u{f6}ject/app";
    c.w.repo(&format!("r/{name}"), &format!("={PIN}"));
    c.engine_at(ENGINE);
    c.track(ENGINE);
    c.r = c.r.join(name);
    c.engine_at(ENGINE);
    c.assert_runs();
    fs::remove_file(&c.ran).unwrap();
    c.track(ENGINE);
    c.assert_refused(TRACKED);
}

#[test]
fn outside_a_work_tree_the_file_is_refused() {
    let c = Case::bare();
    c.engine_at(ENGINE);
    c.assert_refused(UNKNOWN);
}

#[test]
fn without_git_the_file_is_refused() {
    let c = Case::new();
    c.engine_at(ENGINE);
    let empty = c.w.path("empty");
    fs::create_dir(&empty).unwrap();
    let o = c.w.cmd(&c.r).env("PATH", &empty).arg("check").output();
    let o = o.unwrap();
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains(UNKNOWN), "{}", stderr(&o));
    assert!(!c.ran.exists());
}

/// A caller such as a Git hook sets these for its own repository.
#[test]
fn the_question_is_about_this_repository_whatever_the_environment_says() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.track(ENGINE);
    let other = c.w.path("other");
    fs::create_dir(&other).unwrap();
    c.w.git_init(&other);
    let mut cmd = c.w.cmd(&c.r);
    cmd.env("GIT_DIR", other.join(".git"))
        .env("GIT_WORK_TREE", &other)
        .env("GIT_INDEX_FILE", other.join("no-index"));
    let o = cmd.arg("check").output().unwrap();
    assert_eq!(code(&o), 2, "{}", stderr(&o));
    assert!(stderr(&o).contains(TRACKED), "{}", stderr(&o));
    assert!(!c.ran.exists());
}

#[test]
fn asking_git_starts_no_program_the_configuration_names() {
    let c = Case::new();
    c.engine_at(ENGINE);
    let started = c.w.path("monitor-started");
    let monitor = c.w.path("monitor");
    let body = format!("#!/bin/sh\ntouch '{}'\n", started.display());
    write_exec(&monitor, &body);
    let monitor = monitor.to_str().unwrap();
    c.w.git(&c.r, &["config", "core.fsmonitor", monitor]);
    // The control: Git does start it when it is not told otherwise.
    c.w.git(&c.r, &["status"]);
    assert!(started.exists(), "the control started nothing");
    fs::remove_file(&started).unwrap();
    c.assert_runs();
    assert!(!started.exists(), "the monitor was started");
}

#[test]
fn an_override_and_a_repository_without_the_file_are_not_asked_about() {
    let c = Case::new();
    c.engine_at(ENGINE);
    c.track(ENGINE);
    let over = c.w.path("over/spec-spine");
    write_exec(&over, &stub(PIN, "over"));
    let mut cmd = c.w.cmd(&c.r);
    let o = cmd.env("SPEC_SPINE_ENGINE", &over).arg("check").output();
    let o = o.unwrap();
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(!c.ran.exists());

    let c = Case::bare();
    c.w.store_engine(PIN, &stub(PIN, "store"));
    assert_eq!(code(&c.run(&["check"])), 0);
}
