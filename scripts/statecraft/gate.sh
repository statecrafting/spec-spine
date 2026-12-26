#!/bin/sh
# Rendered by Statecraft from profile github-actions-rust revision 51.
# The one definition of this repository's gate: `make gate` and `make code`
# run it locally, and CI runs the same script, so the two cannot drift. Only
# the repository-local .bin/spec-spine is used; a spec-spine elsewhere
# on PATH never answers for this repository.
#
# In CI this script is read at the base commit and run against the candidate's
# tree (revision 5, rule 1), so a candidate never judges itself with its own
# gate. BASE_SHA, when set, names that base: the declared authored-content
# script is read there too, and the commit walk judges every commit with this
# copy. A local run names no base and runs the working tree's copies.
set -eu

# The family exit contract (revision 7): 0 ok, 1 finding, 2 refused (a
# precondition the operator supplies was not met, and nothing was judged), 3
# usage, 4 failed (an operation that was attempted broke). Every deliberate
# non-zero exit goes through `leave`. Anything else that ends this script, a
# command `set -e` stopped on, is an operation that broke: the EXIT trap
# reports it as 4 whatever that command's own code was, so no child's code
# leaves this script untranslated.
leave() {
  trap - EXIT
  exit "$1"
}
trap 'rc=$?; if [ "$rc" -ne 0 ]; then echo "gate.sh: a command failed (exit $rc) and stopped the gate; reported as failed (4)" >&2; exit 4; fi' EXIT

SS=.bin/spec-spine
BASE_SHA="${BASE_SHA:-}"
case "$BASE_SHA" in 0000000000000000000000000000000000000000) BASE_SHA="" ;; esac
# This script's own path, for the commit walk, which judges each commit with
# the copy that is running (the base's in CI), never the commit's own.
SELF="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"

# The project's governance parameters (revision 4, and FAIL_ON_UNRESOLVED from
# revision 9, spec 010), rendered from its setup block. Each default keeps a
# revision-3 project's behaviour except the base rule, which is a new refusal.
DEFAULT_BRANCH='main'
ENFORCE_COVERAGE=true
AUTHORED_CONTENT='scripts/check-authored-content.sh'
CODE_SCRIPT=''
AUTHORED_CONTENT_TEXT=true
GATE_EACH_COMMIT=true
REQUIRE_SIGNED_COMMITS=true
REQUIRE_DEFAULT_BASE=true
FAIL_ON_UNRESOLVED=true
REQUIRE_RATIFIED=false

usage() {
  echo "usage: gate.sh governance|extra|preflight|code|couple|couple-group|base|text|commits|pin|toolchain" >&2
  leave 3
}

[ "$#" -eq 1 ] || usage
MODE=$1

# An input the mode is given through the environment; unset or empty is a
# usage error (3), never the shell's own code for an unset parameter.
need_env() {
  for name in "$@"; do
    eval "value=\${$name:-}"
    if [ -z "$value" ]; then
      echo "gate.sh $MODE needs $name" >&2
      leave 3
    fi
  done
}

# A missing spec-spine is a prerequisite the operator supplies, so it refuses
# (2): nothing was attempted, and spec 002 section 3.23 translates an absent
# binary to a refusal.
need_spec_spine() {
  if [ ! -x "$SS" ]; then
    echo "gate.sh: $SS is not installed; run scripts/statecraft/install-spec-spine.sh" >&2
    leave 2
  fi
}

# spec-spine's own exit codes, translated into the family contract. The
# table is chosen by the release the repository pins, so one rendering serves
# both sides of the 0.26.0 adoption. Before 0.26.0: 0 ok, 1 a validation
# failure or coupling drift, 2 stale, 3 an I/O, parse, schema, config or usage
# error, which includes a pin this binary does not satisfy. From 0.26.0
# (spec-spine's 132), the family contract itself: 0 ok, 1 finding (stale
# included), 2 refused (a pin not met, a containment refusal), 3 usage, 4
# failed. A usage error from the gate's own fixed invocation is the gate
# failing, so 3 reads as 4 under both tables.
# Decided once, the first time spec-spine answers, into SS_TABLE (026 or 025);
# POSIX sh has no local variables, so the working name is removed after use.
SS_TABLE=""
ss_family() {
  if [ -z "$SS_TABLE" ]; then
    SS_PIN_READ=$(pin_of spec-spine.toml)
    [ -n "$SS_PIN_READ" ] || SS_PIN_READ=$("$SS" --version 2>/dev/null | sed -n 's/^spec-spine \([0-9][0-9.]*\).*/\1/p')
    SS_TABLE=025
    case "$SS_PIN_READ" in
      0.[0-9].*|0.1[0-9].*|0.2[0-5].*|"") ;;
      *) SS_TABLE=026 ;;
    esac
    unset SS_PIN_READ
  fi
  [ "$SS_TABLE" = 026 ]
}
spec_spine() {
  ss_rc=0
  "$SS" "$@" || ss_rc=$?
  if ss_family; then
    case "$ss_rc" in
      0) return 0 ;;
      1) ss_to=1; ss_why="found the corpus does not pass, or a stale committed tree" ;;
      2) ss_to=2; ss_why="refused (a pin not met, or a containment refusal)" ;;
      3) ss_to=4; ss_why="refused the gate's own invocation as a usage error" ;;
      4) ss_to=4; ss_why="could not do its work (I/O, internal, schema)" ;;
      *) ss_to=4; ss_why="answered a code this gate does not know" ;;
    esac
  else
    case "$ss_rc" in
      0) return 0 ;;
      1) ss_to=1; ss_why="found the corpus does not pass" ;;
      2) ss_to=1; ss_why="found a stale committed tree" ;;
      3) ss_to=4; ss_why="did not perform the read (I/O, parse, schema, config or usage)" ;;
      *) ss_to=4; ss_why="answered a code this gate does not know" ;;
    esac
  fi
  echo "gate.sh: spec-spine $* $ss_why (spec-spine exit $ss_rc, gate exit $ss_to)" >&2
  leave "$ss_to"
}

# The declared authored-content script is the project's, and its codes are
# not this family's: any non-zero answer is a finding (1).
run_authored() {
  ac_rc=0
  "$AC" "$@" || ac_rc=$?
  if [ "$ac_rc" -ne 0 ]; then
    echo "gate.sh: $AUTHORED_CONTENT found a violation (its exit $ac_rc, gate exit 1)" >&2
    leave 1
  fi
}

# One cargo verb. A verb that ran and did not pass is a finding (1): cargo's
# own codes do not separate a failing test from a failing tool (101 is both),
# and the candidate is what it ran on.
cargo_verb() {
  c_rc=0
  cargo "$@" || c_rc=$?
  if [ "$c_rc" -ne 0 ]; then
    echo "gate.sh: cargo $1 did not pass (cargo exit $c_rc, gate exit 1)" >&2
    leave 1
  fi
}

# A declared authored-content script is required: deleting it, or dropping
# its executable bit, refuses (2) rather than passing silently.
need_authored_content() {
  if [ ! -f "$AUTHORED_CONTENT" ]; then
    echo "gate.sh: governance.authored_content names $AUTHORED_CONTENT, which is absent" >&2
    leave 2
  fi
  if [ ! -x "$AUTHORED_CONTENT" ]; then
    echo "gate.sh: governance.authored_content names $AUTHORED_CONTENT, which is not executable" >&2
    leave 2
  fi
}

# The declared authored-content script, as it exists at the base (revision 5,
# rule 1): the candidate's copy cannot weaken the check that judges it. Sets AC
# to the path to run. With no base named (a local run) the working tree's copy
# runs; a base that carries no such file is the adoption, where the
# candidate's copy runs, and it is said.
authored_content() {
  if [ -n "$BASE_SHA" ]; then
    if ! git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null; then
      echo "gate.sh: cannot read the base commit $BASE_SHA" >&2
      leave 2
    fi
    entry=$(git ls-tree "$BASE_SHA" -- "$AUTHORED_CONTENT")
    if [ -n "$entry" ]; then
      case "$entry" in
        100755\ *) ;;
        *)
          echo "gate.sh: governance.authored_content names $AUTHORED_CONTENT, which is not executable at the base $BASE_SHA" >&2
          leave 2
          ;;
      esac
      AC=$(mktemp "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-authored-content.XXXXXX")
      git show "$BASE_SHA:$AUTHORED_CONTENT" > "$AC"
      chmod 755 "$AC"
      echo "gate.sh: $AUTHORED_CONTENT read at the base $BASE_SHA"
      return 0
    fi
    echo "gate.sh: the base carries no $AUTHORED_CONTENT; the candidate's copy runs (adoption)"
  fi
  need_authored_content
  AC="$(pwd)/$AUTHORED_CONTENT"
}

# An external code script is authority, just like the authored-content
# checker. Read its executable blob at the trusted base; a candidate cannot
# replace its own checks. First adoption uses the candidate and says so.
external_code() {
  STATECRAFT_PROJECT_ROOT=$(git rev-parse --show-toplevel) || leave 2
  export STATECRAFT_PROJECT_ROOT
  cd "$STATECRAFT_PROJECT_ROOT" || leave 4
  code_path="$CODE_SCRIPT"
  code_temp=false
  if [ -n "$BASE_SHA" ]; then
    git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null || leave 2
    base_policy_path=".statecraft/setup/github-actions-rust.json"
    base_external=false
    if [ -n "$(git ls-tree "$BASE_SHA" -- "$base_policy_path")" ]; then
      base_policy=$(git show "$BASE_SHA:$base_policy_path") || leave 2
      base_kind=$(printf '%s' "$base_policy" | jq -er '
        if .parameters.code == null or .parameters.code.kind == "rust" then "rust"
        elif .parameters.code.kind == "external" and
             (.parameters.code.script | type == "string" and length > 0) then "external"
        else error("invalid base code declaration") end
      ') || { echo "external code: invalid trusted base policy" >&2; leave 2; }
      if [ "$base_kind" = external ]; then
        CODE_SCRIPT=$(printf '%s' "$base_policy" | jq -er '.parameters.code.script') || leave 2
        base_external=true
      fi
    fi
    entry=$(git ls-tree "$BASE_SHA" -- "$CODE_SCRIPT")
    if [ -n "$entry" ]; then
      case "$entry" in 100755\ *) ;; *) echo "external code script is not executable at the base" >&2; leave 2 ;; esac
      code_path=$(mktemp "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-code.XXXXXX") || leave 4
      code_temp=true
      git show "$BASE_SHA:$CODE_SCRIPT" > "$code_path" || leave 4
      chmod 755 "$code_path" || leave 4
      echo "$CODE_SCRIPT: read at the base $BASE_SHA"
    elif [ "$base_external" = true ]; then
      echo "external code script declared by the trusted base is missing: $CODE_SCRIPT" >&2
      leave 2
    else
      echo "$CODE_SCRIPT: the base declares no external code; the candidate runs (adoption)"
    fi
  fi
  # Setup validates containment, but the working tree can change afterwards.
  # Local and first-adoption bytes must still have no linked parent or leaf.
  # A trusted Git blob deliberately runs from its private extraction path.
  if [ "$code_temp" = false ]; then
    case "$code_path" in ""|/*|*/|*//*)
      echo "external code script is not a contained project path" >&2; leave 2 ;;
    esac
    code_remaining=$code_path
    code_checked="$STATECRAFT_PROJECT_ROOT"
    while :; do
      code_component=${code_remaining%%/*}
      case "$code_component" in ""|.|..)
        echo "external code script is not a contained project path" >&2; leave 2 ;;
      esac
      code_checked="$code_checked/$code_component"
      if [ -L "$code_checked" ]; then
        echo "external code script contains a linked path component" >&2; leave 2
      fi
      case "$code_remaining" in
        */*)
          [ -d "$code_checked" ] || { echo "external code script parent is not a directory" >&2; leave 2; }
          code_remaining=${code_remaining#*/} ;;
        *) break ;;
      esac
    done
  fi
  if [ ! -f "$code_path" ] || [ -L "$code_path" ] || [ ! -x "$code_path" ]; then
    echo "external code script absent or not a regular executable" >&2; leave 2
  fi
  case "$code_path" in /*) ;; *) code_path="$(pwd)/$code_path" ;; esac
  if "$code_path"; then code_rc=0; else code_rc=$?; fi
  if [ "$code_temp" = true ]; then rm -f "$code_path"; fi
  [ "$code_rc" -eq 0 ] || leave 1
}

# Revision 49: the toolchain file of the tree under judgement may name a
# released toolchain and nothing else. rustup runs whatever a `path` names as
# cargo, so a file this reader does not know whole is refused, as is the
# legacy file, which can hold a bare path. $1 is the tree. No file is fine.
released_toolchain() {
  if [ -e "$1/rust-toolchain" ] || [ -L "$1/rust-toolchain" ]; then
    echo "gate.sh: rust-toolchain is not read by this gate; state a released toolchain in rust-toolchain.toml" >&2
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
  echo "gate.sh: rust-toolchain.toml must be a regular file whose [toolchain] table names one released channel, with components, targets and profile at most; a path or any other key is refused" >&2
  return 1
}

# Revision 49: `cargo fmt` over this tree, run from a directory holding only
# its judged toolchain file: cargo reads .cargo/config.toml from the working
# directory up, and an alias there named fmt would run the tree's own code.
format_check() {
  released_toolchain . || leave 1
  fc_tree=$(pwd)
  fc_at=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-fmt.XXXXXX") || leave 4
  if [ -f rust-toolchain.toml ]; then cp rust-toolchain.toml "$fc_at/" || leave 4; fi
  fc_rc=0
  (cd "$fc_at" && cargo fmt --all --check --manifest-path "$fc_tree/Cargo.toml") || fc_rc=$?
  rm -rf "$fc_at"
  return "$fc_rc"
}

commit_code() {
  if [ -n "$CODE_SCRIPT" ]; then external_code; else format_check; fi
}

# The exact pin a spec-spine.toml states, read as install-spec-spine.sh reads
# it; empty when there is none.
pin_of() {
  awk '
    /^[[:space:]]*\[/ { section = $0; gsub(/[[:space:]]/, "", section); next }
    section == "[meta]" && /^[[:space:]]*required_version[[:space:]]*=/ { print; exit }
  ' "$1" 2>/dev/null | sed -n 's/^[^=]*=[[:space:]]*"=\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)"[[:space:]]*$/\1/p'
}

# Revision 49: what ci-gate reads a spec's status and implementation to be is
# what spec-spine compiled them to. ci-gate decides from the text, without the
# engine, whether a change ratifies or completes a spec; here, where the engine
# is trusted, every spec whose two readings differ is refused, whoever approves.
specs_read_alike() {
  # A folder of this run's own: two gates on one machine share the parent.
  sr_dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-readings.XXXXXX") || leave 4
  sr_at="$sr_dir/readings"
  if ! command -v jq > /dev/null 2>&1; then
    echo "gate.sh: jq is not on PATH; the specs' two readings are compared with it" >&2
    leave 2
  fi
  spec_spine registry list --json > "$sr_at.json"
  jq -r '.items[] | [.specPath, .status, (.implementation // "-")] | @tsv' "$sr_at.json" > "$sr_at" || leave 4
  sr_rc=0
  while IFS="$(printf '\t')" read -r sr_path sr_status sr_impl; do
    sr_text="no regular file"
    if [ -f "$sr_path" ] && [ ! -L "$sr_path" ]; then
      sr_text=$(awk '
        NR == 1 { if ($0 != "---") exit; next }
        $0 == "---" { closed = 1; exit }
        /^(status|implementation): / { k = $1; n[k]++; v = $0; sub(/^[a-z]+: */, "", v); sub(/ +$/, "", v); if (v ~ /^".*"$/) v = substr(v, 2, length(v) - 2); val[k] = v }
        END {
          if (!closed || n["status:"] != 1 || n["implementation:"] > 1) print "unreadable"
          else print val["status:"] " " (n["implementation:"] ? val["implementation:"] : "-")
        }' "$sr_path") || leave 4
    fi
    if [ "$sr_text" != "$sr_status $sr_impl" ]; then
      echo "gate.sh: $sr_path: spec-spine reads status and implementation as '$sr_status $sr_impl', and its text says '$sr_text'; write each as one plain line, \`status: <word>\`" >&2
      sr_rc=1
    fi
  done < "$sr_at"
  if [ "$sr_rc" -ne 0 ]; then leave 1; fi
  echo "every spec's status and implementation read alike in its text and in spec-spine"
}

# Revision 49: the derived directory the reviewer, policy isolation and ci-gate
# read from spec-spine.toml by its lines is the one spec-spine itself uses. A
# directory they took for generated and spec-spine did not would be a place no
# reviewer is shown.
layout_reads_alike() {
  lr_at=$(mktemp "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-layout.XXXXXX") || leave 4
  spec_spine config show --json > "$lr_at"
  lr_engine=$(jq -r '.layout.derived_dir // empty' "$lr_at") || leave 4
  lr_text=$(awk '
    /^[ \t]*\[/ { t = $0; gsub(/[ \t]/, "", t); sub(/#.*/, "", t); table = t; next }
    !seen && table == "[layout]" && /^[ \t]*derived_dir[ \t]*=[ \t]*"[^"]*"[ \t]*(#.*)?$/ {
      v = $0; sub(/^[^"]*"/, "", v); sub(/".*$/, "", v); print v; seen = 1
    }' spec-spine.toml) || leave 4
  if [ "${lr_text:-.derived}" != "$lr_engine" ]; then
    echo "gate.sh: spec-spine uses the derived directory '$lr_engine', and spec-spine.toml says '${lr_text:-.derived}' to a reader of its lines; write derived_dir = \"<directory>\" on its own line under [layout]" >&2
    leave 1
  fi
}

# Revision 49: waived <base> <head>: after coupling passed, whether a waiver in
# the pull request's body is what let it pass, and over what. The engine says
# so, asked again with no body: a path it then refuses is one the waiver
# covers. A dependency manifest or a lock file needs no one; any other path
# asks for the owner's exception, which ci-gate requires on the output
# `waiver`. An answer that cannot be read counts as such a path.
waived() {
  wd=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-waived.XXXXXX") || leave 4
  : > "$wd/statecraft-no-body"
  "$SS" couple --base "$1" --head "$2" --pr-body "$wd/statecraft-no-body" --json > "$wd/statecraft-unwaived.json" 2> /dev/null || true
  jq -er 'if .outcome == "ok" and .exitCode == 0 then "" elif .outcome == "finding" and (.report.violations | type == "array" and length > 0) then .report.violations[] | (.path | strings) // "(a finding that names no path)" else error("unread") end' \
    "$wd/statecraft-unwaived.json" > "$wd/statecraft-waived" 2> /dev/null \
    || echo "(what the waiver covers could not be read)" > "$wd/statecraft-waived"
  waiver=false
  while IFS= read -r path; do
    case "${path##*/}" in
      "" | Cargo.toml | Cargo.lock | package.json | package-lock.json | npm-shrinkwrap.json | pnpm-lock.yaml | yarn.lock | bun.lock | bun.lockb) continue ;;
    esac
    [ "$waiver" = true ] || echo "a waiver covers more than dependency manifests and lock files, so the owner exception is required:"
    waiver=true
    printf '  %s\n' "$path"
  done < "$wd/statecraft-waived"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "waiver=$waiver" >> "$GITHUB_OUTPUT"; fi
}

# Revision 12 (spec 024): ratification is a merge condition. Every path in
# the file $1 names is looked up with the pinned spec-spine at the
# candidate's tree (`index owner`, the coupling gate's own derivation), and a
# path a `draft` spec owns is a finding (1). The pull request that moves the
# spec to approved passes here; ci-gate requires the owner's exception for it.
# Revision 45 (spec 158): a draft that owns the path only by `extends` is a
# finding only when the change also changes that draft's spec.md, the one
# route its own code could land by; otherwise the approved owners' coupling
# governs the path. Each owner record's edge is its typed `edge` member when
# spec-spine gives one, else establishes for a floor record and its claim's
# trailing (establishes) or (extends) for a unit record; a record whose edge
# cannot be read is treated as establishes.
ratified() {
  if [ "$REQUIRE_RATIFIED" != true ]; then
    echo "gate.sh: governance.require_ratified is false; a path a draft spec owns is not refused"
    return 0
  fi
  if ! command -v jq > /dev/null 2>&1; then
    echo "gate.sh: jq is not on PATH; the ratification check reads spec-spine's JSON with it" >&2
    leave 2
  fi
  rt="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
  spec_spine registry list --json > "$rt/statecraft-registry.json"
  jq -r '(.items // [])[] | select(.status == "draft") | .id' "$rt/statecraft-registry.json" > "$rt/statecraft-drafts"
  if [ ! -s "$rt/statecraft-drafts" ]; then
    echo "no spec is draft: every changed path's owner is ratified"
    return 0
  fi
  jq -r '(.items // [])[] | select(.status == "draft") | [.id, (.specPath // "" | tostring)] | @tsv' "$rt/statecraft-registry.json" > "$rt/statecraft-draft-specs"
  unratified=0
  while IFS= read -r path; do
    [ -n "$path" ] || continue
    spec_spine index owner "$path" --json > "$rt/statecraft-owner.json"
    jq -r '(.owners // [])[] | [.specId, (
        if .edge != null then
          (if .edge == "establishes" or .edge == "extends" then .edge else "unreadable" end)
        elif .kind == "floor" then "establishes"
        elif (.claim | type) == "string" and (.claim | endswith(" (extends)")) then "extends"
        elif (.claim | type) == "string" and (.claim | endswith(" (establishes)")) then "establishes"
        else "unreadable" end)] | @tsv' "$rt/statecraft-owner.json" > "$rt/statecraft-owner-edges"
    for id in $(cut -f1 "$rt/statecraft-owner-edges" | sort -u); do
      grep -qxF -- "$id" "$rt/statecraft-drafts" || continue
      edges=$(awk -F '\t' -v id="$id" '$1 == id { print $2 }' "$rt/statecraft-owner-edges" | sort -u)
      if [ "$edges" = extends ]; then
        spec=$(awk -F '\t' -v id="$id" '$1 == id && !seen { print $2; seen = 1 }' "$rt/statecraft-draft-specs")
        if [ -z "$spec" ]; then
          echo "gate.sh: $path is owned by $id, which is draft, by extends, and the registry names no spec.md for it, so whether this change also changes it cannot be read: the owner ratifies it (status: approved) before this change merges" >&2
          unratified=1
        elif grep -qxF -- "$spec" "$1"; then
          echo "gate.sh: $path is owned by $id, which is draft, by extends, and this change also changes $spec: a draft's own code waits for its ratification (status: approved), with the owner exception, before it merges" >&2
          unratified=1
        else
          echo "$path: $id is draft and owns it only by extends, and $spec is unchanged: the approved owners' coupling governs it"
        fi
      else
        case "$edges" in
          *establishes*) edge=establishes ;;
          *) edge="an edge that cannot be read, treated as establishes" ;;
        esac
        echo "gate.sh: $path is owned by $id, which is draft, by $edge: the owner ratifies it (status: approved) in this pull request, with the owner exception, before this change merges" >&2
        unratified=1
      fi
    done
  done < "$1"
  if [ "$unratified" -ne 0 ]; then
    leave 1
  fi
  echo "every changed path's owning specs are ratified"
}

# The pull request a merge-queue entry was built from, by its group ref.
queue_pr() {
  printf '%s' "$1" | sed -n 's|.*/pr-\([0-9][0-9]*\)-[0-9a-f]*$|\1|p'
}

# A stacked pull request merges into another branch and is never judged
# against the default branch (revision 4, rule 5). Shared by `base` and, from
# revision 18, `preflight`.
judge_base() {
  if [ "$REQUIRE_DEFAULT_BASE" != true ]; then
    echo "gate.sh: governance.require_default_base is false; the base is not judged"
    return 0
  fi
  need_env BASE_REF
  if [ "$BASE_REF" != "$DEFAULT_BRANCH" ]; then
    echo "gate.sh: this pull request's base is '$BASE_REF', not the default branch $DEFAULT_BRANCH: open it off $DEFAULT_BRANCH, or merge the one below it first" >&2
    leave 1
  fi
  echo "the base is the default branch $DEFAULT_BRANCH"
}

# Revision 43 (spec 144): the extra governance checks. The entries are read
# from the policy at the base, as every rule is, never from the candidate; a
# local run names no base and reads the working tree's policy. Each entry is
# one verb of a closed list with its one argument in a closed form, judged
# here again by the shape the plan admits, and run as the pinned spec-spine
# with an argument vector built word by word: no entry reaches a shell, and
# none carries a flag or a path outside the repository. Every entry runs
# whatever an earlier one returned, and the step leaves with the worst result.
EXTRA_CHECKS_MAX=8
EXTRA_POLICY=.statecraft/setup/github-actions-rust.json

# A plain repository-relative path: letters, digits, '.', '_', '-' and '/';
# not absolute, not beginning with '-', no '..' segment and no empty one.
plain_path() {
  case "$1" in
    "" | /* | -* | */ | *//* | *[!ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._/-]*) return 1 ;;
  esac
  case "/$1/" in */../*) return 1 ;; esac
  return 0
}

# One line of the step's report, on the log and in the job summary.
extra_say() {
  echo "$1"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    echo "- $1" >> "$GITHUB_STEP_SUMMARY"
  fi
}

extra_checks() {
  if ! command -v jq > /dev/null 2>&1; then
    echo "gate.sh: jq is not on PATH; the extra checks are read from the policy with it" >&2
    leave 2
  fi
  xt=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-extra.XXXXXX") || leave 4
  if [ -n "$BASE_SHA" ]; then
    if ! git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null; then
      echo "gate.sh: cannot read the base commit $BASE_SHA" >&2
      leave 2
    fi
    if [ -n "$(git ls-tree "$BASE_SHA" -- "$EXTRA_POLICY")" ]; then
      git show "$BASE_SHA:$EXTRA_POLICY" > "$xt/policy.json" || leave 4
    else
      # The adoption: the base carries no policy, so it declares none.
      echo '{}' > "$xt/policy.json"
    fi
  elif [ -f "$EXTRA_POLICY" ]; then
    cat "$EXTRA_POLICY" > "$xt/policy.json" || leave 4
  else
    echo '{}' > "$xt/policy.json"
  fi
  if ! xt_count=$(jq -r '.parameters.extraChecks // [] | if type == "array" then length else "not-a-list" end' "$xt/policy.json" 2>/dev/null); then
    echo "gate.sh: the policy the extra checks are read from is not JSON" >&2
    leave 2
  fi
  case "$xt_count" in
    0)
      extra_say "no extra governance check is declared (governance.extra_checks)"
      rm -rf "$xt"
      return 0 ;;
    "" | *[!0-9]*)
      echo "gate.sh: parameters.extraChecks in the policy is not a list; no extra check is run" >&2
      leave 2 ;;
  esac
  if [ "$xt_count" -gt "$EXTRA_CHECKS_MAX" ]; then
    echo "gate.sh: parameters.extraChecks in the policy names $xt_count entries, over the $EXTRA_CHECKS_MAX allowed; no extra check is run" >&2
    leave 2
  fi
  need_spec_spine
  xt_worst=0
  xt_i=0
  : > "$xt/seen"
  while [ "$xt_i" -lt "$xt_count" ]; do
    xt_n=$((xt_i + 1))
    # Exactly the keys verb and request, both strings; anything else reads
    # as an entry with no verb.
    xt_shape='.parameters.extraChecks[$i] | if type == "object" and (keys == ["request", "verb"]) and (.verb | type == "string") and (.request | type == "string") then . else {verb: "", request: ""} end'
    xt_verb=$(jq -r --argjson i "$xt_i" "$xt_shape | .verb" "$xt/policy.json") || leave 4
    xt_request=$(jq -r --argjson i "$xt_i" "$xt_shape | .request" "$xt/policy.json") || leave 4
    xt_rc=0
    if [ "$xt_verb" != "reference check" ] || ! plain_path "$xt_request"; then
      echo "gate.sh: extra check $xt_n in the policy is not an entry this gate runs (a verb of its closed list with a plain repository-relative request); it is not run" >&2
      extra_say "extra check $xt_n: not run, refused (not an entry this gate runs)"
      xt_rc=2
    elif grep -qxF "$xt_verb $xt_request" "$xt/seen"; then
      echo "gate.sh: extra check $xt_n repeats $xt_verb --request $xt_request; it is not run again" >&2
      extra_say "extra check $xt_n: $xt_verb --request $xt_request: not run, refused (a repeated entry)"
      xt_rc=2
    elif [ -L "$xt_request" ] || [ ! -f "$xt_request" ] || ! git ls-files --error-unmatch -- "$xt_request" > /dev/null 2>&1; then
      echo "gate.sh: extra check $xt_n names $xt_request, which is not a regular file git tracks here; it is not run" >&2
      extra_say "extra check $xt_n: $xt_verb --request $xt_request: not run, refused (the request is not a regular tracked file)"
      xt_rc=2
    else
      echo "$xt_verb $xt_request" >> "$xt/seen"
      # The subshell keeps this script running after spec_spine leaves with
      # the translated code, so every entry runs.
      (spec_spine reference check --request "$xt_request") || xt_rc=$?
      case "$xt_rc" in
        0) xt_word=ok ;;
        1) xt_word=finding ;;
        2) xt_word=refused ;;
        *) xt_word=failed ;;
      esac
      extra_say "extra check $xt_n: $xt_verb --request $xt_request: $xt_word"
    fi
    if [ "$xt_rc" -gt "$xt_worst" ]; then xt_worst=$xt_rc; fi
    xt_i=$xt_n
  done
  rm -rf "$xt"
  if [ "$xt_worst" -ne 0 ]; then
    echo "gate.sh: an extra governance check did not pass (gate exit $xt_worst)" >&2
    case "$xt_worst" in
      1) leave 1 ;;
      2) leave 2 ;;
      *) leave 4 ;;
    esac
  fi
}

case "$MODE" in
  extra)
    extra_checks
    ;;
  governance)
    need_spec_spine
    spec_spine check --fail-on-warn
    spec_spine lint --fail-on-warn
    specs_read_alike
    layout_reads_alike
    if [ "$ENFORCE_COVERAGE" = true ]; then
      spec_spine index coverage --fail-on-untraced
    else
      # Reported, not enforced (governance.enforce_coverage is false): a new
      # project's own sources are unclaimed until it writes the specs that
      # claim them.
      spec_spine index coverage
    fi
    if [ "$FAIL_ON_UNRESOLVED" = true ]; then
      spec_spine index check --fail-on-unresolved
    else
      # Reported, not refused (governance.fail_on_unresolved is false, spec
      # 010): a corpus that approves a spec before building it has an
      # unresolved claim by design. `index check` still runs, so a stale or
      # invalid index still fails, and each unresolved claim is named.
      spec_spine index check
    fi
    if [ -n "$AUTHORED_CONTENT" ]; then
      authored_content
      run_authored
    else
      echo "gate.sh: no authored-content script is declared (governance.authored_content), so none runs"
    fi
    ;;
  toolchain)
    released_toolchain . || leave 1
    echo "the toolchain file, if any, names a released toolchain"
    ;;
  preflight)
    # Revision 18: what fails an expensive job anyway, judged before it
    # starts. Each check here runs again in governance or code.
    released_toolchain . || leave 1
    need_spec_spine
    need_env EVENT_NAME
    if [ "$EVENT_NAME" = pull_request ]; then
      if [ "${STACKED_CI:-false}" = true ] && [ "$REQUIRE_DEFAULT_BASE" = true ] && [ "${BASE_REF:-}" != "$DEFAULT_BRANCH" ]; then
        echo "statecraft:stacked-ci: the expensive jobs run on this stacked pull request by request; governance still refuses its base"
      else
        judge_base
      fi
    fi
    spec_spine check --fail-on-warn
    if [ -z "$CODE_SCRIPT" ] && [ -f Cargo.toml ] && command -v cargo > /dev/null 2>&1; then
      if ! format_check; then
        echo "gate.sh: cargo fmt did not pass (gate exit 1)" >&2
        leave 1
      fi
    else
      echo "gate.sh: no Rust code selection here; formatting is judged by code"
    fi
    echo "preflight: ok"
    ;;
  code)
    if [ -n "$CODE_SCRIPT" ]; then external_code; exit 0; fi
    # A workspace with no member crates yet judges nothing and says so, the
    # guard the hand-written CI this profile replaced had: every
    # `cargo --workspace` verb refuses a virtual manifest with no members.
    # `metadata --no-deps` resolves nothing, so it answers on such a manifest.
    # Whitespace is removed before matching, so the test does not depend on
    # how cargo's serializer spaces its JSON. No cargo refuses (2); a read
    # that fails stops the gate as failed (4).
    if ! command -v cargo > /dev/null 2>&1; then
      echo "gate.sh: cargo is not on PATH; install the toolchain rust-toolchain.toml names" >&2
      leave 2
    fi
    released_toolchain . || leave 1
    meta=$(cargo metadata --no-deps --format-version 1) || leave 4
    meta=$(printf '%s' "$meta" | tr -d ' \t\r\n')
    case "$meta" in
      *'"workspace_members":[]'*)
        echo "gate.sh: the workspace has no member crates yet; build, test, clippy and fmt judge nothing"
        exit 0
        ;;
    esac
    cargo_verb build --workspace --locked
    cargo_verb test --workspace --locked
    cargo_verb clippy --workspace --all-targets --locked -- -D warnings
    cargo_verb fmt --all --check
    ;;
  commit-code)
    commit_code
    ;;
  pin)
    # For the CI caches: the pin as a step output.
    version=$(pin_of spec-spine.toml)
    if [ -z "$version" ]; then
      echo "gate.sh: spec-spine.toml [meta] states no exact required_version (=X.Y.Z)" >&2
      leave 2
    fi
    # Revision 49: an older engine is a weaker judge, and the pin is read from
    # the tree under judgement, so a pin below the base's is refused.
    if [ -n "$BASE_SHA" ]; then
      git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null || { echo "gate.sh: cannot read the base commit $BASE_SHA" >&2; leave 2; }
      base_toml=$(mktemp "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-base-pin.XXXXXX") || leave 4
      git show "$BASE_SHA:spec-spine.toml" > "$base_toml" 2>/dev/null || : > "$base_toml"
      was=$(pin_of "$base_toml")
      rm -f "$base_toml"
      step=0
      [ -z "$was" ] || step="$(printf '%s.%s\n' "$was" "$version" | awk -F. '
        { for (i = 1; i <= 3; i++) if (!step) step = ($(i + 3) + 0 > $i + 0) - ($(i + 3) + 0 < $i + 0) }
        END { print step + 0 }')"
      if [ "$step" != 0 ] && [ "$step" != 1 ]; then
        echo "gate.sh: spec-spine.toml pins $version, below $was at the base; an older engine never judges this change" >&2
        leave 1
      fi
    fi
    echo "version=$version"
    ;;
  base)
    judge_base
    ;;
  text)
    # The pull request's title and body, which become the message of the
    # commit it lands as, under a merge or a squash: from the event on pull_request, through the API on
    # merge_group, whose event carries neither (revision 4, rule 3).
    if [ "$AUTHORED_CONTENT_TEXT" != true ]; then
      echo "gate.sh: governance.authored_content_text is false; the title and body are not judged"
      exit 0
    fi
    authored_content
    tmp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
    text="$tmp/statecraft-pr-text.txt"
    case "${EVENT_NAME:-}" in
      pull_request)
        printf '%s\n%s\n' "${PR_TITLE:-}" "${PR_BODY:-}" > "$text"
        ;;
      merge_group)
        need_env GROUP_HEAD_REF REPO
        pr=$(queue_pr "$GROUP_HEAD_REF")
        if [ -z "$pr" ]; then
          echo "gate.sh: cannot read the pull request number from $GROUP_HEAD_REF" >&2
          leave 3
        fi
        gh api "repos/$REPO/pulls/$pr" --jq '.title, (.body // "")' > "$text"
        ;;
      *)
        echo "gate.sh: text judges a pull_request or merge_group event, not '${EVENT_NAME:-}'" >&2
        leave 3
        ;;
    esac
    run_authored --text "$text"
    ;;
  commits)
    # Every commit in the change's base..head, not only its head (revision 4,
    # rules 3 and 4): under a merge or a rebase each one lands on the default
    # branch, and the profile does not assume the method. A step of the governance job, never a job of its own, so it
    # cannot be skipped into a green gate.
    if [ "$GATE_EACH_COMMIT" != true ] && [ "$REQUIRE_SIGNED_COMMITS" != true ] && [ "$AUTHORED_CONTENT_TEXT" != true ]; then
      echo "gate.sh: no per-commit check is enabled (governance.gate_each_commit, governance.require_signed_commits, governance.authored_content_text)"
      exit 0
    fi
    need_env BASE_SHA HEAD_SHA
    if [ "$REQUIRE_SIGNED_COMMITS" = true ]; then
      need_env REPO
    fi
    if [ "$AUTHORED_CONTENT_TEXT" = true ]; then
      authored_content
    fi
    tmp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
    here=$(pwd)
    head_pin=$(pin_of spec-spine.toml)
    commits=$(git rev-list --reverse "$BASE_SHA..$HEAD_SHA")
    echo "judging $(printf '%s\n' "$commits" | grep -c . || true) commit(s) in $BASE_SHA..$HEAD_SHA"
    if [ "$GATE_EACH_COMMIT" = true ]; then
      echo "each commit's tree is judged by the running gate.sh ($SELF), never by the commit's own copy"
    fi
    released_toolchain . || leave 1
    fail=0
    for c in $commits; do
      short=$(git rev-parse --short "$c")
      if [ "$REQUIRE_SIGNED_COMMITS" = true ]; then
        # GitHub's verification, the one branch protection's signed-commits
        # rule reads.
        verified=$(gh api "repos/$REPO/commits/$c" --jq '.commit.verification.verified' 2>/dev/null) || verified=unreadable
        if [ "$verified" != true ]; then
          echo "gate.sh: $short is not signed with a key GitHub verifies ($verified)" >&2
          fail=1
        fi
      fi
      if [ "$AUTHORED_CONTENT_TEXT" = true ]; then
        msg="$tmp/statecraft-msg-$short.txt"
        git log -1 --format=%B "$c" > "$msg"
        if ! "$AC" --text "$msg"; then
          echo "gate.sh: $short's message breaks the authored-content rules" >&2
          fail=1
        fi
      fi
      if [ "$GATE_EACH_COMMIT" = true ]; then
        # The commit's own tree and the spec-spine release its own
        # spec-spine.toml pins, judged by the running gate.sh: the base's in
        # CI, never the commit's own (revision 5, rule 1).
        wt="$tmp/statecraft-commit-$short"
        git worktree add -q --detach "$wt" "$c"
        pin=$(pin_of "$wt/spec-spine.toml")
        bin=""
        log="$tmp/statecraft-gate-$short.log"
        : > "$log"
        if [ -z "$pin" ]; then
          # Written to the log too, which the refusal below prints: the gate
          # never ran for this commit, and the log must say why.
          echo "gate.sh: $short's spec-spine.toml states no exact pin, so no gate can judge it" | tee "$log" >&2
        elif [ "$pin" = "$head_pin" ] && [ -x "$SS" ]; then
          bin="$here/$SS"
        else
          root="$tmp/statecraft-spec-spine-$pin"
          [ -x "$root/bin/spec-spine" ] || (mkdir -p "$root/at" && cd "$root/at" && cargo install spec-spine-cli --version "=$pin" --locked --root "$root")
          bin="$root/bin/spec-spine"
        fi
        script="$SELF"
        if [ -n "$(git ls-tree -r --name-only "$c" -- .bin)" ]; then
          echo "gate.sh: $short tracks a path under .bin, where the engine is installed" | tee "$log" >&2
          bin=""
        fi
        # The binary is copied into the commit's own tree, never linked
        # (revision 11, spec 023): a link from the worktree resolves outside
        # it, and spec-spine refuses to read a repository through a link that
        # leaves it (its spec 144, from 0.28.0). The copy is a regular file
        # inside the worktree, and it goes when the worktree does.
        contained="$wt/.bin/spec-spine"
        if [ -n "$bin" ] && mkdir -p "$wt/.bin" && rm -f "$contained" \
          && cp "$bin" "$contained" && chmod 755 "$contained" \
          && [ -f "$contained" ] && [ ! -L "$contained" ] \
          && (cd "$wt" && sh "$script" governance && sh "$script" commit-code) > "$log" 2>&1; then
          echo "$short: the gate and the format check pass at its own tree"
        else
          echo "gate.sh: $short fails the gate or the format check at its own tree" >&2
          cat "$log" 2>/dev/null || true
          fail=1
        fi
        git worktree remove --force "$wt"
      fi
    done
    if [ "$fail" -ne 0 ]; then
      echo "gate.sh: a commit in $BASE_SHA..$HEAD_SHA was refused; rebuild the branch" >&2
      leave 1
    fi
    echo "every commit in $BASE_SHA..$HEAD_SHA passes"
    ;;
  couple)
    # Pull requests only, with the event's two frozen endpoints: a three-dot
    # diff whose merge base is the pull request's own fork point.
    need_spec_spine
    need_env BASE_SHA HEAD_SHA
    body="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-pr-body.txt"
    printf '%s' "${PR_BODY:-}" > "$body"
    spec_spine couple --base "$BASE_SHA" --head "$HEAD_SHA" --pr-body "$body"
    waived "$BASE_SHA" "$HEAD_SHA"
    # Revision 50: a submodule entry is part of the change whatever .gitmodules says
    # of it, so every diff names --ignore-submodules=none.
    git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$BASE_SHA...$HEAD_SHA" > "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-pr-changed"
    ratified "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/statecraft-pr-changed"
    ;;
  couple-group)
    # A merge-queue entry (revision 3): the group's own endpoints, which are
    # the entry's change on the speculative base it lands on. A waiver is read
    # from the entry's pull request and honoured only when the group changes
    # no path that pull request does not change; otherwise the group is
    # judged with no waiver, so a waiver never covers more than it was
    # granted for.
    need_spec_spine
    need_env BASE_SHA HEAD_SHA GROUP_HEAD_REF REPO
    tmp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
    pr=$(queue_pr "$GROUP_HEAD_REF")
    if [ -z "$pr" ]; then
      echo "gate.sh: cannot read the pull request number from $GROUP_HEAD_REF" >&2
      leave 3
    fi
    # Each read is its own command, never the left side of a pipe: this shell
    # has no pipefail, and a read that failed into `sort` would be an empty
    # list the waiver rule then trusts (revision 7).
    git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$BASE_SHA" "$HEAD_SHA" > "$tmp/statecraft-group-paths.raw"
    sort -u "$tmp/statecraft-group-paths.raw" > "$tmp/statecraft-group-paths"
    gh api --paginate "repos/$REPO/pulls/$pr/files" \
      --jq '.[] | .filename, (.previous_filename // empty)' > "$tmp/statecraft-pr-paths.raw"
    sort -u "$tmp/statecraft-pr-paths.raw" > "$tmp/statecraft-pr-paths"
    body="$tmp/statecraft-pr-body.txt"
    extra=$(comm -23 "$tmp/statecraft-group-paths" "$tmp/statecraft-pr-paths")
    if [ -z "$extra" ]; then
      gh api "repos/$REPO/pulls/$pr" --jq '.body // ""' > "$body"
      echo "the group changes only #$pr's paths: its waiver, if any, applies"
    else
      : > "$body"
      echo "the group changes paths #$pr does not, so no waiver applies:"
      printf '%s\n' "$extra"
    fi
    spec_spine couple --base "$BASE_SHA" --head "$HEAD_SHA" --pr-body "$body"
    waived "$BASE_SHA" "$HEAD_SHA"
    ratified "$tmp/statecraft-group-paths"
    ;;
  *)
    usage
    ;;
esac
