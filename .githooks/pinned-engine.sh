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
# without regard to case. An entry below a directory is not the directory.
in_index() {
  rel=$1
  while :; do
    held=$(git -C "$root" -c core.fsmonitor=false -c core.quotePath=false ls-files -- ":(icase,literal)$rel" 2>/dev/null) || return 0
    depth=$(printf '%s' "$rel" | tr -cd / | wc -c)
    hit=$(printf '%s\n' "$held" | awk -F/ -v n="$depth" '$0 != "" && NF == n + 1 { h = 1 } END { print h + 0 }')
    [ "$hit" = 0 ] || return 0
    case "$rel" in */*) rel=${rel%/*} ;; *) return 1 ;; esac
  done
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
