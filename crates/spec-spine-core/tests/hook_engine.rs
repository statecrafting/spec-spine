// Spec: specs/252-this-repositorys-hooks-run-the-pinned-engine/spec.md
//! The engine this repository's hooks run. Every engine here is a stand-in
//! script that appends its name to a log when it is started, so "was not run" is
//! read from the log and not from the answer.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PIN: &str = "0.34.0";
const OWN: &str = "target/release/spec-spine";
const LOCAL: &str = ".bin/spec-spine";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

struct Repo {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    path_dir: PathBuf,
    log: PathBuf,
}

impl Repo {
    fn new(pin: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let r = Repo {
            root: base.join("repo"),
            path_dir: base.join("path-bin"),
            log: base.join("started.log"),
            _tmp: tmp,
        };
        fs::create_dir_all(r.root.join("specs")).unwrap();
        fs::create_dir_all(&r.path_dir).unwrap();
        fs::write(&r.log, "").unwrap();
        let config = format!("[other]\nrequired_version = \"=9.9.9\"\n[meta]\n{pin}\n");
        fs::write(r.root.join("spec-spine.toml"), config).unwrap();
        r.git(&["init", "-q", "-b", "work"]);
        for (k, v) in [
            ("user.name", "t"),
            ("user.email", "t@example.invalid"),
            ("commit.gpgsign", "false"),
        ] {
            r.git(&["config", k, v]);
        }
        r
    }

    fn pinned() -> Self {
        Self::new(&format!("required_version = \"={PIN}\""))
    }

    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.current_dir(&self.root)
            .env("PATH", format!("{}:/usr/bin:/bin", self.path_dir.display()))
            .env("CLAUDE_PROJECT_DIR", &self.root);
        for v in [
            "SPEC_SPINE_BIN",
            "GIT_DIR",
            "GIT_INDEX_FILE",
            "GIT_WORK_TREE",
        ] {
            c.env_remove(v);
        }
        c
    }

    fn git(&self, args: &[&str]) {
        let out = self.command("git").args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", text(&out));
    }

    /// A stand-in engine that reports `version` and answers every read with a
    /// fresh tree.
    fn engine(&self, at: &Path, version: &str) {
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(
            at,
            format!(
                "#!/bin/sh\necho '{version}' >> '{}'\ncase \"$*\" in\n  \
                 *--version*) echo 'spec-spine {version}' ;;\n  *config*) exit 3 ;;\n  \
                 *) printf 'spec-registry: fresh\\ncodebase-index: fresh\\n' ;;\nesac\n",
                self.log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn own(&self, version: &str) {
        self.engine(&self.root.join(OWN), version);
    }

    fn local(&self, version: &str) {
        self.engine(&self.root.join(LOCAL), version);
    }

    fn on_path(&self, version: &str) {
        self.engine(&self.path_dir.join("spec-spine"), version);
    }

    fn track(&self, path: &str) {
        self.git(&["add", "-f", "--", path]);
    }

    fn started(&self, version: &str) -> bool {
        fs::read_to_string(&self.log)
            .unwrap()
            .lines()
            .any(|l| l == version)
    }

    /// Exit code, the path chosen, and what was said about the others.
    fn choose(&self) -> (i32, String, String) {
        let out = self
            .command("sh")
            .arg(repo_root().join(".githooks/pinned-engine.sh"))
            .arg(&self.root)
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stdout)
                .unwrap()
                .trim_end()
                .to_string(),
            String::from_utf8(out.stderr).unwrap(),
        )
    }

    fn assert_chosen(&self, rel: &str) -> String {
        let (code, path, said) = self.choose();
        assert_eq!(code, 0, "{said}");
        assert_eq!(path, self.root.join(rel).display().to_string(), "{said}");
        said
    }

    /// The real `PreToolUse` hook, asked about opening a pull request.
    fn pr_gate(&self) -> (i32, String) {
        self.hook(
            "PreToolUse",
            serde_json::json!({ "command": "gh pr create --title t --body b" }),
        )
    }

    /// One real session hook, run in this repository.
    fn hook(&self, event: &str, input: serde_json::Value) -> (i32, String) {
        use std::io::Write;
        let settings = fs::read_to_string(repo_root().join(".claude/settings.json")).unwrap();
        let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
        let body = settings["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .to_string();
        self.install_hooks();
        let mut child = self
            .command("sh")
            .args(["-c", &body])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let ask = serde_json::json!({
            "tool_input": input,
            "cwd": self.root,
        });
        child
            .stdin
            .take()
            .unwrap()
            .write_all(ask.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.code().unwrap(), text(&out))
    }

    fn commit(&self) -> (bool, String) {
        self.git(&["config", "core.hooksPath", ".githooks"]);
        self.install_hooks();
        fs::write(self.root.join("specs/note.md"), "x\n").unwrap();
        self.git(&["add", "specs/note.md"]);
        let out = self
            .command("git")
            .args(["commit", "-q", "-m", "c"])
            .output()
            .unwrap();
        (out.status.success(), text(&out))
    }

    fn install_hooks(&self) {
        let to = self.root.join(".githooks");
        fs::create_dir_all(&to).unwrap();
        for f in ["pinned-engine.sh", "pre-commit"] {
            fs::copy(repo_root().join(".githooks").join(f), to.join(f)).unwrap();
        }
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn the_first_engine_that_reports_the_pin_is_chosen_and_the_others_are_named() {
    let r = Repo::pinned();
    r.own("0.35.0");
    r.local(PIN);
    r.on_path("0.32.0");
    let said = r.assert_chosen(LOCAL);
    assert!(
        said.contains("target/release/spec-spine: it reports 0.35.0"),
        "{said}"
    );
    assert!(said.contains("pins 0.34.0"), "{said}");
    assert!(!r.started("0.32.0"), "nothing after the choice is asked");
}

#[test]
fn the_repositorys_own_build_comes_first_when_it_reports_the_pin() {
    let r = Repo::pinned();
    r.own(PIN);
    r.local(PIN);
    assert_eq!(r.assert_chosen(OWN), "");
}

#[test]
fn path_is_used_when_it_holds_the_pinned_release() {
    let r = Repo::pinned();
    r.on_path(PIN);
    let (code, path, said) = r.choose();
    assert_eq!(
        (code, path),
        (0, r.path_dir.join("spec-spine").display().to_string()),
        "{said}"
    );
}

#[test]
fn with_no_match_the_first_engine_is_returned_to_refuse_the_pin_itself() {
    let r = Repo::pinned();
    r.local("0.33.0");
    r.on_path("0.32.0");
    let said = r.assert_chosen(LOCAL);
    assert!(said.contains("no engine reports 0.34.0"), "{said}");
}

#[test]
fn a_tracked_engine_is_passed_over_and_never_started() {
    for rel in [OWN, LOCAL] {
        let r = Repo::pinned();
        r.engine(&r.root.join(rel), "tracked");
        r.track(rel);
        r.on_path(PIN);
        let (code, path, said) = r.choose();
        assert_eq!(code, 0, "{said}");
        assert!(path.ends_with("path-bin/spec-spine"), "{path}");
        assert!(said.contains("Git tracks it"), "{said}");
        assert!(!r.started("tracked"), "{rel} was started");
    }
}

#[test]
fn only_tracked_engines_is_its_own_answer() {
    let r = Repo::pinned();
    r.local("tracked");
    r.track(LOCAL);
    let (code, path, said) = r.choose();
    assert_eq!((code, path.as_str()), (3, ""), "{said}");
    assert!(!r.started("tracked"));
}

#[test]
fn an_index_entry_under_another_spelling_counts() {
    for name in [
        ".BIN/Spec-Spine",
        ".bin/\u{17f}pec-spine",
        ".b\u{200d}in/spec-spine",
    ] {
        let r = Repo::pinned();
        r.local("tracked");
        // Written to the index directly: a case-sensitive file system has no such file.
        let blob = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
        r.git(&["hash-object", "-w", "-t", "blob", "/dev/null"]);
        let entry = format!("100755,{blob},{name}");
        r.git(&["update-index", "--add", "--cacheinfo", &entry]);
        let (code, _, said) = r.choose();
        assert_eq!(code, 3, "{name:?}: {said}");
        assert!(!r.started("tracked"));
    }
}

#[test]
fn links_are_followed_to_what_git_tracks() {
    // A tracked link on the way.
    let r = Repo::pinned();
    r.engine(&r.root.join("elsewhere/spec-spine"), "tracked");
    std::os::unix::fs::symlink("elsewhere", r.root.join(".bin")).unwrap();
    r.track(".bin");
    assert_eq!(r.choose().0, 3);
    // An untracked link to a tracked file.
    let r = Repo::pinned();
    r.engine(&r.root.join("tools/engine"), "tracked");
    r.track("tools/engine");
    fs::create_dir_all(r.root.join(".bin")).unwrap();
    std::os::unix::fs::symlink("../tools/engine", r.root.join(LOCAL)).unwrap();
    assert_eq!(r.choose().0, 3);
    assert!(!r.started("tracked"));
    // An untracked link out of the repository is an install like any other.
    let r = Repo::pinned();
    r.engine(&r.path_dir.join("other-name"), PIN);
    fs::create_dir_all(r.root.join(".bin")).unwrap();
    std::os::unix::fs::symlink(r.path_dir.join("other-name"), r.root.join(LOCAL)).unwrap();
    r.assert_chosen(LOCAL);
}

#[test]
fn a_tracked_neighbour_does_not_make_the_engine_tracked() {
    let r = Repo::pinned();
    r.local(PIN);
    fs::write(r.root.join(".bin/README"), "x\n").unwrap();
    r.track(".bin/README");
    r.assert_chosen(LOCAL);
}

#[test]
fn outside_a_work_tree_an_engine_in_the_repository_is_not_run() {
    let r = Repo::pinned();
    r.local("tracked");
    fs::remove_dir_all(r.root.join(".git")).unwrap();
    assert_eq!(r.choose().0, 3);
    assert!(!r.started("tracked"));
}

#[test]
fn without_an_exact_pin_the_script_does_not_choose() {
    for pin in [
        "",
        "required_version = \">=0.18.0\"",
        "# required_version = \"=0.34.0\"",
    ] {
        let r = Repo::new(pin);
        r.local(PIN);
        let (code, path, _) = r.choose();
        assert_eq!((code, path.as_str()), (5, ""), "{pin}");
        assert!(!r.started(PIN));
    }
}

#[test]
fn nothing_found_is_said_as_that() {
    assert_eq!(Repo::pinned().choose().0, 1);
}

#[test]
fn the_pr_gate_judges_with_the_pinned_engine() {
    let r = Repo::pinned();
    r.local(PIN);
    r.on_path("0.32.0");
    let (code, out) = r.pr_gate();
    assert_eq!(code, 0, "{out}");
    assert!(r.started(PIN) && !r.started("0.32.0"), "{out}");
}

#[test]
fn both_gates_refuse_when_the_only_engine_is_tracked() {
    let r = Repo::pinned();
    r.local("tracked");
    r.track(LOCAL);
    let (code, out) = r.pr_gate();
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("Nothing was judged"), "{out}");
    let (committed, out) = r.commit();
    assert!(!committed, "{out}");
    assert!(out.contains("nothing was judged"), "{out}");
    assert!(!r.started("tracked"));
}

/// The hooks that only advise say why they read nothing, and do not call the
/// engine absent.
#[test]
fn the_advisory_hooks_say_that_the_engine_is_tracked() {
    for event in ["SessionStart", "PostToolUse", "Stop"] {
        let r = Repo::pinned();
        r.local("tracked");
        r.track(LOCAL);
        let spec = r.root.join("specs/001-a/spec.md");
        fs::create_dir_all(spec.parent().unwrap()).unwrap();
        fs::write(&spec, "x\n").unwrap();
        let (code, out) = r.hook(event, serde_json::json!({ "file_path": spec }));
        assert_eq!(code, 0, "{event}: {out}");
        assert!(
            out.contains("no engine that may run was found: Git tracks"),
            "{event}: {out}"
        );
        assert!(!out.contains("absent"), "{event}: {out}");
        assert!(!r.started("tracked"), "{event}");
    }
}

#[test]
fn a_commit_is_judged_by_the_pinned_engine() {
    let r = Repo::pinned();
    r.local(PIN);
    r.on_path("0.32.0");
    let (committed, out) = r.commit();
    assert!(committed, "{out}");
    assert!(r.started(PIN) && !r.started("0.32.0"), "{out}");
}

/// The commit hook runs under `set -e`, where the script's "I do not choose"
/// must not end the lookup.
#[test]
fn without_an_exact_pin_a_commit_is_judged_in_the_old_order() {
    let r = Repo::new("");
    r.local("local");
    r.on_path("on-path");
    let (committed, out) = r.commit();
    assert!(committed, "{out}");
    assert!(r.started("on-path") && !r.started("local"), "{out}");
}

#[test]
fn every_session_hook_asks_the_same_script() {
    let settings = fs::read_to_string(repo_root().join(".claude/settings.json")).unwrap();
    assert_eq!(settings.matches("spec_spine_bin() {").count(), 4);
    assert_eq!(
        settings
            .matches("; then pe=0; sh \\\"${CLAUDE_PROJECT_DIR:-.}/.githooks/pinned-engine.sh\\\"")
            .count(),
        4
    );
}
