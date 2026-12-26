#!/usr/bin/env bash
# Spec: specs/247-a-version-may-run-ahead-of-its-pin/spec.md
#
# test-candidate-view.sh: candidate-view.sh against repositories built here.
#
#   usage: scripts/test-candidate-view.sh <engine>
#
# The engine is a real one. Each fixture takes its version from the engine's
# own answer, so the cases do not go stale with a release, and the real
# repository's pin is never read. Runs on every triple in determinism.yml.
set -euo pipefail

[ $# -eq 1 ] || { echo "usage: $0 <engine>" >&2; exit 3; }
[ -x "$1" ] || { echo "$0: no engine at $1" >&2; exit 3; }
engine=$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")
view=$(cd "$(dirname "$0")" && pwd -P)/candidate-view.sh
answer=$("$engine" --version | tr -d '\r')
V=${answer#spec-spine }
IFS=. read -r major minor patch <<<"$V"
# Any three numbers do for the releases around it: the tags are the fixture's.
BEFORE="$major.$minor.$patch"
if [ "$patch" -gt 0 ]; then BEFORE="$major.$minor.$((patch - 1))"
elif [ "$minor" -gt 0 ]; then BEFORE="$major.$((minor - 1)).9"
else BEFORE="$((major - 1)).9.9"; fi
AHEAD="$major.$minor.$((patch + 1))"
OLDER="0.0.1"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
cases=0

g() { git -c user.name=fixture -c user.email=fixture@example.invalid -c commit.gpgsign=false -c tag.gpgsign=false -c core.hooksPath=/dev/null -c core.autocrlf=false "$@"; }

# A repository at version V whose derived trees were written at V's own pin and
# then set back to <pin>, which is the shape a release in flight has.
fixture() { # <pin>
  rm -rf "$work/repo"
  mkdir -p "$work/repo/specs/001-a" "$work/repo/.statecraft"
  cd "$work/repo"
  g init -q -b main .
  printf '[workspace.package]\nversion = "%s"\n' "$V" > Cargo.toml
  printf '[meta]\nrequired_version = "=%s"\n\n[layout]\nspecs_dir = "specs"\nderived_dir = ".statecraft/derived"\nstate_dir = ".statecraft/state"\n\n[index]\nextra_hashed_inputs = ["spec-spine.toml", ".statecraft/environment.json"]\n' "$V" > spec-spine.toml
  printf '{\n  "pins": {\n    "spec_spine": "%s",\n    "producer": { "version": "%s" }\n  }\n}\n' "$V" "$1" > .statecraft/environment.json
  printf '.statecraft/derived/**/build-meta.json\n' > .gitignore
  printf -- '---\nid: "001-a"\ntitle: "A"\nstatus: draft\ncreated: "2026-12-25"\nsummary: "Fixture"\n---\n# 001-a\n' > specs/001-a/spec.md
  "$engine" compile >/dev/null
  "$engine" index >/dev/null
  g add -A
  g commit -qm "at the version"
  TREE_AT_VERSION=$(g rev-parse 'HEAD^{tree}')
  if [ "$1" != "$V" ]; then
    sed "s/^required_version = .*/required_version = \"=$1\"/" spec-spine.toml > "$work/t" && cat "$work/t" > spec-spine.toml
    sed "s/\"spec_spine\": \"[^\"]*\"/\"spec_spine\": \"$1\"/" .statecraft/environment.json > "$work/t" && cat "$work/t" > .statecraft/environment.json
    # The engine that would record these two files at pin $1 is not here, and the
    # view does not judge that record: the pinned engine does, in its own job.
    # Any record other than the one at V stands in for it.
    inputs=.statecraft/derived/codebase-index/inputs.json
    sed -E 's/[0-9a-f]{64}/0000000000000000000000000000000000000000000000000000000000000000/' "$inputs" > "$work/t" && cat "$work/t" > "$inputs"
    g commit -qam "the pin is $1"
  fi
  g tag "v$OLDER"
  g tag "v$BEFORE"
  # Tags that must not count: this release's own, a prerelease, another form.
  g tag "v$V"
  g tag "v$V-rc.1"
  g tag "v0"
}

# Runs the view and checks its exit code, one phrase of what it says and, for a
# refusal, that it left the tree alone.
expect() { # <case> <exit> <phrase> <untouched|any> [engine]
  local name=$1 want=$2 phrase=$3 tree=$4 eng=${5:-$engine} before out rc=0
  cases=$((cases + 1))
  before=$(g status --porcelain --untracked-files=all; g diff)
  out=$(sh "$view" "$eng" 2>&1) || rc=$?
  if [ "$rc" -ne "$want" ]; then
    echo "FAIL $name: exit $rc, expected $want"; printf '%s\n' "$out"; failures=$((failures + 1)); return
  fi
  case "$out" in *"$phrase"*) ;; *)
    echo "FAIL $name: does not say '$phrase'"; printf '%s\n' "$out"; failures=$((failures + 1)); return ;;
  esac
  if [ "$tree" = untouched ] && [ "$(g status --porcelain --untracked-files=all; g diff)" != "$before" ]; then
    echo "FAIL $name: the tree changed"; g status --porcelain; failures=$((failures + 1)); return
  fi
  echo "ok   $name"
}

fixture "$V"
expect "a pin equal to the version is left alone" 0 "nothing to do" untouched
expect "a pin equal to the version does not ask the engine" 0 "nothing to do" untouched /nonexistent

fixture "$V"
printf '[layout]\nspecs_dir = "specs"\n' > spec-spine.toml && g commit -qam "no pin"
expect "no pin is left alone" 0 "no exact pin" untouched

fixture "$BEFORE"
if "$engine" check >/dev/null 2>&1; then
  echo "FAIL the fixture is one the engine already accepts, so the next case would prove nothing"
  failures=$((failures + 1))
fi
expect "one release behind is raised" 0 "judged as pinned to $V; the committed pin is $BEFORE" any
cases=$((cases + 1))
if "$engine" check >/dev/null 2>&1; then echo "ok   the engine then judges the tree"
else echo "FAIL the engine still refuses the raised tree"; failures=$((failures + 1)); fi
cases=$((cases + 1))
g add -A
if [ "$(g write-tree)" = "$TREE_AT_VERSION" ]; then echo "ok   the raised tree is the tree at the version, byte for byte"
else echo "FAIL the raised tree is not the tree at the version"; g diff --cached "$TREE_AT_VERSION" --stat; failures=$((failures + 1)); fi

fixture "$AHEAD"
g tag "v$AHEAD"
expect "a pin ahead of the version refuses" 2 "is not the release immediately before" untouched

fixture "$OLDER"
expect "a pin two releases behind refuses" 2 "that is $BEFORE" untouched

fixture "$BEFORE"
g tag -d "v$BEFORE" >/dev/null
expect "a pin that is not a release refuses" 2 "that is $OLDER" untouched
g tag -l | while read -r t; do g tag -d "$t" >/dev/null; done
expect "a checkout without tags refuses" 2 "that is unknown" untouched

fixture "$BEFORE"
printf '#!/bin/sh\necho "spec-spine %s"\n' "$BEFORE" > "$work/other-engine" && chmod +x "$work/other-engine"
expect "an engine of another version refuses" 2 "the engine answers 'spec-spine $BEFORE'" untouched "$work/other-engine"
printf '#!/bin/sh\nexit 1\n' > "$work/broken-engine" && chmod +x "$work/broken-engine"
expect "an engine that does not answer refuses" 2 "does not answer --version" untouched "$work/broken-engine"

fixture "$BEFORE"
echo "# edited" >> Cargo.toml
expect "a tracked file with an edit refuses" 2 "not committed" untouched
g checkout -q -- Cargo.toml
echo x > stray
expect "an untracked file refuses" 2 "not committed" untouched

fixture "$BEFORE"
printf '\nMore prose.\n' >> specs/001-a/spec.md && g commit -qam "a stale shard"
expect "a stale committed shard refuses" 1 "by-spec/001-a.json" any

fixture "$BEFORE"
mkdir specs/002-b && sed 's/001-a/002-b/g' specs/001-a/spec.md > specs/002-b/spec.md
g add -A && g commit -qm "a missing shard"
expect "a file the engine adds refuses" 1 "by-spec/002-b.json" any

fixture "$BEFORE"
sed "s/\"spec_spine\": \"[^\"]*\"/\"spec_spine\": \"$OLDER\"/" .statecraft/environment.json > "$work/t" && cat "$work/t" > .statecraft/environment.json
g commit -qam "an environment record that names another release"
expect "an environment record that disagrees with the pin refuses" 2 "does not record the pin" untouched
g rm -q .statecraft/environment.json && g commit -qm "no environment record"
expect "a missing environment record refuses" 2 "does not record the pin" untouched

fixture "$BEFORE"
sed 's/^id: .*/id: "009-other"/' specs/001-a/spec.md > "$work/t" && cat "$work/t" > specs/001-a/spec.md
g commit -qam "a spec the engine does not accept"
expect "a tree the engine cannot compile refuses" 1 "the engine cannot compile this tree" any
printf '#!/bin/sh\ncase "$1" in --version) echo "spec-spine %s" ;; index) exit 4 ;; esac\n' "$V" > "$work/no-index" && chmod +x "$work/no-index"
fixture "$BEFORE"
expect "an engine that cannot index refuses" 1 "the engine cannot index this tree (exit 4)" any "$work/no-index"

fixture "$BEFORE"
sed 's/^version = .*/version = "99.0.0-rc.1"/' Cargo.toml > "$work/t" && cat "$work/t" > Cargo.toml && g commit -qam "a prerelease"
expect "a version that is not X.Y.Z refuses" 2 "is not X.Y.Z" untouched

cd /
echo "$((cases - failures)) of $cases cases passed"
[ "$failures" -eq 0 ]
