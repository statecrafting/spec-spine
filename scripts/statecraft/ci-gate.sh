#!/usr/bin/env bash
# Rendered by Statecraft from profile github-actions-rust revision 51.
# The aggregate gate. It passes only when every job the TRUSTED policy names
# as required ended the way its event requires:
#
#   required          must be `success`; `skipped` is an unexpected skip
#   required-review   `success` carrying a review result (findings,
#                     no-findings, or a visible skipped:<class>)
#   owner-exception   required (success) for a pull request whose review
#                     returned findings, and for a release candidate whose
#                     review was skipped; otherwise inapplicable (revision 2).
#                     Revision 48 (spec 173): also for every pull request
#                     whose review was skipped:oversized or skipped:transient,
#                     a change the review never read
#   rc-exception      revision 1's rule: the release-candidate case only
#   recorded-review   a merge-queue entry (revision 3): the review is not
#                     re-run, so the job must be `skipped`, and the verdict
#                     recorded for the entry's pull request at its head is
#                     what admits it, with the owner exception for findings
#   inapplicable      must be `skipped`, and the rule that admitted it is printed
#   post-merge        a push to the default branch where the merge queue is
#                     required (revision 24, spec 067): `skipped` or `success`,
#                     and the pushed commit must have passed ci-gate in a
#                     completed merge-queue run of statecraft-ci at that commit
#
# A required job missing from the needs record has vanished, and blocks. The
# required set is read from the policy at the base commit, never from the
# candidate, so a candidate cannot drop a job from the set that judges it.
#
# An authority change blocks unless the owner approves it (revision 5, rule 2):
# when the candidate's own changes (BASE...HEAD) touch the authority set the
# base's policy defines (its files, the policy itself, scripts/statecraft/*
# and the declared authored-content script), the owner exception must have
# succeeded for this run, or, in the merge queue, for the run recorded for the
# entry's pull request. The gate computes this itself and reads no job's
# claim about it, so a candidate workflow that skips the exception fails
# closed. On push it is reported: the change was approved on its pull request.
#
# A ratification needs the owner exception by the same rule (revision 12,
# spec 024): a changed spec.md whose frontmatter status is `approved` at the
# head and anything else, or absent, at the base. The gate reads both trees
# itself; the coupling steps refuse a changed path a `draft` spec still owns.
#
# A move to complete needs the owner exception by the same rule (revision 38,
# spec 133): a changed spec.md whose frontmatter implementation is `complete`
# at the head and anything else, or absent, at the base. It applies where the
# project's completion policy, read at the base, is `owner` (spec 085), which
# is also what an absent member means; there the change that sets the policy
# to `delivery` needs the exception too. Where the base says `delivery`
# (revision 39, spec 134), a move to complete needs the exception too unless
# the candidate has the shape of the completion commit `land open` makes
# (spec 085 section 3.4). The gate proves the shape and not who made it: a
# hand-made commit of the same shape passes.
#
# Where the base says `review` (revision 47, spec 166), a move to complete
# needs nothing more when the AI review of this run returned no-findings, or
# in the merge queue when the review recorded for the entry's pull request
# did and its ci-gate passed; any other verdict needs the exception. A
# candidate whose head declares a policy neither `owner` nor the base's needs
# the exception whatever the base's policy.
#
# A waiver of the coupling check needs the owner exception by the same rule
# (revision 49) unless every path it covers is a dependency manifest or a lock
# file. What it covers is the engine's answer, which this gate has no engine to
# ask: it is the governance job's `waiver` output. A candidate that drops the
# output changes a workflow, which is an authority change.
#
# The owner exception is the owner's signed act (revision 37, spec 119).
# Wherever a rule above requires the exception, the gate also requires an SSH
# signature, by a key the policy at the base pins (governance.owner_signers),
# over a statement naming this repository, the pull request and its exact
# head. The signature is read from the pull request's comments; who posted a
# comment is never read, only whether a signature in it verifies. A base
# whose policy pins no signer admits no such pull request.
#
# The supply-chain selection is read at the base as every rule is (revision
# 40, spec 140): where the policy at the base records ci.supply_chain as
# `none`, the required supply-chain job passed without judging anything, and
# the gate says so in its summary on every event, whatever else it decides.
#
# A security key's signature carries a flags byte that OpenSSH does not judge
# when it verifies (revision 41, spec 141). After ssh-keygen verifies such a
# signature the gate reads that byte from the signature itself and admits it
# only with user presence (0x01), and, for a key the policy marks
# verify-required, with user verification (0x04) as well. A signature whose
# blob it cannot read to that byte admits nothing.
#
# The owner's act may also be content-bound (revision 50, spec 169): a
# version 2 statement names the repository, the pull request, its base branch
# and a digest of the change the gate computes itself, so a rebase that keeps
# the change keeps the act. Its signature is read from a statecraft-owner-act
# check run's output on the head or from a comment; who posted either, the
# run's conclusion and title, and any statement or digest a record carries
# are never read. Only a pinned signer's signature over the statement the
# gate builds admits the act.
#
# Inputs, all from the environment: NEEDS_JSON (toJSON(needs)), EVENT_NAME,
# HEAD_SHA, BASE_SHA (the pull request base, or the push's previous head),
# HEAD_REF (the pull request head ref; empty on push). On merge_group also
# GROUP_HEAD_REF (the queue branch, `.../pr-<n>-<sha>`), REPO and GH_TOKEN,
# which read the recorded review through the API. On pull_request the pull
# request's number is read from GITHUB_REF (refs/pull/<n>/merge), and its base
# branch from GITHUB_BASE_REF, both of which the runner sets.
#
# The family exit contract (revision 7): 0 passed, 1 blocked (a finding), 2
# refused (a precondition the gate cannot judge past), 3 usage (an input is
# missing), 4 failed. A command that fails outside a test is an operation
# that broke: the ERR trap reports it as 4, whatever its own code was.
set -eEuo pipefail
trap 'echo "ci-gate: a command failed (exit $?) at line ${LINENO}; reported as failed (4)" >&2; exit 4' ERR

for input in NEEDS_JSON EVENT_NAME HEAD_SHA; do
  if [ -z "${!input:-}" ]; then
    echo "ci-gate.sh needs ${input}" >&2
    exit 3
  fi
done
BASE_SHA="${BASE_SHA:-}"
HEAD_REF="${HEAD_REF:-}"

POLICY=.statecraft/setup/github-actions-rust.json
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

say() {
  printf '%s\n' "$*"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    printf '%s\n\n' "$*" >> "$GITHUB_STEP_SUMMARY"
  fi
}

# A precondition the gate cannot judge past: say why, and refuse (2).
stop() {
  say "BLOCK: $*"
  exit 2
}

# The trusted policy: the base's copy. A base without one is the adoption
# itself, the only case the candidate's copy is read, and it is said.
trusted=no
case "$BASE_SHA" in
  "" | 0000000000000000000000000000000000000000) ;;
  *)
    # Revision 12 (spec 024 3.6): only a readable base without the policy is
    # the adoption. A base that does not resolve to a commit (a shallow or
    # failed fetch, a force-pushed `before`, a bad ref) refuses, and the
    # candidate's policy never judges in its place.
    if ! git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null; then
      stop "cannot read the base commit ${BASE_SHA}; the policy is never taken from the candidate in its place"
    fi
    if git cat-file -e "${BASE_SHA}:${POLICY}" 2>/dev/null; then
      git show "${BASE_SHA}:${POLICY}" > "$work/policy.json"
      trusted=yes
    fi
    ;;
esac
if [ "$trusted" = yes ]; then
  say "policy: read at the base ${BASE_SHA}"
else
  if [ ! -f "$POLICY" ]; then
    stop "no policy at the base and none in the candidate (${POLICY})"
  fi
  cp "$POLICY" "$work/policy.json"
  say "policy: the base carries none, so the candidate's is read; this pull request adopts the gate and is an authority change"
fi

# Revision 40 (spec 140 section 3.4): the supply-chain selection, read from the
# policy at the base. A base policy with no supplyChain member reads as cargo,
# and so does the adoption, whose base carries no policy to say none.
supply_chain=cargo
if [ "$trusted" = yes ]; then
  supply_chain="$(jq -r '.parameters.supplyChain.kind? // "cargo"' "$work/policy.json" 2> /dev/null || echo cargo)"
fi
if [ "$supply_chain" = none ]; then
  say "supply-chain: off (ci.supply_chain is none in the policy at the base); no dependency check judged this change"
fi

if ! jq -e --arg e "$EVENT_NAME" '.jobs | to_entries | all(.value | has($e))' "$work/policy.json" > /dev/null; then
  stop "the policy states no rule for event '${EVENT_NAME}'"
fi

pattern="$(jq -r '.review.release_branch_pattern // ""' "$work/policy.json")"
release_candidate=no
if [ -n "$pattern" ] && [ -n "$HEAD_REF" ]; then
  # shellcheck disable=SC2053
  if [[ "$HEAD_REF" == $pattern ]]; then
    release_candidate=yes
  fi
fi

review_result="$(printf '%s' "$NEEDS_JSON" | jq -r '.["ai-review"].outputs.result // ""')"
# Revision 26 (spec 068): true only when the review job read a review note for
# this head naming every finding, each low and other.
review_answered="$(printf '%s' "$NEEDS_JSON" | jq -r '.["ai-review"].outputs.answered // ""')"

# Revision 49: what the coupling step said of a waiver in this run.
waiver="$(printf '%s' "$NEEDS_JSON" | jq -r '.governance.outputs.waiver // ""')"

# The authority set is the base's, and the candidate's changes are read from
# its fork point: three dots, as coupling reads them. Two would also list
# what the base changed after the branch was cut, which is not this
# candidate's authority change.
authority=no
if [ "$trusted" = yes ]; then
  {
    jq -r '.files[].path, (.parameters.authored_content // empty), (.parameters.code.script // empty), (.parameters.bumpLabels // empty)' "$work/policy.json"
    echo "$POLICY"
  } | sort -u > "$work/authority-set"
  # Revision 49: a move is a deletion and an addition, and a name outside
  # ASCII is itself. A name git still quotes (a control character, a quote or
  # a backslash) matches no pattern here, so it asks for the owner too.
  git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "${BASE_SHA}...${HEAD_SHA}" | sort -u > "$work/changed"
  {
    comm -12 "$work/authority-set" "$work/changed"
    grep '^scripts/statecraft/' "$work/changed" || true
    # Revision 6: every workflow file, rendered or not. A workflow the
    # profile does not render could otherwise report a check named ci-gate.
    grep '^\.github/workflows/' "$work/changed" || true
    grep '^"' "$work/changed" || true
  } | sort -u > "$work/touched"
  if [ -s "$work/touched" ]; then
    authority=yes
  fi
fi

# Revision 12 (spec 024): the specs this candidate ratifies, read from the
# two trees without spec-spine and without any job's claim.
status_at() {
  if git cat-file -e "$1:$2" 2> /dev/null; then
    git show "$1:$2" > "$work/status-spec.md"
    awk 'NR == 1 && $0 != "---" { done = 1 } NR > 1 && $0 == "---" { done = 1 }
      !done && NR > 1 && /^status:/ { sub(/^status:[[:space:]]*/, ""); gsub(/["\047]/, ""); sub(/[[:space:]]+$/, ""); print; done = 1 }' \
      "$work/status-spec.md"
  fi
}
# Revision 49: plain_spec <commit> <path>: the file is absent there, or a
# regular file whose front matter is in the one form this gate and spec-spine
# read alike: each line at the margin is `key: value` with a plain key said
# once, a list item, a comment or blank. YAML has other ways to say `status`,
# and a reader of lines cannot know them all, so any other form asks for the
# owner, as a ratification does.
plain_spec() {
  local entry
  entry="$(git ls-tree --full-tree "$1" -- ":(literal)$2")"
  case "$entry" in "") return 0 ;; "100644 blob "* | "100755 blob "*) ;; *) return 1 ;; esac
  git show "$1:$2" > "$work/plain-spec.md"
  awk 'NR == 1 { if ($0 != "---") bad = 1; next }
    $0 == "---" { closed = 1; exit }
    /\r/ { bad = 1 }
    /^[a-z_]+:( |$)/ {
      k = $0; sub(/:.*/, "", k); if (seen[k]++) bad = 1
      if (k == "status" || k == "implementation") { v = $0; sub(/^[a-z_]+: */, "", v); sub(/ +$/, "", v); if (v !~ /^("[a-z-]+"|[a-z-]+|n\/a)$/) bad = 1 }
      next
    }
    /^ / || /^- / || /^#/ || $0 == "" { next }
    { bad = 1 }
    END { exit (bad || !closed || !seen["status"]) ? 1 : 0 }' "$work/plain-spec.md"
}
ratification=no
: > "$work/ratified"
case "$BASE_SHA" in
  "" | 0000000000000000000000000000000000000000) ;;
  *)
    git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "${BASE_SHA}...${HEAD_SHA}" > "$work/changed-all"
    while IFS= read -r path; do
      case "$path" in spec.md | */spec.md) ;; *) continue ;; esac
      after="$(status_at "$HEAD_SHA" "$path")"
      before="$(status_at "$BASE_SHA" "$path")"
      if [ "$after" = approved ] && [ "$before" != approved ]; then
        printf '%s (%s -> approved)\n' "$path" "${before:-absent}" >> "$work/ratified"
      elif ! plain_spec "$HEAD_SHA" "$path"; then
        printf '%s (its front matter is not in the plain form, so what it approves cannot be read)\n' "$path" >> "$work/ratified"
      fi
    done < "$work/changed-all"
    if [ -s "$work/ratified" ]; then
      ratification=yes
    fi
    ;;
esac

# Revision 38 (spec 133): the specs this candidate moves to complete, read
# from the two trees as a ratification is, without spec-spine and without any
# job's claim. Who completes a spec is the project's committed completion
# policy (spec 085 section 3.2): the member project.review.completion of the
# declaration, read at the base and never from the candidate. Only the word
# `delivery` leaves a move to complete to delivery and the review; an absent
# declaration or member, and any other value, is `owner`, so a base the gate
# cannot read as `delivery` keeps the rule.
DECLARATION=.statecraft/environment.json
completion_policy_at() {
  local word=""
  if git cat-file -e "$1:${DECLARATION}" 2> /dev/null; then
    git show "$1:${DECLARATION}" > "$work/declaration.json"
    word="$(jq -r '.project.review.completion // "" | if type == "string" then . else "" end' "$work/declaration.json" 2> /dev/null || true)"
  fi
  # Revision 47 (spec 166): `review` is read too; `platform` is reserved, and
  # it and every other word are `owner`.
  case "$word" in delivery | review) echo "$word" ;; *) echo owner ;; esac
}
implementation_at() {
  if git cat-file -e "$1:$2" 2> /dev/null; then
    git show "$1:$2" > "$work/implementation-spec.md"
    awk 'NR == 1 && $0 != "---" { done = 1 } NR > 1 && $0 == "---" { done = 1 }
      !done && NR > 1 && /^implementation:/ { sub(/^implementation:[[:space:]]*/, ""); gsub(/["\047]/, ""); sub(/[[:space:]]+$/, ""); print; done = 1 }' \
      "$work/implementation-spec.md"
  fi
}
completion=no
completion_policy=owner
head_policy=owner
policy_change=no
: > "$work/completed"
case "$BASE_SHA" in
  "" | 0000000000000000000000000000000000000000) ;;
  *)
    completion_policy="$(completion_policy_at "$BASE_SHA")"
    while IFS= read -r path; do
      case "$path" in spec.md | */spec.md) ;; *) continue ;; esac
      after="$(implementation_at "$HEAD_SHA" "$path")"
      before="$(implementation_at "$BASE_SHA" "$path")"
      if [ "$after" = complete ] && [ "$before" != complete ]; then
        printf '%s (%s -> complete)\n' "$path" "${before:-absent}" >> "$work/completed"
      fi
    done < "$work/changed-all"
    # The policy itself (revision 47, spec 166 section 3.5): a head that
    # declares a policy neither `owner` nor the base's loosens a rule, so it
    # is the owner's act whatever the base's policy; a change to `owner`
    # needs no one.
    if grep -qxF "$DECLARATION" "$work/changed-all"; then
      head_policy="$(completion_policy_at "$HEAD_SHA")"
      if [ "$head_policy" != owner ] && [ "$head_policy" != "$completion_policy" ]; then
        printf '%s (project.review.completion: %s -> %s)\n' "$DECLARATION" "$completion_policy" "$head_policy" >> "$work/completed"
        policy_change=yes
      fi
    fi
    if [ -s "$work/completed" ] && { [ "$completion_policy" = owner ] || [ "$policy_change" = yes ]; }; then
      completion=yes
    fi
    ;;
esac

# Revision 39 (spec 134): under the completion policy `delivery`, the one move
# to complete the gate asks nothing for is the completion commit `land open`
# makes (spec 085 section 3.4), read from the commits: the head has one
# parent, which is not the fork point; it changes one specs/<id>/spec.md, in
# the one implementation line of its front matter, and otherwise only paths
# under the derived directory the fork point declares; its message is land
# open's; the spec is approved and pending or in-progress at the fork point;
# and the commits under it move no spec's status or implementation. On a pull
# request the body must also carry land open's Statecraft-Completion line
# naming the head. This is a shape, not an attribution: nothing here can tell
# a hand-made commit of this shape from a delivery's.
derived_dir_at() {
  local declared dir=.derived
  if git cat-file -e "$1:spec-spine.toml" 2> /dev/null; then
    git show "$1:spec-spine.toml" > "$work/layout.toml"
    declared="$(awk '
      /^[ \t]*\[/ { t = $0; gsub(/[ \t]/, "", t); sub(/#.*/, "", t); table = t; next }
      !seen && table == "[layout]" && /^[ \t]*derived_dir[ \t]*=[ \t]*"[^"]*"[ \t]*(#.*)?$/ {
        v = $0; sub(/^[^"]*"/, "", v); sub(/".*$/, "", v); print "=" v; seen = 1
      }' "$work/layout.toml")"
    if [ -n "$declared" ]; then dir="${declared#=}"; fi
  fi
  case "$dir" in
    "" | /* | *[!abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._/-]*) return 1 ;;
  esac
  case "/$dir/" in */../*) return 1 ;; esac
  printf '%s\n' "${dir%/}"
}
# completion_commit <fork> <head>: 0 when <head> is a completion commit as
# spec 085 section 3.4 builds one, over delivered commits that move no
# lifecycle. Otherwise 1, and shape_why names the first thing that is not.
completion_commit() {
  local fork="$1" head="$2" parent extra derived path spec="" other="" id added removed
  shape_why=""
  read -r _ parent extra <<< "$(git rev-list --parents -n 1 "$head")"
  if [ -z "$parent" ] || [ -n "$extra" ]; then
    shape_why="its head does not have exactly one parent"
    return 1
  fi
  if [ "$parent" = "$fork" ]; then
    shape_why="its head is its only commit, so no delivered commit lies under it"
    return 1
  fi
  if ! derived="$(derived_dir_at "$fork")"; then
    shape_why="the derived directory the base declares in spec-spine.toml is not one the gate reads"
    return 1
  fi
  git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$parent" "$head" > "$work/shape-paths"
  while IFS= read -r path; do
    case "$path" in
      "$derived"/*) ;;
      specs/*/spec.md) if [ -z "$spec" ]; then spec="$path"; else other="$path"; fi ;;
      *) other="$path" ;;
    esac
  done < "$work/shape-paths"
  id="${spec#specs/}"
  id="${id%/spec.md}"
  case "$id" in */*) other="$spec" ;; esac
  if [ -n "$other" ]; then
    shape_why="its head commit changes ${other}, which is neither the one spec it completes nor under ${derived}/"
    return 1
  fi
  if [ -z "$spec" ]; then
    shape_why="its head commit changes no specs/<id>/spec.md"
    return 1
  fi
  if [ "$(git log -1 --format=%B "$head")" != "statecraft: ${id} implementation complete" ]; then
    shape_why="its head commit's message is not 'statecraft: ${id} implementation complete'"
    return 1
  fi
  git diff --no-renames --ignore-submodules=none --numstat "$parent" "$head" -- "$spec" > "$work/shape-numstat"
  read -r added removed _ < "$work/shape-numstat" || true
  if [ "${added:-} ${removed:-}" = "1 1" ]; then
    git show "$parent:$spec" > "$work/shape-before"
    git show "$head:$spec" > "$work/shape-after"
  else
    : > "$work/shape-before"
    : > "$work/shape-after"
  fi
  if [ "$(awk 'NR == FNR { was[FNR] = $0; next } $0 != was[FNR] { n++; ok = (was[FNR] ~ /^implementation:/ && ($0 == "implementation: complete" || $0 == "implementation: complete\r")) } END { if (n == 1 && ok) print "one" }' "$work/shape-before" "$work/shape-after")" != one ] \
    || [ "$(awk 'NR == 1 && $0 != "---" { done = 1 } NR > 1 && $0 == "---" { done = 1 } !done && NR > 1 && /^implementation:/ { n++ } END { print n + 0 }' "$work/shape-before")" != 1 ] \
    || [ "$(implementation_at "$parent" "$spec")" = complete ] || [ "$(implementation_at "$head" "$spec")" != complete ]; then
    shape_why="its head commit changes more of ${spec} than the one implementation line of its front matter"
    return 1
  fi
  case "$(status_at "$fork" "$spec") $(implementation_at "$fork" "$spec")" in
    "approved pending" | "approved in-progress") ;;
    *)
      shape_why="${spec} is not approved and pending or in-progress where the candidate forks from the base"
      return 1 ;;
  esac
  git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$fork" "$parent" > "$work/shape-delivered"
  while IFS= read -r path; do
    case "$path" in spec.md | */spec.md) ;; *) continue ;; esac
    if [ "$(status_at "$fork" "$path")" != "$(status_at "$parent" "$path")" ] \
      || [ "$(implementation_at "$fork" "$path")" != "$(implementation_at "$parent" "$path")" ]; then
      shape_why="the commits under its head change the status or implementation of ${path}"
      return 1
    fi
  done < "$work/shape-delivered"
}
# completion_line <head>: 0 when the pull request's body, read from the
# runner's event record and never printed, carries land open's line naming
# <head> as the completion commit (spec 085 section 3.5).
completion_line() {
  local event="${GITHUB_EVENT_PATH:-}"
  shape_why="the pull request's body carries no Statecraft-Completion line naming its head as a delivery's completion commit"
  if [ -z "$event" ] || [ ! -f "$event" ]; then return 1; fi
  if ! jq -r '.pull_request.body // "" | gsub("\r"; "")' "$event" > "$work/pr-body" 2> /dev/null; then return 1; fi
  if ! grep -Eqx "Statecraft-Completion: delivery [^ ]+ commit $1" "$work/pr-body"; then return 1; fi
  shape_why=""
}
delivered=no
shape_why=""
if [ "$completion_policy" = delivery ] && [ "$policy_change" = no ] && [ -s "$work/completed" ]; then
  case "$EVENT_NAME" in
    pull_request)
      if completion_commit "$(git merge-base "$BASE_SHA" "$HEAD_SHA")" "$HEAD_SHA" && completion_line "$HEAD_SHA"; then
        delivered=yes
      else
        completion=yes
        say "completion: the candidate is not land open's completion commit (spec 085 section 3.4): ${shape_why}"
      fi
      ;;
    merge_group)
      # Decided below, once the record of the entry's pull request is read.
      completion=queued ;;
  esac
fi

# Revision 47 (spec 166 section 3.2): under the completion policy `review`, a
# move to complete needs nothing more on a pull request whose ai-review job of
# this run ended success with the result no-findings. Any other verdict
# (findings, answered or not, a skipped class, no result) puts it under the
# owner's rule. In the queue it is decided below, from the review recorded for
# the entry's pull request at its head.
reviewed=""
if [ "$completion_policy" = review ] && [ "$policy_change" = no ] && [ -s "$work/completed" ]; then
  case "$EVENT_NAME" in
    pull_request)
      review_job="$(printf '%s' "$NEEDS_JSON" | jq -r '.["ai-review"].result // ""')"
      if [ "$review_job" = success ] && [ "$review_result" = no-findings ]; then
        reviewed="the AI review of this run returned no-findings"
      else
        completion=yes
        say "completion: under the completion policy review the AI review of this run did not end success with no-findings (job '${review_job:-absent}', result '${review_result:-none}'), so the owner exception decides (spec 166)"
      fi
      ;;
    merge_group)
      completion=queued-review ;;
  esac
fi

# Revision 37 (spec 119): what the owner signs, and how it is found. The
# statement is four lines, each ended by a newline:
#
#   statecraft reserved act v1
#   repository: <owner>/<name>
#   pull-request: <number>
#   head: <the 40-character head commit>
#
# signed with `ssh-keygen -Y sign -n statecraft-reserved-act`. A new head is
# another statement, so a push leaves every earlier signature verifying
# nothing.
SIGN_NAMESPACE=statecraft-reserved-act
SIGNER_RE='^(ssh-ed25519|sk-ssh-ed25519@openssh\.com|ecdsa-sha2-nistp(256|384|521)|sk-ecdsa-sha2-nistp256@openssh\.com|ssh-rsa) [A-Za-z0-9+/]+={0,2}$'
SIGNATURES_READ=100

# Revision 41 (spec 141 section 3.3): the one option an entry may carry, the
# word and one space, and only before a security key. It is never written to
# the allowed-signers file: OpenSSH refuses it there, and checks neither flag
# of a security-key signature, so the gate reads the flags itself.
VERIFY_REQUIRED='verify-required '
SECURITY_KEY_RE='^sk-(ssh-ed25519|ecdsa-sha2-nistp256)@openssh\.com '

# sk_flags <armored signature file>: 0, with flags set to the flags byte of
# the security-key signature in it; otherwise 1, and flags_why says where
# the blob ends. The blob is the six bytes SSHSIG, a 32-bit version, then
# the public key, namespace, reserved and hash-algorithm strings (each a
# 32-bit length and its bytes), then the signature string; inside that, the
# signature type and the signature, each a string, and then the flags. Every
# length is checked against what is left before it is used.
sk_flags() {
  local hex pos end len total n
  flags=""
  flags_why=""
  if ! sed -e '/^-----BEGIN SSH SIGNATURE-----$/d' -e '/^-----END SSH SIGNATURE-----$/d' "$1" | tr -d ' \t\r\n' > "$work/blob.b64" \
    || ! { base64 -d < "$work/blob.b64" > "$work/blob" 2> /dev/null || base64 -D < "$work/blob.b64" > "$work/blob" 2> /dev/null; } \
    || ! hex="$(od -An -v -tx1 "$work/blob" | tr -d ' \n')"; then
    flags_why="its blob is not base64"
    return 1
  fi
  total="${#hex}"
  if [[ ! "$hex" =~ ^[0-9a-f]*$ ]] || [ "$total" -lt 20 ] || [ "${hex:0:12}" != 535348534947 ]; then
    flags_why="its blob ends before the flags byte (it is not an SSHSIG blob)"
    return 1
  fi
  pos=20
  end="$total"
  # Five strings of the blob, the fifth being the signature, which is
  # entered and not skipped; then the two strings inside it.
  for n in 1 2 3 4 5 6 7; do
    if [ $((pos + 8)) -gt "$end" ]; then
      flags_why="its blob ends before the flags byte"
      return 1
    fi
    len=$((16#${hex:pos:8}))
    pos=$((pos + 8))
    if [ $((pos + 2 * len)) -gt "$end" ]; then
      flags_why="a length in its blob runs past its end"
      return 1
    fi
    if [ "$n" -eq 5 ]; then
      end=$((pos + 2 * len))
    else
      pos=$((pos + 2 * len))
    fi
  done
  if [ $((pos + 2)) -gt "$end" ]; then
    flags_why="its blob ends before the flags byte"
    return 1
  fi
  flags=$((16#${hex:pos:2}))
}

# flags_admit <fingerprint> <armored signature file>: 0 when the signature,
# which ssh-keygen verified as that key's, is admitted. A key that is not a
# security key has no flags and is admitted as spec 119 admits it. A
# security key's signature needs user presence (0x01) and, when the key is
# marked verify-required, user verification (0x04). Otherwise 1, and
# flags_why says why. The key is found by its fingerprint among the pinned
# ones; a signature whose key the gate cannot find is not admitted.
flags_admit() {
  local fingerprint="$1" marked key found="" one
  flags_why=""
  while IFS=' ' read -r marked key; do
    printf '%s\n' "$key" > "$work/one-key"
    one="$(ssh-keygen -l -E sha256 -f "$work/one-key" 2> /dev/null | awk '{ print $2 }')" || one=""
    if [ -n "$one" ] && [ "$one" = "$fingerprint" ]; then
      found=yes
      break
    fi
  done < "$work/signer-keys"
  if [ -z "$found" ]; then
    flags_why="the key ssh-keygen reported is not one the gate can find among the pinned keys"
    return 1
  fi
  if [[ ! "$key" =~ $SECURITY_KEY_RE ]]; then
    return 0
  fi
  if ! sk_flags "$2"; then
    flags_why="a security-key signature verified and is not admitted: ${flags_why}"
    return 1
  fi
  if [ $((flags & 1)) -eq 0 ]; then
    flags_why="a security-key signature verified and is not admitted: its flags do not have user presence (0x01)"
    return 1
  fi
  if [ "$marked" = verify-required ] && [ $((flags & 4)) -eq 0 ]; then
    flags_why="a signature by a key pinned verify-required verified and is not admitted: its flags do not have user verification (0x04)"
    return 1
  fi
  return 0
}

# Revision 50 (spec 169 section 3.3.1): the prefixes the content digest
# excludes, exactly spec 145's derived prefixes as the review reads them at
# <base>: the [layout] derived_dir of spec-spine.toml (.derived when none is
# declared) and the outputDir of the request each `reference check` entry of
# parameters.extraChecks in the policy at <base> names, each admitted by spec
# 145's guard. Nothing is read from the candidate. One prefix per line in
# $work/digest-excludes, and what was not excluded and why in
# $work/digest-notes.
DEFAULT_CONTEXT_PATHS='AGENTS.md .statecraft/AGENTS.md .statecraft/REVIEW.md REVIEW.md standards/spec/constitution.md standards/spec/contract.md'
plain_prefix_refusal() {
  local p="$1" seg
  case "$p" in
    "") echo "is empty"; return ;;
    .) echo "is the whole tree"; return ;;
    /*) echo "is absolute"; return ;;
  esac
  if ! LC_ALL=C bash -c '[[ "$1" =~ ^[A-Za-z0-9_./-]+$ ]]' _ "$p"; then
    echo "contains a character outside letters, digits, \`.\`, \`_\`, \`-\` and \`/\`"
    return
  fi
  local IFS=/
  for seg in ${p%/}; do
    case "$seg" in
      "") echo "has an empty segment"; return ;;
      . | ..) echo "has a \`.\` or \`..\` segment"; return ;;
    esac
  done
  case "${p%/}" in */ | *//*) echo "has an empty segment"; return ;; esac
}
# under <a> <b>: 0 when a equals b or lies inside it.
under() {
  case "${1%/}/" in "${2%/}"/*) return 0 ;; esac
  return 1
}
# overlaps <a> <b>: 0 when a equals b, contains it or lies inside it.
overlaps() {
  under "$1" "$2" || under "$2" "$1"
}
# digest_prefix <value> <source> <request>: exclude it, or say why not.
digest_prefix() {
  local value="$1" source="$2" request="$3" why="" p c
  why="$(plain_prefix_refusal "$value")"
  if [ -z "$why" ]; then
    value="${value%/}"
    for p in specs standards .github .claude scripts AGENTS.md REVIEW.md spec-spine.toml "$POLICY" ${request:+"$request"}; do
      if overlaps "$value" "$p"; then why="covers or lies inside the protected path ${p}"; break; fi
    done
  fi
  if [ -z "$why" ] && overlaps "$value" .statecraft; then
    if ! under "$value" .statecraft; then
      why="covers the .statecraft/ area"
    elif [ -z "$digest_derived" ] || ! under "$value" "$digest_derived"; then
      why="lies inside the .statecraft/ area outside its derived directory"
    fi
  fi
  if [ -z "$why" ]; then
    while IFS= read -r c; do
      if overlaps "$value" "$c"; then why="covers or lies inside the governance context document ${c}"; break; fi
    done < "$work/digest-context"
  fi
  if [ -n "$why" ]; then
    printf '%s (%s) %s\n' "$value" "$source" "$why" >> "$work/digest-notes"
    return
  fi
  if ! grep -qxF -- "$value" "$work/digest-excludes"; then
    printf '%s\n' "$value" >> "$work/digest-excludes"
  fi
}
digest_excludes() {
  local at="$1" declared declared_derived=.derived request entry mode oid out_dir source why c policy_at=no
  : > "$work/digest-excludes"
  : > "$work/digest-notes"
  : > "$work/digest-context"
  for c in $DEFAULT_CONTEXT_PATHS; do printf '%s\n' "$c" >> "$work/digest-context"; done
  if git cat-file -e "${at}:${POLICY}" 2> /dev/null && git show "${at}:${POLICY}" > "$work/digest-policy.json" 2> /dev/null \
    && jq -e 'type == "object"' "$work/digest-policy.json" > /dev/null 2>&1; then
    policy_at=yes
    jq -r '(.review.context_paths // []) | if type == "array" then .[] | select(type == "string") else empty end' \
      "$work/digest-policy.json" >> "$work/digest-context" 2> /dev/null || true
  fi
  digest_derived=""
  if git cat-file -e "${at}:spec-spine.toml" 2> /dev/null; then
    declared="$(git show "${at}:spec-spine.toml" 2> /dev/null | awk '
      /^[ \t]*\[/ { t = $0; gsub(/[ \t]/, "", t); sub(/#.*/, "", t); table = t; next }
      !seen && table == "[layout]" && /^[ \t]*derived_dir[ \t]*=[ \t]*"[^"]*"[ \t]*(#.*)?$/ {
        v = $0; sub(/^[^"]*"/, "", v); sub(/".*$/, "", v); print "=" v; seen = 1
      }')"
    if [ -n "$declared" ]; then declared_derived="${declared#=}"; fi
  fi
  if [ -z "$(plain_prefix_refusal "$declared_derived")" ]; then
    digest_derived="${declared_derived%/}"
  fi
  digest_prefix "$declared_derived" "spec-spine.toml derived_dir" ""
  if [ "$policy_at" = yes ]; then
    jq -r '.parameters.extraChecks // [] | if type == "array" then .[] | select(type == "object" and (keys == ["request", "verb"]) and (.verb == "reference check") and (.request | type == "string")) | .request else empty end' \
      "$work/digest-policy.json" 2> /dev/null > "$work/digest-requests" || : > "$work/digest-requests"
    while IFS= read -r request; do
      [ -n "$request" ] || continue
      source="reference export ${request}"
      why="$(plain_prefix_refusal "$request")"
      if [ -n "$why" ]; then
        printf 'the request %s (%s) %s\n' "$request" "$source" "$why" >> "$work/digest-notes"
        continue
      fi
      entry="$(git ls-tree --full-tree "$at" -- "$request" 2> /dev/null | awk -F '\t' -v p="$request" '$2 == p { print $1 }')"
      mode=""
      oid=""
      read -r mode _ oid <<< "$entry" || true
      case "$mode" in
        100644 | 100755) ;;
        *)
          printf 'the request %s (%s) is not a regular file at the base\n' "$request" "$source" >> "$work/digest-notes"
          continue ;;
      esac
      out_dir="$(git cat-file blob "$oid" 2> /dev/null | jq -r 'if type == "object" and (.outputDir | type == "string") then "=" + .outputDir else empty end' 2> /dev/null)" || out_dir=""
      if [ -z "$out_dir" ]; then
        printf 'the request %s (%s) is not JSON with a string outputDir\n' "$request" "$source" >> "$work/digest-notes"
        continue
      fi
      digest_prefix "${out_dir#=}" "$source" "$request"
    done < "$work/digest-requests"
  fi
}

# content_digest <base> <from> <to>: 0, with digest set to the change's
# content digest (spec 169 section 3.3), the SHA-256 of the -U0 diff from
# <from> to <to> without the prefixes excluded at <base>, each file section's
# index lines dropped and hunk headers reduced to @@, the sections sorted
# bytewise and joined; no whitespace is normalised. Otherwise 1.
content_digest() {
  local at="$1" from="$2" to="$3" n i hex p
  local -a pathspec=(-- .)
  digest=""
  digest_excludes "$at"
  while IFS= read -r p; do pathspec+=(":(exclude)${p}"); done < "$work/digest-excludes"
  if ! GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null git -c core.quotePath=true \
    -c diff.noprefix=false -c diff.mnemonicPrefix=false -c diff.relative=false \
    diff --no-ext-diff --no-textconv --no-renames --ignore-submodules=none --binary --full-index \
    --no-color -U0 "$from" "$to" "${pathspec[@]}" > "$work/digest-diff" 2> /dev/null; then
    return 1
  fi
  rm -rf "$work/digest-sections"
  mkdir "$work/digest-sections"
  # One file per section; the diff carries no NUL byte, and every line it
  # writes is LF-terminated, so each is written back with its LF.
  if ! n="$(LC_ALL=C awk -v dir="$work/digest-sections" '
      /^diff --git / { if (out != "") close(out); k++; out = dir "/" k }
      out == "" { next }
      /^index / { next }
      /^@@ / { print "@@" > out; next }
      { print > out }
      END { print k + 0 }' "$work/digest-diff")"; then
    return 1
  fi
  : > "$work/digest-order"
  i=1
  while [ "$i" -le "$n" ]; do
    # Hex keeps the order bytewise: two digits per byte, and a section that
    # is a prefix of another sorts first in both.
    hex="$(od -An -v -tx1 "$work/digest-sections/$i" | tr -d ' \n')"
    printf '%s %s\n' "$hex" "$i" >> "$work/digest-order"
    i=$((i + 1))
  done
  LC_ALL=C sort "$work/digest-order" | while read -r _ i; do cat "$work/digest-sections/$i"; done > "$work/digest-input"
  digest="$(sha256sum < "$work/digest-input" | cut -d' ' -f1)"
  [[ "$digest" =~ ^[0-9a-f]{64}$ ]]
}

# owner_act_v2 <pull request> <base branch> <base> <head>: 0, with
# statement_v2 set to the version 2 statement for the change from the merge
# base of <base> and <head> to <head>, its prefixes read at <base>; otherwise
# 1, and statement_v2 is empty. Every value is the gate's own: REPO, the
# number, the base branch name and the digest it computes.
owner_act_v2() {
  local pr="$1" branch="$2" base="$3" head="$4" from
  statement_v2=""
  v2_why=""
  v2_branch=""
  case "$branch" in
    "" | -* | *[!A-Za-z0-9._/-]*)
      v2_why="the gate cannot read the base branch's name"
      return 1 ;;
  esac
  if ! from="$(git merge-base "$base" "$head" 2> /dev/null)"; then
    v2_why="the head and the base have no merge base"
    return 1
  fi
  if ! content_digest "$base" "$from" "$head"; then
    v2_why="the content digest could not be computed"
    return 1
  fi
  say "owner act v2: content sha256:${digest} over ${from}..${head}"
  if [ -s "$work/digest-notes" ]; then
    say "owner act v2: not excluded from the digest:"
    say "$(sed 's/^/  /' "$work/digest-notes")"
  fi
  v2_branch="$branch"
  statement_v2="$(printf 'statecraft reserved act v2\nrepository: %s\npull-request: %s\nbase: %s\ncontent: sha256:%s\n' "${REPO:-}" "$pr" "$branch" "$digest")"
}

# owner_signed <pull request> <head> [<base branch> <base> [<change head>]]:
# 0 when a
# statecraft-owner-act check run on <head> or a comment of the pull request
# carries an SSH signature, by a key the policy at the base pins, over the
# version 1 statement for that pull request and head or (revision 50, spec
# 169) over the version 2 statement the gate builds for the pull request, the
# base branch and the change to <change head> (<head> when not given); it
# sets signed_by and signed_as. Otherwise 1,
# and signature_why says what is missing. Record and comment text is the
# candidate's side: it is written to files and given to ssh-keygen, and never
# printed. Nothing here writes outside the work directory.
owner_signed() {
  local pr="$1" head="$2" branch="${3:-}" base="${4:-}" change="${5:-$2}" signer count tried i sig statement
  local marked refused="" runs_read=yes
  signed_by=""
  signed_as=""
  signature_why=""
  statement_v2=""
  # One line per pinned entry: a line break inside one is not two keys.
  if ! jq -r '.parameters.ownerSigners // [] | .[] | tostring | gsub("[\r\n]"; "?")' "$work/policy.json" > "$work/signers" 2> /dev/null \
    || [ ! -s "$work/signers" ]; then
    signature_why="the policy at the base pins no owner signer (governance.owner_signers)"
    return 1
  fi
  : > "$work/allowed-signers"
  : > "$work/signer-keys"
  while IFS= read -r signer; do
    # Revision 41: the mark is taken off, and admitted only before a
    # security key. The allowed-signers line is spec 119's, without it.
    marked=bare
    if [ "${signer#"$VERIFY_REQUIRED"}" != "$signer" ]; then
      marked=verify-required
      signer="${signer#"$VERIFY_REQUIRED"}"
      if [[ ! "$signer" =~ $SECURITY_KEY_RE ]]; then
        signature_why="the policy at the base marks verify-required a signer that is not a security key"
        return 1
      fi
    fi
    if [[ ! "$signer" =~ $SIGNER_RE ]]; then
      signature_why="the policy at the base pins a signer that is not a bare SSH public key"
      return 1
    fi
    printf '%s %s\n' "$marked" "$signer" >> "$work/signer-keys"
    printf 'owner namespaces="%s" %s\n' "$SIGN_NAMESPACE" "$signer" >> "$work/allowed-signers"
  done < "$work/signers"
  case "$pr" in
    "" | *[!0-9]*)
      signature_why="the gate cannot read the pull request's number"
      return 1 ;;
  esac
  if ! command -v ssh-keygen > /dev/null 2>&1; then
    signature_why="ssh-keygen is not on this runner, so no signature can be verified"
    return 1
  fi
  printf 'statecraft reserved act v1\nrepository: %s\npull-request: %s\nhead: %s\n' "${REPO:-}" "$pr" "$head" > "$work/statement"
  # Revision 50: the version 2 statement, when the gate can build it.
  : > "$work/statement-v2"
  if [ -n "$base" ] && owner_act_v2 "$pr" "$branch" "$base" "$change"; then
    printf '%s\n' "$statement_v2" > "$work/statement-v2"
  elif [ -n "$base" ]; then
    say "owner act v2: no version 2 statement: ${v2_why}"
  fi
  # The records first: each statecraft-owner-act check run on the head, the
  # newest first, read only for its output text. Its conclusion, title and
  # source are never read. A head whose runs cannot be read leaves the
  # comments to decide.
  : > "$work/records"
  if gh api "repos/${REPO:-}/commits/${head}/check-runs?check_name=statecraft-owner-act&per_page=100" > "$work/check-runs.json" 2> /dev/null; then
    if ! jq -r '[.check_runs[]? | select(.name == "statecraft-owner-act")] | sort_by(.id) | reverse | .[] | (.output.text // "" | tostring) + "\n"' \
      "$work/check-runs.json" > "$work/records" 2> /dev/null; then
      : > "$work/records"
      runs_read=no
    fi
  else
    runs_read=no
  fi
  if ! gh api --paginate "repos/${REPO:-}/issues/${pr}/comments" --jq '.[].body' > "$work/comments" 2> /dev/null; then
    signature_why="the comments of pull request #${pr} could not be read"
    return 1
  fi
  # Each armored block becomes one file; the awk reads every line. The
  # records' blocks keep their order, newest first; the comments' are
  # numbered oldest first and listed newest first.
  rm -f "$work"/signature.* "$work"/record-signature.*
  local extract='
      { sub(/\r$/, ""); sub(/^[ \t]+/, ""); sub(/[ \t]+$/, "") }
      $0 == "-----BEGIN SSH SIGNATURE-----" { n++; out = dir "/" prefix n; printf "" > out; open = 1 }
      open { print >> out }
      open && $0 == "-----END SSH SIGNATURE-----" { close(out); open = 0 }
      END { print n + 0 }'
  local records
  if ! records="$(awk -v dir="$work" -v prefix=record-signature. "$extract" "$work/records")" \
    || ! count="$(awk -v dir="$work" -v prefix=signature. "$extract" "$work/comments")"; then
    signature_why="the comments and records of pull request #${pr} could not be searched"
    return 1
  fi
  : > "$work/candidates"
  i=1
  while [ "$i" -le "$records" ]; do printf '%s\n' "$work/record-signature.$i" >> "$work/candidates"; i=$((i + 1)); done
  i="$count"
  while [ "$i" -ge 1 ]; do printf '%s\n' "$work/signature.$i" >> "$work/candidates"; i=$((i - 1)); done
  # A bounded number: a signature is posted after the head or change it
  # names, so the newest are read.
  tried=0
  while IFS= read -r sig && [ "$tried" -lt "$SIGNATURES_READ" ]; do
    tried=$((tried + 1))
    for statement in "$work/statement-v2" "$work/statement"; do
      [ -s "$statement" ] || continue
      if ssh-keygen -Y verify -f "$work/allowed-signers" -I owner -n "$SIGN_NAMESPACE" \
        -s "$sig" < "$statement" > "$work/verified" 2> /dev/null; then
        signed_by="$(sed -n 's/.* key \(SHA256:[A-Za-z0-9+\/]*\).*/\1/p' "$work/verified")"
        # Revision 41: ssh-keygen has said whose signature it is, and says
        # nothing of a security key's flags.
        if ! flags_admit "$signed_by" "$sig"; then
          [ -n "$refused" ] || refused="$flags_why"
          signed_by=""
          continue
        fi
        if [ "$statement" = "$work/statement-v2" ]; then signed_as=v2; else signed_as=v1; fi
        return 0
      fi
    done
  done < "$work/candidates"
  local runs="; the head's statecraft-owner-act check runs carry ${records}"
  if [ "$runs_read" = no ]; then runs="; the head's statecraft-owner-act check runs could not be read"; fi
  if [ -n "$refused" ]; then
    signature_why="its comments carry ${count} SSH signature(s) and none is admitted for this head: ${refused}${runs}"
    return 1
  fi
  signature_why="its comments carry ${count} SSH signature(s) and none verifies against a pinned owner key for this head${runs}"
  return 1
}

# What the owner runs to admit a head, printed when the signature is missing.
# Every value is the gate's own: the repository, a number and a commit name.
signing_help() {
  say "owner signature: the owner signs this head and posts the signature as a comment, before approving the exception or re-running this job:"
  say "  printf 'statecraft reserved act v1\\nrepository: %s\\npull-request: %s\\nhead: %s\\n' '${REPO:-}' '$1' '$2' | ssh-keygen -Y sign -n ${SIGN_NAMESPACE} -f OWNER_PRIVATE_KEY_FILE | gh pr comment $1 --repo '${REPO:-}' --body-file -"
  # Revision 50 (spec 169): or the change, which a rebase that keeps it keeps.
  if [ -n "$statement_v2" ]; then
    say "owner signature: or the owner signs this change (version 2), which survives a rebase that leaves the digest unchanged:"
    say "  printf 'statecraft reserved act v2\\nrepository: %s\\npull-request: %s\\nbase: %s\\ncontent: sha256:%s\\n' '${REPO:-}' '$1' '${v2_branch}' '${digest}' | ssh-keygen -Y sign -n ${SIGN_NAMESPACE} -f OWNER_PRIVATE_KEY_FILE | gh pr comment $1 --repo '${REPO:-}' --body-file -"
  fi
}

blocked=0
recorded=no
post_merge=no
exception_required=no
block() {
  say "BLOCK: $*"
  blocked=1
}

# Revision 3: the review recorded for a merge-queue entry's pull request.
# Sets pr, pr_head, pr_ref, recorded_result and recorded_exception, or blocks
# with the reason and returns 1. Nothing here writes.
# Revision 49: runs are asked for without GitHub's `status` filter, whose index
# can leave out a run that GitHub itself lists as completed; each run's own
# `status` is read instead.
recorded_review() {
  pr="$(printf '%s' "${GROUP_HEAD_REF:-}" | sed -n 's|.*/pr-\([0-9][0-9]*\)-[0-9a-f]*$|\1|p')"
  if [ -z "$pr" ]; then
    block "cannot read the queued pull request's number from '${GROUP_HEAD_REF:-}'"
    return 1
  fi
  if ! gh api "repos/${REPO}/pulls/${pr}" > "$work/pr.json" 2> "$work/pr.err"; then
    block "cannot read pull request #${pr}: $(cat "$work/pr.err")"
    return 1
  fi
  pr_head="$(jq -r '.head.sha // ""' "$work/pr.json")"
  pr_ref="$(jq -r '.head.ref // ""' "$work/pr.json")"
  local run
  run="$(gh api "repos/${REPO}/actions/runs?event=pull_request&head_sha=${pr_head}&per_page=100" 2> /dev/null \
    | jq -r --arg h "$pr_head" '[.workflow_runs[]? | select(.name == "statecraft-ci" and .event == "pull_request" and .head_sha == $h and .status == "completed")] | max_by(.id) | .id // empty' 2> /dev/null || true)"
  if [ -z "$run" ]; then
    block "no recorded review: pull request #${pr} has no completed statecraft-ci run at its head ${pr_head}"
    return 1
  fi
  mkdir -p "$work/record"
  if ! gh run download "$run" --repo "$REPO" --name "statecraft-ai-review-${pr_head}" --dir "$work/record" > /dev/null 2>&1 \
    || [ ! -s "$work/record/ai-review-evidence.json" ]; then
    block "no recorded review: run ${run} of pull request #${pr} carries no evidence record for ${pr_head}"
    return 1
  fi
  if ! jq -e --argjson n "$pr" --arg h "$pr_head" '.subject.pullRequest == $n and .subject.head == $h' "$work/record/ai-review-evidence.json" > /dev/null 2>&1; then
    block "the recorded review names another pull request or head than #${pr} at ${pr_head}"
    return 1
  fi
  recorded_result="$(jq -r '.result // ""' "$work/record/ai-review-evidence.json")"
  gh api "repos/${REPO}/actions/runs/${run}/jobs?per_page=100" > "$work/recorded-jobs.json" 2> /dev/null || echo '{}' > "$work/recorded-jobs.json"
  recorded_exception="$(jq -r '[.jobs[]? | select(.name == "review-exception")][0].conclusion // "absent"' "$work/recorded-jobs.json" 2> /dev/null || echo absent)"
  recorded_gate="$(jq -r '[.jobs[]? | select(.name == "ci-gate")][0].conclusion // "absent"' "$work/recorded-jobs.json" 2> /dev/null || echo absent)"
  say "recorded review: #${pr} at ${pr_head}, run ${run}: ${recorded_result} (exception: ${recorded_exception})"
}

# Revision 24 (spec 067): GitHub fast-forwards the default branch to the head
# of a merge-queue entry that passed, so that entry's run and its ci-gate
# check run sit on the pushed commit. A post-merge push is admitted only by
# that record; a push that bypassed the queue was judged nowhere, and blocks.
# Nothing here writes.
queue_judged() {
  local run gate
  if ! gh api "repos/${REPO:-}/actions/runs?event=merge_group&head_sha=${HEAD_SHA}&per_page=100" > "$work/queue-runs.json" 2> "$work/queue-runs.err"; then
    block "post-merge push: cannot read the merge-queue runs of ${HEAD_SHA}: $(cat "$work/queue-runs.err")"
    return 0
  fi
  run="$(jq -r --arg h "$HEAD_SHA" '[.workflow_runs[]? | select(.name == "statecraft-ci" and .event == "merge_group" and .head_sha == $h and .status == "completed")] | max_by(.id) | .id // empty' "$work/queue-runs.json" 2> /dev/null || true)"
  if [ -z "$run" ]; then
    block "post-merge push: ${HEAD_SHA} is the head of no completed merge-queue run of statecraft-ci, so it was judged nowhere"
    return 0
  fi
  if ! gh api "repos/${REPO:-}/actions/runs/${run}/jobs?per_page=100" > "$work/queue-jobs.json" 2> "$work/queue-jobs.err"; then
    block "post-merge push: cannot read the jobs of merge-queue run ${run}: $(cat "$work/queue-jobs.err")"
    return 0
  fi
  gate="$(jq -r '[.jobs[]? | select(.name == "ci-gate")][0].conclusion // "absent"' "$work/queue-jobs.json" 2> /dev/null || echo unreadable)"
  if [ "$gate" != success ]; then
    block "post-merge push: ci-gate in merge-queue run ${run} at ${HEAD_SHA} ended '${gate}'"
    return 0
  fi
  say "post-merge push: ${HEAD_SHA} passed ci-gate in merge-queue run ${run}; its checks are not re-run on the push"
}

# The required jobs and their rules, read into a file first: a read that
# failed inside a process substitution would be an empty set, and an empty
# set passes (revision 7).
jq -r --arg e "$EVENT_NAME" '.jobs | to_entries[] | select(.value.required) | [.key, .value[$e]] | @tsv' "$work/policy.json" > "$work/required"

while IFS=$'\t' read -r job rule; do
  result="$(printf '%s' "$NEEDS_JSON" | jq -r --arg j "$job" 'if has($j) then .[$j].result else "vanished" end')"
  if [ "$result" = vanished ]; then
    block "required job '${job}' is not in the needs record: it vanished"
    continue
  fi
  if [ "$rule" = rc-exception ] || [ "$rule" = owner-exception ]; then
    exception_rule="$rule"
    case "$review_result" in
      # Revision 48 (spec 173): an unread review needs the owner exception.
      skipped:oversized | skipped:transient)
        if [ "$exception_rule" = owner-exception ] || [ "$release_candidate" = yes ]; then rule=required; else rule=inapplicable; fi ;;
      skipped:*)
        if [ "$release_candidate" = yes ]; then rule=required; else rule=inapplicable; fi ;;
      findings)
        if [ "$exception_rule" = owner-exception ] && [ "$review_answered" != true ]; then rule=required; else rule=inapplicable; fi ;;
      *) rule=inapplicable ;;
    esac
    if [ "$exception_rule" = owner-exception ] && [ "$review_result" = findings ] && [ "$review_answered" = true ]; then
      say "review: findings, every one low and other and answered by a review note for this head (spec 068)"
    fi
    # A findings verdict is the final approver's refusal: only the owner's
    # exception, approved for this run, lets the head through, unless every
    # finding is low and other and answered (revision 26, spec 068).
    if [ "$exception_rule" = owner-exception ] && [ "$review_result" = findings ] && [ "$review_answered" != true ] && [ "$result" != success ]; then
      block "the AI review returned findings and the owner exception '${job}' was not approved for this run (it ended '${result}')"
      continue
    fi
    # Revision 48 (spec 173): name the unread class and the transient remedy.
    # The findings block above reads only the result `findings`, so an
    # unread review that the exception does not admit is blocked here.
    if [ "$exception_rule" = owner-exception ] && [ "$result" != success ]; then
      case "$review_result" in
        skipped:oversized | skipped:transient)
          remedy=""
          if [ "$review_result" = skipped:transient ]; then
            remedy="; re-running the review job is the first remedy: a re-run that reviews the head supersedes the skip; the exception is for a review that keeps failing"
          fi
          block "the AI review was ${review_result} (it never read this change) and the owner exception '${job}' was not approved for this run (it ended '${result}')${remedy}"
          continue ;;
      esac
    fi
    # Revision 5, rule 2: a change to the gate is the owner's, so the
    # exception is required whatever the review said.
    if [ "$authority" = yes ] && [ "$EVENT_NAME" = pull_request ]; then
      if [ "$result" != success ]; then
        block "this candidate changes the authority set and the owner exception '${job}' was not approved for this run (it ended '${result}')"
        continue
      fi
      rule=required
    fi
    # Revision 12: a ratification is the owner's act, so the exception is
    # required for it too.
    if [ "$ratification" = yes ] && [ "$EVENT_NAME" = pull_request ]; then
      if [ "$result" != success ]; then
        block "this candidate ratifies a spec and the owner exception '${job}' was not approved for this run (it ended '${result}')"
        continue
      fi
      rule=required
    fi
    # Revision 49: so is setting the coupling check aside over anything but
    # dependency manifests and lock files.
    if [ "$waiver" = true ] && [ "$EVENT_NAME" = pull_request ]; then
      if [ "$result" != success ]; then
        block "a waiver sets the coupling check aside over more than dependency manifests and lock files, and the owner exception '${job}' was not approved for this run (it ended '${result}')"
        continue
      fi
      rule=required
    fi
    # Revision 38 (spec 133): under the completion policy `owner`, a move to
    # complete is the owner's act, so the exception is required for it too.
    if [ "$completion" = yes ] && [ "$EVENT_NAME" = pull_request ]; then
      if [ "$result" != success ]; then
        block "this candidate moves a spec to complete, or changes the completion policy, and the owner exception '${job}' was not approved for this run (it ended '${result}')"
        continue
      fi
      rule=required
    fi
    # Revision 37 (spec 119): every rule above that required the exception
    # and found it approved also requires the owner's signature, below.
    if [ "$rule" = required ] && [ "$result" = success ]; then
      exception_required=yes
    fi
  fi
  case "$rule" in
    required | required-review)
      case "$result" in
        success) ;;
        skipped)
          block "required job '${job}' was skipped where it applies (${EVENT_NAME}): an unexpected skip"
          continue ;;
        *)
          block "required job '${job}' ended '${result}'"
          continue ;;
      esac
      if [ "$rule" = required-review ]; then
        case "$review_result" in
          findings | no-findings | skipped:draft | skipped:fork | skipped:dependabot | skipped:oversized | skipped:transient)
            say "review: ${review_result}" ;;
          *)
            block "job '${job}' succeeded without a review result (got '${review_result}')"
            continue ;;
        esac
      fi
      say "ok: ${job} ${result}"
      ;;
    recorded-review)
      if [ "$result" != skipped ]; then
        block "job '${job}' is not re-run in the merge queue and must be skipped, but ended '${result}'"
        continue
      fi
      if ! recorded_review; then
        recorded=failed
        continue
      fi
      recorded=yes
      entry_rc=no
      if [ -n "$pattern" ] && [ -n "$pr_ref" ]; then
        # shellcheck disable=SC2053
        if [[ "$pr_ref" == $pattern ]]; then entry_rc=yes; fi
      fi
      case "$recorded_result" in
        no-findings) ;;
        findings)
          # Revision 26 (spec 068): the pull request's own ci-gate passed
          # with the exception skipped only when every finding was answered.
          if [ "$recorded_exception" != success ]; then
            if [ "$recorded_exception" = skipped ] && [ "$recorded_gate" = success ]; then
              say "the review recorded for #${pr} returned findings, every one answered by a review note when its ci-gate passed (spec 068)"
            else
              block "the review recorded for #${pr} returned findings and its owner exception was not approved (it ended '${recorded_exception}')"
              continue
            fi
          fi ;;
        # Revision 48 (spec 173): every unread entry needs its recorded exception.
        skipped:oversized | skipped:transient)
          if [ "$recorded_exception" != success ]; then
            block "the review recorded for #${pr} was ${recorded_result} (it never read this change) and its owner exception was not approved (it ended '${recorded_exception}')"
            continue
          fi ;;
        skipped:draft | skipped:fork | skipped:dependabot)
          if [ "$entry_rc" = yes ] && [ "$recorded_exception" != success ]; then
            block "the review recorded for release candidate #${pr} was ${recorded_result} and its owner exception was not approved"
            continue
          fi ;;
        *)
          block "the review recorded for #${pr} carries no review result (got '${recorded_result}')"
          continue ;;
      esac
      say "ok: ${job} skipped in the merge queue, admitted by the review recorded for #${pr} at ${pr_head}: ${recorded_result}"
      ;;
    post-merge)
      post_merge=yes
      case "$result" in
        success | skipped)
          say "ok: ${job} ${result} on a post-merge push" ;;
        *)
          block "job '${job}' ended '${result}' on a post-merge push" ;;
      esac
      ;;
    inapplicable)
      if [ "$result" = skipped ]; then
        say "ok: ${job} skipped, admitted because it is inapplicable on ${EVENT_NAME}"
      else
        block "job '${job}' is inapplicable on ${EVENT_NAME} and must be skipped, but ended '${result}'"
      fi
      ;;
    *)
      block "the policy names an unknown rule '${rule}' for '${job}'"
      ;;
  esac
done < "$work/required"

if [ "$post_merge" = yes ]; then
  queue_judged
fi

# Revision 37 (spec 119): the approved exception is admitted only with the
# owner's signature over this pull request and head. In the merge queue the
# exception that counts is the one recorded for the entry's pull request, and
# it ended `success` only where a rule required it, so the signature is
# verified again there, over that pull request's own head. The adoption is
# not asked: its base carries no policy to pin a key, and it is reported.
if [ "$exception_required" = yes ] && [ "$trusted" = no ]; then
  say "owner signature: not asked of the adoption; the base carries no policy, so it pins no owner signer"
elif [ "$exception_required" = yes ]; then
  pr_number="$(printf '%s' "${GITHUB_REF:-}" | sed -n 's|^refs/pull/\([0-9][0-9]*\)/merge$|\1|p')"
  if owner_signed "$pr_number" "$HEAD_SHA" "${GITHUB_BASE_REF:-}" "$BASE_SHA"; then
    say "owner signature: verified for #${pr_number} at ${HEAD_SHA} (key ${signed_by}, statement ${signed_as})"
  else
    block "this candidate needs the owner exception, and no owner signature admits #${pr_number:-?} at ${HEAD_SHA}: ${signature_why}"
    if [ -n "$pr_number" ]; then signing_help "$pr_number" "$HEAD_SHA"; fi
  fi
fi
if [ "$trusted" = yes ] && [ "$EVENT_NAME" = merge_group ] && [ "$recorded" = yes ] && [ "$recorded_exception" = success ]; then
  # Revision 50 (spec 169): the version 2 statement names the queued pull
  # request and its base branch, and the digest is the group's own change,
  # from its base to its head; the records are the pull request head's.
  pr_base_ref="$(jq -r '.base.ref // ""' "$work/pr.json" 2> /dev/null || true)"
  if owner_signed "$pr" "$pr_head" "$pr_base_ref" "$BASE_SHA" "$HEAD_SHA"; then
    say "owner signature: verified for #${pr} at ${pr_head} (key ${signed_by}, statement ${signed_as})"
  else
    block "the owner exception recorded for #${pr} is admitted by no owner signature at ${pr_head}: ${signature_why}"
    signing_help "$pr" "$pr_head"
  fi
fi

if [ "$release_candidate" = yes ]; then
  say "release candidate: ${HEAD_REF} matches ${pattern}"
fi

# An authority change is never silently accepted: it is named, and on a pull
# request or a queue entry it needs the owner's exception (revision 5, rule 2).
if [ "$authority" = yes ]; then
  say "authority change: this candidate changes the gate that judges it:"
  say "$(cat "$work/touched")"
  case "$EVENT_NAME" in
    pull_request)
      say "authority change: the owner exception is required for this run" ;;
    merge_group)
      # The review job is skipped in the queue, so the exception that counts
      # is the one recorded for the entry's pull request at its head.
      if [ "$recorded" = no ] && recorded_review; then
        recorded=yes
      fi
      if [ "$recorded" = yes ]; then
        if [ "$recorded_exception" = success ]; then
          say "authority change: admitted by the owner exception recorded for #${pr} at ${pr_head}"
        else
          block "the queued group changes the authority set and the owner exception recorded for #${pr} was not approved (it ended '${recorded_exception}')"
        fi
      fi
      # Otherwise the record could not be read, and recorded_review has
      # already blocked with its reason on every path that returns 1: an
      # unread record never admits an authority change. A second block here
      # would be dead, and the mutation test refuses dead blocks.
      ;;
    *)
      say "authority change: reported on ${EVENT_NAME}; it was approved on its pull request" ;;
  esac
elif [ "$trusted" = no ]; then
  say "authority change: this candidate adopts the gate; the base carries no policy, so it is reported"
fi

# A ratification is named, and needs the owner's exception on a pull request
# or a queue entry (revision 12, spec 024).
if [ "$ratification" = yes ]; then
  say "ratification: this candidate moves a spec to approved:"
  say "$(cat "$work/ratified")"
  case "$EVENT_NAME" in
    pull_request)
      say "ratification: the owner exception is required for this run" ;;
    merge_group)
      if [ "$recorded" = no ] && recorded_review; then
        recorded=yes
      fi
      if [ "$recorded" = yes ]; then
        if [ "$recorded_exception" = success ]; then
          say "ratification: admitted by the owner exception recorded for #${pr} at ${pr_head}"
        else
          block "the queued group ratifies a spec and the owner exception recorded for #${pr} was not approved (it ended '${recorded_exception}')"
        fi
      fi
      # An unread record has already blocked with its reason, as above.
      ;;
    *)
      say "ratification: reported on ${EVENT_NAME}; it was approved on its pull request" ;;
  esac
fi

# Revision 49: a waiver is named, and needs the owner's exception on a pull
# request or a queue entry.
if [ "$waiver" = true ]; then
  say "waiver: a waiver in the pull request's body sets the coupling check aside over more than dependency manifests and lock files; the governance job lists the paths"
  case "$EVENT_NAME" in
    pull_request)
      say "waiver: the owner exception is required for this run" ;;
    merge_group)
      if [ "$recorded" = no ] && recorded_review; then
        recorded=yes
      fi
      if [ "$recorded" = yes ]; then
        if [ "$recorded_exception" = success ]; then
          say "waiver: admitted by the owner exception recorded for #${pr} at ${pr_head}"
        else
          block "the queued group's waiver covers more than dependency manifests and lock files, and the owner exception recorded for #${pr} was not approved (it ended '${recorded_exception}')"
        fi
      fi
      # An unread record has already blocked with its reason, as above.
      ;;
  esac
fi

# Revision 39 (spec 134): a queue entry is one squashed commit, so the commits
# of its pull request are not here to read. The gate asks nothing for a move
# to complete under `delivery` only when all three hold, and otherwise
# requires the recorded owner exception, as under `owner`:
#   - the pull request's own ci-gate passed at its head with the exception
#     skipped, which under this revision it does only for the shape above;
#   - the group's two trees show one spec moved to complete, approved and
#     pending or in-progress at the group's base, and no other spec's status
#     or implementation changed;
#   - the pull request's head commit, read through the API, has one parent,
#     land open's message for that spec, and changes only that spec.md, by
#     one line, and paths under the derived directory, and the pull request
#     has more than that one commit.
queued_completion() {
  local path spec="" id derived before after
  shape_why=""
  if [ "$recorded_exception" != skipped ] || [ "$recorded_gate" != success ]; then
    shape_why="the ci-gate recorded for #${pr} at ${pr_head} did not pass with the owner exception skipped (ci-gate '${recorded_gate}', exception '${recorded_exception}')"
    return 1
  fi
  while IFS= read -r path; do
    case "$path" in spec.md | */spec.md) ;; *) continue ;; esac
    before="$(status_at "$BASE_SHA" "$path") $(implementation_at "$BASE_SHA" "$path")"
    after="$(status_at "$HEAD_SHA" "$path") $(implementation_at "$HEAD_SHA" "$path")"
    if [ "$before" = "$after" ]; then continue; fi
    case "$before" in "approved pending" | "approved in-progress") ;; *) before="" ;; esac
    if [ -n "$spec" ] || [ -z "$before" ] || [ "$after" != "approved complete" ]; then
      shape_why="the group changes the status or implementation of ${path}, which is not one approved, unfinished spec moved to complete"
      return 1
    fi
    spec="$path"
  done < "$work/changed-all"
  id="${spec#specs/}"
  id="${id%/spec.md}"
  case "$spec" in specs/*/spec.md) ;; *) id="" ;; esac
  case "$id" in "" | */*)
    shape_why="the group moves no specs/<id>/spec.md to complete"
    return 1 ;;
  esac
  if ! derived="$(derived_dir_at "$BASE_SHA")"; then
    shape_why="the derived directory the base declares in spec-spine.toml is not one the gate reads"
    return 1
  fi
  if ! gh api "repos/${REPO:-}/commits/${pr_head}" > "$work/pr-head.json" 2> /dev/null; then
    shape_why="the head commit ${pr_head} of #${pr} could not be read"
    return 1
  fi
  if ! jq -e '(.commits // 0) >= 2' "$work/pr.json" > /dev/null 2>&1 \
    || ! jq -e --arg m "statecraft: ${id} implementation complete" --arg s "$spec" --arg d "${derived}/" '
      (.parents | length) == 1
      and ((.commit.message // "") | sub("\n+$"; "")) == $m
      and (.files | type == "array" and length < 300)
      and all(.files[]; .filename == $s or (.filename | startswith($d)))
      and any(.files[]; .filename == $s and .additions == 1 and .deletions == 1)' "$work/pr-head.json" > /dev/null 2>&1; then
    shape_why="the head commit ${pr_head} of #${pr} is not land open's completion commit for ${id} over a delivered commit"
    return 1
  fi
}
if [ "$completion" = queued ]; then
  completion=yes
  if [ "$recorded" = no ] && recorded_review; then
    recorded=yes
  fi
  if [ "$recorded" = yes ]; then
    if queued_completion; then
      completion=no
      delivered=yes
    else
      say "completion: the queued entry is not established as land open's completion commit (spec 085 section 3.4): ${shape_why}"
    fi
  fi
fi
# Revision 47 (spec 166 section 3.3): a queued move under `review` needs
# nothing more only when the review recorded for the entry's pull request at
# its head returned no-findings and that run's ci-gate passed; otherwise the
# recorded owner exception decides, as under `owner`.
if [ "$completion" = queued-review ]; then
  completion=yes
  if [ "$recorded" = no ] && recorded_review; then
    recorded=yes
  fi
  if [ "$recorded" = yes ]; then
    if [ "$recorded_result" = no-findings ] && [ "$recorded_gate" = success ]; then
      completion=no
      reviewed="the review recorded for #${pr} at ${pr_head} returned no-findings and its ci-gate passed"
    else
      say "completion: under the completion policy review the review recorded for #${pr} at ${pr_head} is not no-findings with its ci-gate passed (review '${recorded_result}', ci-gate '${recorded_gate}'), so the recorded owner exception decides (spec 166)"
    fi
  fi
fi

# Revision 38 (spec 133): a move to complete is named. Under the completion
# policy `owner` it needs the owner's exception on a pull request or a queue
# entry, as a ratification does; one approved exception, and so one signature,
# covers a candidate that is both. Under `delivery` (revision 39, spec 134)
# it needs the same unless it is land open's completion commit.
# Under `review` (revision 47, spec 166) it needs the same unless the review
# said no-findings.
if [ "$completion" = yes ]; then
  say "completion: the completion policy at the base is ${completion_policy}, and this candidate moves a spec to complete, or changes the policy:"
  say "$(cat "$work/completed")"
  case "$EVENT_NAME" in
    pull_request)
      say "completion: the owner exception is required for this run" ;;
    merge_group)
      if [ "$recorded" = no ] && recorded_review; then
        recorded=yes
      fi
      if [ "$recorded" = yes ]; then
        if [ "$recorded_exception" = success ]; then
          say "completion: admitted by the owner exception recorded for #${pr} at ${pr_head}"
        else
          block "the queued group moves a spec to complete, or changes the completion policy, and the owner exception recorded for #${pr} was not approved (it ended '${recorded_exception}')"
        fi
      fi
      # An unread record has already blocked with its reason, as above.
      ;;
    *)
      say "completion: reported on ${EVENT_NAME}; it was approved on its pull request" ;;
  esac
elif [ "$delivered" = yes ]; then
  say "completion: this candidate moves a spec to complete in the shape of land open's completion commit, and the completion policy at the base is delivery (spec 085), so the gate asks no owner exception for it:"
  say "$(cat "$work/completed")"
elif [ -n "$reviewed" ]; then
  say "completion: this candidate moves a spec to complete, the completion policy at the base is review, and ${reviewed}, so the gate asks no owner exception for it (spec 166):"
  say "$(cat "$work/completed")"
elif [ -s "$work/completed" ]; then
  say "completion: this candidate moves a spec to complete under the completion policy ${completion_policy}; reported on ${EVENT_NAME}, it was judged on its pull request:"
  say "$(cat "$work/completed")"
fi
# Revision 47 (spec 166 section 3.9): a candidate that sets the policy to
# `review` shows what an adopter gives up, so the owner signs with it on the
# page.
gives_up() {
  cat <<'GIVES_UP'
- **A person.** Under `owner` the owner signs every completion; under
  `review` a model reviewer's verdict admits it. An AI review that returns
  `no-findings` on a flip that is wrong (code not actually complete, a
  requirement unbuilt, a test that does not test it) lands with no human.
- **The suite.** `delivery` exempts only a completion `land open` decided
  after an acceptance in force ran the spec's whole suite (spec 085 section
  3.3), though the gate proves only the commit's shape (spec 134 section
  3.6). `review` asks for no acceptance: the reviewer reads the diff's
  hunks, not the spec's verification run.
- **A deterministic answer.** One head can draw `findings`, then
  `no-findings` on a re-run; the gate counts no earlier verdict, so
  re-running the review until it passes admits the move.
- **A signed record.** The owner's signature records who completed the
  spec; under `review` the record is the review's evidence artifact, kept
  for the run's retention period.
- **What it keeps.** A review with findings, a skipped review and every
  other reserved act still need the owner. Compared with `delivery`,
  `review` admits a hand-made flip anywhere in a pull request and needs no
  run of the product; `delivery` admits only the completion commit and does
  not depend on the reviewer's verdict for the flip.
GIVES_UP
}
if [ "$policy_change" = yes ] && [ "$head_policy" = review ]; then
  say "completion: this candidate sets the completion policy to review; what an adopter gives up (spec 166 section 3.9):"
  say "$(gives_up)"
fi

# Revision 19 (spec 060): a blocked gate names what failed. Best effort and
# read-only: it never changes the verdict or the exit code. Job names, step
# names and log lines are the candidate's text, so they go only to the step
# summary inside a fence they cannot close, and to annotations with the
# workflow-command escapes; never raw to standard output.
annotate() {
  local title="$1" message="$2"
  message="${message//'%'/%25}"
  message="${message//$'\r'/%0D}"
  message="${message//$'\n'/%0A}"
  title="${title//'%'/%25}"
  title="${title//$'\r'/%0D}"
  title="${title//$'\n'/%0A}"
  title="${title//:/%3A}"
  title="${title//,/%2C}"
  printf '::error title=%s::%s\n' "$title" "$message"
}

failure_summary() (
  set +eE
  trap - ERR
  run="${GITHUB_RUN_ID:-}"
  attempt="${GITHUB_RUN_ATTEMPT:-1}"
  if [ -z "${REPO:-}" ] || [ -z "${GH_TOKEN:-}" ] || [ -z "$run" ]; then
    say "failure summary unavailable: REPO, GH_TOKEN or GITHUB_RUN_ID is not set"
    return 0
  fi
  if ! gh api "repos/${REPO}/actions/runs/${run}/attempts/${attempt}/jobs?per_page=100" > "$work/jobs.json" 2> /dev/null; then
    say "failure summary unavailable: the jobs of run ${run} could not be read"
    return 0
  fi
  if ! jq -r '.jobs[] | select(.conclusion == "failure" and .name != "ci-gate")
      | [.id, (.name | gsub("[\t\r\n]"; " ")),
         ([(.steps // [])[] | select(.conclusion == "failure") | .name][0] // "" | gsub("[\t\r\n]"; " "))]
      | @tsv' "$work/jobs.json" > "$work/failed.all" 2> /dev/null; then
    say "failure summary unavailable: the jobs record of run ${run} did not parse"
    return 0
  fi
  head -n 20 "$work/failed.all" > "$work/failed"
  if [ ! -s "$work/failed" ]; then
    say "failure summary: no other job of run ${run} ended failure"
    return 0
  fi
  : > "$work/report"
  annotations=0
  while IFS=$'\t' read -r id name step; do
    lines=""
    # Revision 36 (spec 113): every reader of the log reads it to the end,
    # and the annotation's first line is taken without a pipe.
    if gh api "repos/${REPO}/actions/jobs/${id}/logs" > "$work/log" 2> /dev/null; then
      lines="$(sed -e 's/\x1b\[[0-9;]*[A-Za-z]//g' -e 's/^[0-9]\{4\}-[0-9-]*T[0-9:.]*Z //' "$work/log" \
        | grep -E '##\[error\]|error\[|error:|panicked at|FAILED|not ok|BLOCK:' \
        | cut -c1-300 | sed -n '1,5p')"
    else
      lines="(the log could not be read)"
    fi
    {
      printf 'job: %s\n' "$name"
      printf 'failed step: %s\n' "${step:-(none recorded)}"
      if [ -n "$lines" ]; then printf '%s\n' "$lines" | sed 's/^/  /'; fi
      printf '\n'
    } >> "$work/report"
    if [ "$annotations" -lt 10 ]; then
      first="${lines%%$'\n'*}"
      annotate "$name" "${first:-failed at step: ${step:-(none recorded)}}"
      annotations=$((annotations + 1))
    fi
  done < "$work/failed"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    # A fence longer than any run of backticks in the report.
    longest="$(grep -o '`*' "$work/report" | awk '{ if (length($0) > m) m = length($0) } END { print m + 0 }')"
    fence="$(printf '%*s' "$(( longest < 3 ? 3 : longest + 1 ))" '' | tr ' ' '`')"
    {
      printf '### Failed jobs\n\n%s\n' "$fence"
      cat "$work/report"
      printf '%s\n\n' "$fence"
    } >> "$GITHUB_STEP_SUMMARY"
  fi
  say "failure summary: $(wc -l < "$work/failed" | tr -d ' ') failed job(s), listed in the step summary and as annotations"
)

if [ "$blocked" -ne 0 ]; then
  failure_summary || true
  say "ci-gate: blocked"
  exit 1
fi
say "ci-gate: passed"
