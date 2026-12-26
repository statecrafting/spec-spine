#!/bin/sh
# Spec: specs/247-a-version-may-run-ahead-of-its-pin/spec.md
#
# candidate-view.sh: let the engine built from this tree judge it while one
# release is in flight.
#
#   usage: scripts/candidate-view.sh <engine>     (in a disposable checkout)
#
# The committed pin may name the release immediately before the package version.
# The engine built from the tree then refuses the tree, because it is not the
# engine the pin names. This raises the pin to the package version in the
# checkout it runs in, and nowhere else: it commits and pushes nothing. The
# pinned, released engine still judges the committed tree, in another job.
#
# MERGED ONLY BY THE OWNER, like a workflow file (spec 247 3.5): it decides what
# the candidate-engine jobs look at.
#
# It does nothing when there is no exact pin or the pin equals the version. The
# engine's own pin check then stands as it is.
#
# Exit: 0 the tree can be judged (raised, or nothing to do)
#       1 the tree cannot be judged with the pin raised: the engine fails on it,
#         or changes a file beyond the three it may change. The checkout is left
#         as the engine left it
#       2 refused: the pin, its record, the version, the engine or the tree is
#         not one this accepts; nothing was changed
#       3 usage
set -eu

PROG=candidate-view.sh
refuse() { printf '%s: refused: %s\n' "$PROG" "$*" >&2; exit 2; }

[ $# -eq 1 ] || { printf 'usage: %s <engine>\n' "$PROG" >&2; exit 3; }
engine=$1

ENVIRONMENT=.statecraft/environment.json
CONFIG=spec-spine.toml
INPUTS=.statecraft/derived/codebase-index/inputs.json

pin=$(sed -n 's/^required_version = "=\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)"$/\1/p' "$CONFIG")
if [ -z "$pin" ]; then
  printf '%s: no exact pin; nothing to do\n' "$PROG"
  exit 0
fi
[ "$(printf '%s\n' "$pin" | wc -l | tr -d ' ')" = 1 ] || refuse "$CONFIG states more than one pin"
[ -f Cargo.toml ] || refuse "no Cargo.toml to read the package version from"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
if [ "$version" = "$pin" ]; then
  printf '%s: the pin equals the package version (%s); nothing to do\n' "$PROG" "$pin"
  exit 0
fi
printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' \
  || refuse "the package version '$version' is not X.Y.Z, and the pin is $pin"

# The highest release below the version, by the tags. Compared as numbers.
# A checkout without tags has no answer, so it refuses.
previous=$(git tag -l 'v[0-9]*' | awk -v v="$version" '
  function below(a, b,  x, y, i) {
    split(a, x, "."); split(b, y, ".")
    for (i = 1; i <= 3; i++) if (x[i] + 0 != y[i] + 0) return x[i] + 0 < y[i] + 0
    return 0
  }
  /^v[0-9]+\.[0-9]+\.[0-9]+$/ {
    t = substr($0, 2)
    if (below(t, v) && (best == "" || below(best, t))) best = t
  }
  END { print best }')
[ "$pin" = "$previous" ] || refuse "the pin $pin is not the release immediately before $version (by the tags, that is ${previous:-unknown})"

dotted=$(printf '%s' "$pin" | sed 's/\./\\./g')
if [ ! -f "$ENVIRONMENT" ] || [ "$(grep -c "^ *\"spec_spine\": \"$dotted\"" "$ENVIRONMENT")" != 1 ]; then
  refuse "$ENVIRONMENT does not record the pin $pin as pins.spec_spine"
fi

says=$("$engine" --version) || refuse "$engine does not answer --version"
[ "$says" = "spec-spine $version" ] || refuse "the engine answers '$says', and the package version is $version"

dirty=$(git status --porcelain --untracked-files=all) || refuse "git cannot read the state of this tree"
[ -z "$dirty" ] || refuse "the tree has changes that are not committed:
$dirty"

scratch=$(mktemp)
trap 'rm -f "$scratch"' EXIT
sed "s/^required_version = \"=$dotted\"\$/required_version = \"=$version\"/" "$CONFIG" > "$scratch"
cat "$scratch" > "$CONFIG"
sed "s/^\( *\"spec_spine\": \)\"$dotted\"/\1\"$version\"/" "$ENVIRONMENT" > "$scratch"
cat "$scratch" > "$ENVIRONMENT"
for verb in compile index; do
  rc=0
  "$engine" "$verb" >&2 || rc=$?
  if [ "$rc" -ne 0 ]; then
    printf '%s: with the pin raised, the engine cannot %s this tree (exit %s)\n' "$PROG" "$verb" "$rc" >&2
    exit 1
  fi
done

# `status`, not `diff`: a file the engine adds or removes counts too.
changed=$(git status --porcelain --untracked-files=all | LC_ALL=C sort)
allowed=$(printf ' M %s\n' "$INPUTS" "$ENVIRONMENT" "$CONFIG" | LC_ALL=C sort)
if [ "$changed" != "$allowed" ]; then
  printf '%s: raising the pin must change exactly these files:\n%s\nand it changed:\n%s\n' \
    "$PROG" "$allowed" "$changed" >&2
  exit 1
fi
printf '%s: judged as pinned to %s; the committed pin is %s\n' "$PROG" "$version" "$pin"
