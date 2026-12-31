// Spec: specs/257-the-installer-checks-the-version/spec.md
//! Spec 257: `install.sh` installs a binary only when it reports the version
//! that was asked for. The network is a `curl` stub that serves one archive
//! with a matching checksum, whatever its binary answers.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn script(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Runs the installer for `asked`, served an archive whose `spec-spine` is the
/// shell script `binary`. `latest` resolves to `v9.9.9`.
fn install(dir: &Path, asked: &str, binary: &str) -> Output {
    for sub in ["stubs", "bin", "tmp", "work"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    script(
        &dir.join("work/spec-spine"),
        &format!("#!/bin/sh\n{binary}\n"),
    );
    script(
        &dir.join("stubs/curl"),
        r#"#!/bin/sh
url=""; out=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift ;;
    https://*) url="$1" ;;
  esac
  shift
done
case "$url" in
  */releases/latest) echo '{"tag_name": "v9.9.9"}' > "$out" ;;
  *.tar.gz)
    tar -C "$T/work" -czf "$out" spec-spine
    cp "$out" "$T/served.tar.gz" ;;
  *.sha256)
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$T/served.tar.gz" > "$out"
    else shasum -a 256 "$T/served.tar.gz" > "$out"; fi ;;
  *) exit 22 ;;
esac
"#,
    );
    let installer = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    Command::new("/bin/sh")
        .arg(installer)
        .current_dir(dir)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", dir.join("stubs").display()),
        )
        .env("T", dir)
        .env("TMPDIR", dir.join("tmp"))
        .env("SPEC_SPINE_VERSION", asked)
        .env("SPEC_SPINE_BIN_DIR", dir.join("bin"))
        .env("SPEC_SPINE_SKIP_ATTESTATION", "1")
        .env_remove("SPEC_SPINE_REQUIRE_ATTESTATION")
        .output()
        .unwrap()
}

/// The refusal: exit 1 after the checksum passed, naming both versions, with
/// nothing left behind in the temporary directory.
fn assert_refused(dir: &Path, out: &Output, reported: &str) {
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("checksum verified"), "{err}");
    let want = format!("reports '{reported}', not 'spec-spine 9.9.9'; nothing was installed");
    assert!(err.contains(&want), "{err}");
    assert_eq!(fs::read_dir(dir.join("tmp")).unwrap().count(), 0, "{err}");
}

#[test]
fn the_version_asked_for_is_installed() {
    for asked in ["v9.9.9", "latest"] {
        let tmp = tempfile::tempdir().unwrap();
        let out = install(tmp.path(), asked, "echo 'spec-spine 9.9.9'");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{asked}: {err}");
        assert!(tmp.path().join("bin/spec-spine").is_file(), "{asked}");
    }
}

#[test]
fn a_binary_of_another_version_is_refused() {
    // The last two only begin with, or contain, the version asked for.
    for reported in [
        "spec-spine 9.9.8",
        "spec-spine 9.9.90",
        "other spec-spine 9.9.9",
    ] {
        for asked in ["v9.9.9", "latest"] {
            let tmp = tempfile::tempdir().unwrap();
            let out = install(tmp.path(), asked, &format!("echo '{reported}'"));
            assert_refused(tmp.path(), &out, reported);
            assert!(!tmp.path().join("bin/spec-spine").exists(), "{asked}");
        }
    }
}

#[test]
fn a_binary_that_gives_no_version_is_refused() {
    // Silent, and one that prints the right answer but fails.
    for binary in ["exit 0", "echo 'spec-spine 9.9.9'; exit 1"] {
        let tmp = tempfile::tempdir().unwrap();
        let out = install(tmp.path(), "v9.9.9", binary);
        assert_refused(tmp.path(), &out, "no version");
        assert!(!tmp.path().join("bin/spec-spine").exists(), "{binary}");
    }
}

#[test]
fn an_earlier_installation_is_left_as_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let installed = tmp.path().join("bin/spec-spine");
    fs::create_dir(tmp.path().join("bin")).unwrap();
    fs::write(&installed, "earlier").unwrap();
    let out = install(tmp.path(), "v9.9.9", "echo 'spec-spine 9.9.8'");
    assert_refused(tmp.path(), &out, "spec-spine 9.9.8");
    assert_eq!(fs::read_to_string(&installed).unwrap(), "earlier");
}
