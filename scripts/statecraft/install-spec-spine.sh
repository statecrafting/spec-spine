#!/bin/sh
# Rendered by Statecraft from profile github-actions-rust revision 49.
# A managed file: `statecraft doctor` names an edit to it. Installs the exact
# spec-spine release this repository pins into .bin, and refuses a
# range or an absent pin rather than resolving one.
set -eu

# The family exit contract (revision 7): 0 ok, 2 refused (no exact pin, a
# precondition the operator supplies), 4 failed (the install or its version
# read broke). Every deliberate non-zero exit goes through `leave`; a command
# `set -e` stops on is reported as 4 by the EXIT trap, whatever its own code.
scratch=
temporary=
cleanup() {
  if [ -n "$temporary" ]; then rm -f "$temporary"; fi
  if [ -n "$scratch" ]; then rm -rf "$scratch"; fi
}
leave() {
  cleanup
  trap - EXIT
  exit "$1"
}
trap 'rc=$?; cleanup; if [ "$rc" -ne 0 ]; then echo "install-spec-spine.sh: a command failed (exit $rc); reported as failed (4)" >&2; exit 4; fi' EXIT

# Read the supported explicit table and plain value, with table/value comments
# and either newline convention. A canonical identity is checked as a whole.
if ! pin=$(awk '
  { sub(/\r$/, ""); line = $0 }
  /^[[:space:]]*\[/ {
    sub(/#.*/, "", line); gsub(/[[:space:]]/, "", line)
    meta = line == "[meta]"; next
  }
  meta && /^[[:space:]]*required_version[[:space:]]*=/ {
    if (++seen != 1) exit 2
    sub(/^[[:space:]]*required_version[[:space:]]*=[[:space:]]*/, "", line)
    if (line !~ /^"=[0-9.]+"[[:space:]]*(#.*)?$/) exit 2
    sub(/^"/, "", line); sub(/".*$/, "", line)
    if (line !~ /^=(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/) exit 2
    pin = line
  }
  END { if (seen != 1 || pin == "") exit 2; print pin }
' spec-spine.toml 2>/dev/null); then
  echo "install-spec-spine.sh: [meta].required_version needs one canonical exact pin (=X.Y.Z) in a plain double-quoted value" >&2
  leave 2
fi
version="${pin#=}"

bin=.bin/spec-spine
# Revision 49: an engine the tree under judgement carries would judge it. A
# tracked path, or a link in place of the directory or the file, is refused
# before anything there is run.
if [ -n "$(git ls-files -- .bin 2>/dev/null)" ]; then
  echo "install-spec-spine.sh: git tracks a path under .bin; the engine is installed there and is never the repository's own" >&2
  leave 1
fi
if [ -L .bin ] || [ -L "$bin" ]; then
  echo "install-spec-spine.sh: .bin or $bin is a symbolic link" >&2
  leave 1
fi
# Revision 49: the toolchain file of the tree under judgement may name a
# released toolchain and nothing else. rustup runs whatever a `path` names as
# cargo, so a file this reader does not know whole is refused, as is the
# legacy file, which can hold a bare path. $1 is the tree. No file is fine.
released_toolchain() {
  if [ -e "$1/rust-toolchain" ] || [ -L "$1/rust-toolchain" ]; then
    echo "install-spec-spine.sh: rust-toolchain is not read by this gate; state a released toolchain in rust-toolchain.toml" >&2
    return 1
  fi
  if [ ! -e "$1/rust-toolchain.toml" ] && [ ! -L "$1/rust-toolchain.toml" ]; then return 0; fi
  if [ -f "$1/rust-toolchain.toml" ] && [ ! -L "$1/rust-toolchain.toml" ] && awk '
    function bad() { rejected = 1; exit 1 }
    { l = $0; sub(/\r$/, "", l); sub(/^[ \t]+/, "", l); sub(/[ \t]*(#[^"]*)?$/, "", l) }
    l == "" { next }
    list { if (l !~ /^("[A-Za-z0-9_.-]+"[ \t]*,?[ \t]*)*\]?$/) bad(); if (l ~ /\]$/) list = 0; next }
    l == "[toolchain]" { if (table++) bad(); next }
    !table { bad() }
    l ~ /^profile[ \t]*=[ \t]*"(minimal|default|complete)"$/ { next }
    l ~ /^(components|targets)[ \t]*=[ \t]*\[[ \t]*("[A-Za-z0-9_.-]+"[ \t]*,?[ \t]*)*\]?$/ { if (l !~ /\]$/) list = 1; next }
    l ~ /^channel[ \t]*=[ \t]*"[^"]*"$/ {
      sub(/^[^"]*"/, "", l); sub(/"$/, "", l)
      if (l !~ /^(stable|beta|nightly|[0-9]+\.[0-9]+(\.[0-9]+)?)(-[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9])?$/) bad()
      channel++; next
    }
    { bad() }
    END { exit (rejected || list || table != 1 || channel != 1) ? 1 : 0 }
  ' "$1/rust-toolchain.toml"; then
    return 0
  fi
  echo "install-spec-spine.sh: rust-toolchain.toml must be a regular file whose [toolchain] table names one released channel, with components, targets and profile at most; a path or any other key is refused" >&2
  return 1
}
released_toolchain . || leave 1
if [ -x "$bin" ] && [ "$("$bin" --version 2>/dev/null)" = "spec-spine $version" ]; then
  echo "spec-spine $version is already installed at $bin"
  exit 0
fi
if ! scratch=$(mktemp -d "${TMPDIR:-/tmp}/statecraft-spec-spine.XXXXXX"); then
  echo "install-spec-spine.sh: could not create a scratch installation root" >&2
  leave 4
fi
# Revision 49: on a runner, the released binary, admitted only by its build
# provenance: built by spec-spine's release workflow at this version's own tag,
# from a commit on spec-spine's main. A tag can be moved to any commit; main
# takes only what its gate admitted. A binary that does not verify is refused. Where the release has none for this
# machine, or it cannot be fetched, cargo builds it.
engine=
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) triple=x86_64-unknown-linux-gnu ;;
  Linux-aarch64 | Linux-arm64) triple=aarch64-unknown-linux-gnu ;;
  *) triple= ;;
esac
if [ "${GITHUB_ACTIONS:-}" = true ] && [ -n "$triple" ] && [ -n "${GH_TOKEN:-}" ] && command -v gh > /dev/null 2>&1; then
  source=statecrafting/spec-spine
  asset="spec-spine-v$version-$triple.tar.gz"
  if (cd "$scratch" && gh release download "v$version" --repo "$source" --pattern "$asset"); then
    if ! built=$(cd "$scratch" && gh attestation verify "$asset" --repo "$source" --signer-workflow "$source/.github/workflows/release.yml" --source-ref "refs/tags/v$version" --format json --jq '.[0].verificationResult.signature.certificate.sourceRepositoryDigest'); then
      echo "install-spec-spine.sh: $asset has no build provenance for v$version; it is not used" >&2
      leave 4
    fi
    case "$built" in
      "" | *[!0-9a-f]*) on_main= ;;
      *) on_main=$(gh api "repos/$source/compare/main...$built" --jq .status) || on_main= ;;
    esac
    case "$on_main" in
      identical | behind) ;;
      *)
        echo "install-spec-spine.sh: $asset was built from '$built', which is not shown to be on $source's main; it is not used" >&2
        leave 4 ;;
    esac
    if ! mkdir -p "$scratch/bin" || ! tar -xzf "$scratch/$asset" -C "$scratch/bin" ./spec-spine; then
      echo "install-spec-spine.sh: could not unpack $asset" >&2
      leave 4
    fi
    engine=released
  fi
fi
if [ -z "$engine" ]; then
  if ! command -v cargo > /dev/null 2>&1; then
    echo "install-spec-spine.sh: cargo is not on PATH, so spec-spine $version cannot be installed" >&2
    leave 2
  fi
  # cargo runs in a directory of its own, with a copy of the toolchain file just
  # judged and nothing else of the tree.
  if ! mkdir "$scratch/at" || { [ -f rust-toolchain.toml ] && ! cp rust-toolchain.toml "$scratch/at/"; }; then
    echo "install-spec-spine.sh: could not prepare the installation directory" >&2
    leave 4
  fi
  if ! (cd "$scratch/at" && cargo install spec-spine-cli --version "=$version" --locked --root "$scratch"); then
    echo "install-spec-spine.sh: cargo install of spec-spine $version failed" >&2
    leave 4
  fi
fi
if ! mkdir -p .bin; then
  echo "install-spec-spine.sh: could not create .bin" >&2
  leave 4
fi
temporary=".bin/.spec-spine.$$"
if ! cp "$scratch/bin/spec-spine" "$temporary" || ! chmod 755 "$temporary" || ! mv -f "$temporary" "$bin"; then
  echo "install-spec-spine.sh: could not install spec-spine $version at $bin" >&2
  leave 4
fi
temporary=
rm -rf "$scratch"
scratch=
if [ "$("$bin" --version 2>/dev/null)" != "spec-spine $version" ]; then
  echo "install-spec-spine.sh: the installed $bin does not report the exact requested version" >&2
  leave 4
fi
