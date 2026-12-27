#!/usr/bin/env sh
# Governed by specs/252-this-repositorys-hooks-run-the-pinned-engine/spec.md.
#
# usage: pinned-engine.sh <repository root>
#
# Prints the path of the engine the hooks run for a repository that pins an
# exact release: the first of <root>/target/release/spec-spine,
# <root>/.bin/spec-spine and PATH that reports the pinned release. An engine in
# the repository that Git tracks is never run. Each one passed over is named on
# stderr. Reads only.
#
#   0  a path is on stdout. When none reports the pinned release it is the
#      first one that may run, which refuses the pin itself and says so
#   1  no engine was found
#   3  the only engines found are ones Git tracks
#   5  the repository states no exact pin, so this script does not choose
set -u
# Bytes, so that names are compared the same way on every machine.
LC_ALL=C
export LC_ALL
root=$(cd "${1:?usage: pinned-engine.sh <repository root>}" 2>/dev/null && pwd -P) || exit 5
say() { echo "[engine] $*" >&2; }

pin=$(awk '
  /^[[:space:]]*\[/ { t = $0; sub(/#.*/, "", t); gsub(/[[:space:]]/, "", t); meta = (t == "[meta]"); next }
  meta && /^[[:space:]]*required_version[[:space:]]*=/ {
    s = $0; sub(/^[^=]*=[[:space:]]*"/, "", s); sub(/".*$/, "", s); print s; exit
  }' "$root/spec-spine.toml" 2>/dev/null)
want=$(printf '%s\n' "$pin" | sed -n 's/^=[[:space:]]*\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)$/\1/p')
[ -n "$want" ] || exit 5

# 0 when the index holds $1 (relative to the root) itself, or a link or a
# submodule on the way to it, or when Git cannot say. Names are compared
# without regard to case, the letters and invisible characters that a file
# system reads as plain ASCII or not at all included. A name that is not ASCII
# has several spellings and cannot be compared. An entry below a directory is
# not the directory.
in_index() {
  case "$1" in *[!\ -~]*) return 0 ;; esac
  held=$(git -C "$root" -c core.fsmonitor= -c core.quotePath=false ls-files 2>/dev/null) || return 0
  printf '%s\n' "$held" | REL=$1 awk '
    function fold(s) {
      if (s ~ /[\200-\377]/) {
        gsub(/\305\277/, "s", s); gsub(/\342\204\252/, "k", s); gsub(/\304\261/, "i", s)
        gsub(/\342\200[\214-\217\252-\256]/, "", s); gsub(/\342\201[\252-\257]/, "", s)
        gsub(/\357\273\277/, "", s)
      }
      return tolower(s)
    }
    BEGIN {
      n = split(fold(ENVIRON["REL"]), part, "/")
      for (i = 1; i <= n; i++) { way = way (i > 1 ? "/" : "") part[i]; want[way] = 1 }
    }
    fold($0) in want { hit = 1 }
    END { exit !hit }'
}

# 0 when Git tracks the file at $1, or a file inside the repository that it
# leads to through links.
tracked() {
  git -C "$root" rev-parse --is-inside-work-tree >/dev/null 2>&1 || return 0
  at=$1 hops=0
  while :; do
    dir=$(cd "$(dirname "$at")" 2>/dev/null && pwd -P) || return 0
    for p in "$at" "$dir/$(basename "$at")"; do
      case "$p" in "$root"/*) in_index "${p#"$root"/}" && return 0 ;; esac
    done
    [ -L "$at" ] || return 1
    hops=$((hops + 1))
    [ "$hops" -le 40 ] || return 0
    to=$(readlink "$at") || return 0
    case "$to" in /*) at=$to ;; *) at=$dir/$to ;; esac
  done
}

first='' refused=''
for c in "$root/target/release/spec-spine" "$root/.bin/spec-spine" "$(command -v spec-spine 2>/dev/null)"; do
  [ -n "$c" ] && [ -f "$c" ] && [ -x "$c" ] || continue
  case "$c" in
    "$root"/*)
      if tracked "$c"; then
        say "passed over $c: Git tracks it, or cannot say, so it is not run"
        refused=1
        continue
      fi ;;
  esac
  has=$("$c" --version 2>/dev/null | awk 'NR == 1 { print $NF }')
  if [ "$has" = "$want" ]; then
    printf '%s\n' "$c"
    exit 0
  fi
  say "passed over $c: it reports ${has:-no version}, and this repository pins $want"
  [ -n "$first" ] || first=$c
done
if [ -n "$first" ]; then
  say "no engine reports $want; install it at $root/.bin/spec-spine, or set SPEC_SPINE_BIN"
  printf '%s\n' "$first"
  exit 0
fi
[ -z "$refused" ] || exit 3
exit 1
