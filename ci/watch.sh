#!/usr/bin/env bash
# What GitHub leaves undone, every half hour (.github/workflows/watch.yml,
# #2563, slice 5):
#
# - An armed PR red, conflicting, or green and still not merged for over an
#   hour gets one comment that says so; Banda wakes the PR's Task on it.
#   Green and unmerged is GitHub's own miss: arming it again merges it.
#   The watch does not arm it itself: a merge by the workflow's token would
#   start no workflow on main, so main's commit would have no `ci` and no
#   Dev.
# - A run that failed to start in the last three hours starts again, once.
# - A red `main` has one open issue, "main is red", that names the tests
#   from the run's summary (ci/README.md); it closes when main is green.
# - On Mondays, the lists raised on main in the week before, each by its
#   commit's `List-Raise:` trailer (scripts/lists.mjs), in one issue for
#   Roma, labelled `waits-roma`; none in a week, no issue.
# - The relay's certificate under 20 days from its end has one open issue
#   on track:cloud, as it should have renewed itself 30 days before.
#
#   ci/watch.sh            with GH_TOKEN and GH_REPO, as the workflow runs it
#   ci/watch.sh --dry-run  says what it would do, and does nothing
set -euo pipefail

dry=false
[[ ${1:-} == --dry-run ]] && dry=true
act() { if $dry; then echo "would: $*"; else "$@"; fi; }

now=$(date -u +%s)
hour_ago=$((now - 3600))
epoch() { date -u -d "$1" +%s; }

# Armed PRs, each a line: number, head, mergeable, `ci`'s state, and when
# the PR last changed. A conflicting PR has no `ci`: GitHub runs it on the
# PR's merge with main, which a conflict leaves unmade.
armed=$(gh pr list --state open --limit 200 \
  --json number,isDraft,autoMergeRequest,mergeable,headRefOid,statusCheckRollup,updatedAt \
  --jq '.[] | select(.autoMergeRequest != null and (.isDraft | not))
    | ([.statusCheckRollup[] | select(.name == "ci")] | last) as $ci
    | [.number, .headRefOid, .mergeable, ($ci.status // "NONE"),
       ($ci.conclusion // ""), ($ci.completedAt // ""), ($ci.startedAt // .updatedAt)] | @tsv')

while IFS=$'\t' read -r number head mergeable status conclusion completed since; do
  [[ -n $number ]] || continue
  kind="" words=""
  if [[ $mergeable == CONFLICTING ]] && (($(epoch "$since") < hour_ago)); then
    kind=conflict
    words="This armed PR has conflicted with \`main\` for over an hour, so it will not merge: rebase it onto \`origin/main\` and push."
  elif [[ $status == COMPLETED && -n $completed ]] && (($(epoch "$completed") < hour_ago)); then
    case $conclusion in
      FAILURE | TIMED_OUT | CANCELLED)
        kind=red
        words="This armed PR's \`ci\` has been red for over an hour, so it will not merge: its run's summary names the tests that failed."
        ;;
      SUCCESS)
        [[ $mergeable == MERGEABLE ]] || continue
        kind=unmerged
        words="This armed PR has been green for over an hour and has not merged: GitHub missed it. Arm it again, \`gh pr merge --auto --rebase $number\`, and it merges; if it still does not, look at its other checks, as \`not waiting for Roma\`."
        ;;
    esac
  fi
  [[ -n $kind ]] || continue
  marker="<!-- watch:$kind:$head -->"
  if gh api "repos/{owner}/{repo}/issues/$number/comments" --paginate --jq '.[].body' | grep -qF "$marker"; then
    continue
  fi
  act gh pr comment "$number" --body "$words

$marker"
done <<<"$armed"

# Runs that failed to start in the last three hours, started again once.
since=$(date -u -d '-3 hours' +%Y-%m-%dT%H:%M:%SZ)
gh run list --status startup_failure --created ">=$since" --limit 50 \
  --json databaseId,attempt --jq '.[] | select(.attempt == 1) | .databaseId' |
  while read -r run; do act gh run rerun "$run" || echo "watch: run $run cannot start again" >&2; done

# The lists raised last week, once, on Monday; a failure here leaves the
# rest of the watch to run.
lists_raised() {
  local to title from raised
  to=$(date -u +%Y-%m-%d)
  title="Lists raised in the week to $to"
  from=$(date -u -d "$to -7 days" +%Y-%m-%dT00:00:00Z)
  raised=$(gh api --paginate "repos/{owner}/{repo}/commits?sha=main&since=$from&until=${to}T00:00:00Z" \
    --jq '.[] | .sha[0:9] as $sha | .commit.message | split("\n")[] | select(startswith("List-Raise:")) | "- \($sha) \(.)"')
  [[ -n $raised ]] || return 0
  [[ -z $(gh issue list --state all --search "\"$title\" in:title" --json title \
    --jq "[.[] | select(.title == \"$title\")] | first | .title // empty") ]] || return 0
  act gh issue create --title "$title" --label waits-roma --label track:ground --body "The lists that only fall rose on \`main\` in the week to $to, each by its commit's trailer, which names Roma's word (scripts/lists.mjs):

$raised

Close this issue once read. It is written by \`ci/watch.sh\`."
}
if [[ $(date -u +%u) == 1 ]]; then
  lists_raised || echo "watch: the lists raised last week are not told" >&2
fi

# The relay's certificate, read from outside: one open issue on
# track:cloud once under 20 days are left (#2718). The relay renews it
# itself and says a failure only in its own log (infra/relay/README.md).
relay_certificate() {
  local host=relay.banda.so end left title
  title="The certificate of $host ends soon"
  end=$(timeout 20 openssl s_client -connect "$host:443" -servername "$host" </dev/null 2>/dev/null |
    openssl x509 -noout -enddate | cut -d= -f2)
  [[ -n $end ]] || return 1
  left=$((($(date -u -d "$end" +%s) - now) / 86400))
  ((left < 20)) || return 0
  [[ -z $(gh issue list --state open --search "\"$title\" in:title" --json title \
    --jq "[.[] | select(.title == \"$title\")] | first | .title // empty") ]] || return 0
  act gh issue create --title "$title" --label track:cloud --body "The Let's Encrypt certificate of \`$host\` ends on $end, in $left days: it should have renewed itself 30 days before. Read why in the relay's log on its server, \`docker compose logs relay | grep -i error\`, as \`infra/relay/README.md\` says.

Close this issue once the certificate is renewed. It is written by \`ci/watch.sh\`."
}
relay_certificate || echo "watch: the relay's certificate was not read" >&2

# A red main: one open issue that says which tests.
title="main is red"
run=$(gh run list --workflow ci --branch main --status completed --limit 10 \
  --json databaseId,conclusion,headSha,url \
  --jq '[.[] | select(.conclusion == "success" or .conclusion == "failure")] | first // empty | [.databaseId, .conclusion, .headSha, .url] | @tsv')
[[ -n $run ]] || exit 0
IFS=$'\t' read -r id conclusion sha url <<<"$run"
issue=$(gh issue list --state open --search "\"$title\" in:title" --json number,title \
  --jq "[.[] | select(.title == \"$title\")] | first | .number // empty")

if [[ $conclusion == success ]]; then
  [[ -z $issue ]] || act gh issue close "$issue" --comment "\`main\` is green again at ${sha:0:9}: $url"
  exit 0
fi

dir=$(mktemp -d)
gh run download "$id" --pattern 'tests-*' --dir "$dir" 2>/dev/null || true
tests=$(cat "$dir"/*/*.tsv 2>/dev/null | awk -F'\t' '$1 != "quarantine" && $2 == "failed"' | sort -u |
  awk -F'\t' '{ gsub(/\|/, "\\|", $4); printf "| %s | `%s` | %s |\n", $1, $3, $4 }')
body="\`ci\` is red on \`main\` at ${sha:0:9}: $url

$(if [[ -n $tests ]]; then
  printf '| Part | Where | Test |\n|---|---|---|\n%s\n' "$tests"
else
  echo "No test is named as failed: a part failed before or beside its tests; its log says why."
fi)

A flaky test gets its own issue labelled \`flaky\`; a real break is fixed in a PR of its own that names the commit (AGENTS.md). This issue is kept by \`ci/watch.sh\`: it updates it while \`main\` is red and closes it once it is green."

if [[ -n $issue ]]; then
  act gh issue edit "$issue" --body "$body"
else
  act gh issue create --title "$title" --label track:ground --body "$body"
fi
