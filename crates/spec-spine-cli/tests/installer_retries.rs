// Spec: specs/006-distribution/spec.md
//! Spec 006 D-1: `install.sh` tries a failed download again, gives up with
//! exit 1 and nothing installed, and the documented command runs nothing when
//! the script itself cannot be fetched. The network is a `curl` stub and the
//! pauses are a `sleep` stub that records them.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn script(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A directory with the stubs. The `curl` stub fails its first `FAILS` calls
/// for a URL ending in `FAIL_SUFFIX`, then serves a fixture release.
fn setup() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    for sub in ["stubs", "bin", "tmp", "work"] {
        fs::create_dir(d.join(sub)).unwrap();
    }
    script(
        &d.join("stubs/sleep"),
        "#!/bin/sh\necho \"$1\" >> \"$T/sleeps\"\n",
    );
    script(
        &d.join("stubs/curl"),
        r#"#!/bin/sh
url=""; out=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift ;;
    https://*) url="$1" ;;
  esac
  shift
done
echo "$url" >> "$T/urls"
case "$url" in
  *"$FAIL_SUFFIX")
    n=$(grep -cxF "$url" "$T/urls")
    if [ "$n" -le "$FAILS" ]; then
      echo "curl: (22) The requested URL returned error: 503" >&2
      exit 22
    fi ;;
esac
case "$url" in
  */releases/latest) echo '{"tag_name": "v9.9.9"}' > "$out" ;;
  */install.sh) cp "$INSTALLER" "$out" ;;
  *.tar.gz)
    printf '#!/bin/sh\necho "spec-spine 9.9.9"\n' > "$T/work/spec-spine"
    chmod +x "$T/work/spec-spine"
    tar -C "$T/work" -czf "$out" spec-spine
    cp "$out" "$T/served.tar.gz" ;;
  *.sha256)
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$T/served.tar.gz" > "$out"
    else shasum -a 256 "$T/served.tar.gz" > "$out"; fi ;;
  *) exit 22 ;;
esac
"#,
    );
    tmp
}

fn run(d: &Path, sh_args: &[&str], version: &str, fail_suffix: &str, fails: u32) -> Output {
    Command::new("/bin/sh")
        .args(sh_args)
        .current_dir(d)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", d.join("stubs").display()),
        )
        .env("T", d)
        .env("TMPDIR", d.join("tmp"))
        .env("INSTALLER", root().join("install.sh"))
        .env("FAIL_SUFFIX", fail_suffix)
        .env("FAILS", fails.to_string())
        .env("SPEC_SPINE_VERSION", version)
        .env("SPEC_SPINE_BIN_DIR", d.join("bin"))
        .env("SPEC_SPINE_SKIP_ATTESTATION", "1")
        .env_remove("SPEC_SPINE_REQUIRE_ATTESTATION")
        .output()
        .unwrap()
}

fn sleeps(d: &Path) -> String {
    fs::read_to_string(d.join("sleeps"))
        .unwrap_or_default()
        .replace('\n', " ")
}

const DOWNLOADS: [&str; 3] = ["/releases/latest", ".tar.gz", ".sha256"];

#[test]
fn each_download_survives_three_failures() {
    let installer = root().join("install.sh");
    for suffix in DOWNLOADS {
        let tmp = setup();
        let d = tmp.path();
        let out = run(d, &[installer.to_str().unwrap()], "latest", suffix, 3);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{suffix}: {err}");
        assert!(d.join("bin/spec-spine").is_file(), "{suffix}: {err}");
        assert_eq!(sleeps(d), "2 4 8 ", "{suffix}: {err}");
    }
}

#[test]
fn each_download_gives_up_after_four_attempts_and_installs_nothing() {
    let installer = root().join("install.sh");
    for suffix in DOWNLOADS {
        let tmp = setup();
        let d = tmp.path();
        let out = run(d, &[installer.to_str().unwrap()], "latest", suffix, 99);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{suffix}: {err}");
        assert!(!d.join("bin/spec-spine").exists(), "{suffix}: {err}");
        let tried = fs::read_to_string(d.join("urls")).unwrap();
        let tried = tried.lines().filter(|u| u.ends_with(suffix)).count();
        assert_eq!(tried, 4, "{suffix}: {err}");
        assert_eq!(fs::read_dir(d.join("tmp")).unwrap().count(), 0, "{suffix}");
    }
}

/// The command as `file` documents it, with a tag filled in.
fn documented(file: &str) -> String {
    let text = fs::read_to_string(root().join(file)).unwrap();
    let start = text.find("V=vX.Y.Z").expect(file);
    let end = start
        + text[start..]
            .find("sh spec-spine-install.sh\n")
            .expect(file);
    let command = format!("{}sh spec-spine-install.sh\n", &text[start..end]);
    command.replace("\n# ", "\n").replace("vX.Y.Z", "v9.9.9")
}

#[test]
fn the_documented_command_stops_when_the_script_cannot_be_fetched() {
    for file in ["README.md", "docs/adoption-guide.md", "npm/README.md"] {
        let command = documented(file);
        assert!(command.contains("--retry 5"), "{file}: {command}");

        let tmp = setup();
        let d = tmp.path();
        let out = run(d, &["-c", &command], "", "/install.sh", 99);
        assert_eq!(out.status.code(), Some(22), "{file}");
        assert!(!d.join("bin/spec-spine").exists(), "{file}");
        let urls = fs::read_to_string(d.join("urls")).unwrap();
        assert_eq!(urls.lines().count(), 1, "{file}: {urls}");
        assert!(urls.contains("/v9.9.9/install.sh"), "{file}: {urls}");

        let tmp = setup();
        let d = tmp.path();
        let out = run(d, &["-c", &command], "", "/install.sh", 0);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{file}: {err}");
        assert!(d.join("bin/spec-spine").is_file(), "{file}: {err}");
    }
}
